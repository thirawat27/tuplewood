//! SQLite's online backup: a copy made in steps, so that a program can show how far it is, and
//! a backup put back into an open database.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, ffi};

use crate::store::{Store, journal, part_of, put_in_place, same_file};
use crate::{DbError, Result, bail};

/// What sqlite3_backup_init gives. It must end before both of its connections are closed.
struct Handle(*mut ffi::sqlite3_backup);

impl Handle {
    fn new(from: &Connection, to: &Connection) -> Result<Handle> {
        // SAFETY: both connections are open, "main" ends with a 0, and every owner of a Handle
        // drops it before the connections.
        let b = unsafe { ffi::sqlite3_backup_init(to.handle(), c"main".as_ptr(), from.handle(), c"main".as_ptr()) };
        if b.is_null() {
            // SAFETY: `to` is open.
            return Err(failed(unsafe { ffi::sqlite3_extended_errcode(to.handle()) }));
        }
        Ok(Handle(b))
    }

    /// Copies some pages (all: -1); true when it is complete.
    fn step(&self, pages: i32) -> Result<Step> {
        // SAFETY: the handle is open until it is dropped.
        match unsafe { ffi::sqlite3_backup_step(self.0, pages) } {
            ffi::SQLITE_DONE => Ok(Step::Done),
            ffi::SQLITE_OK => Ok(Step::More),
            // another program writes just now
            ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED => Ok(Step::Wait),
            code => Err(failed(code)),
        }
    }

    fn percent(&self) -> i32 {
        // SAFETY: as above.
        let (left, all) = unsafe { (ffi::sqlite3_backup_remaining(self.0), ffi::sqlite3_backup_pagecount(self.0)) };
        if all <= 0 { 0 } else { (i64::from(all - left) * 100 / i64::from(all)) as i32 }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: made by sqlite3_backup_init and finished only here.
        unsafe { ffi::sqlite3_backup_finish(self.0) };
    }
}

enum Step {
    Done,
    More,
    Wait,
}

fn failed(code: i32) -> DbError {
    rusqlite::Error::SqliteFailure(ffi::Error::new(code), Some(ffi::code_to_str(code).to_string())).into()
}

/// A backup that is on its way. The fields are dropped in this order: SQLite wants the handle
/// ended before its connection, and Windows the file closed before it is deleted.
pub(crate) struct Copying {
    handle: Handle,
    dest: Connection,
    part: Part,
    to: PathBuf,
}

/// The unfinished file; it goes when the backup does not get to its end.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Store {
    pub fn backup_start(&mut self, db: i32, to: &Path) -> Result<()> {
        let d = self.db_mut(db)?;
        if d.copying.is_some() {
            bail!("a backup is not finished: call BackupStep until it gives 0");
        }
        let part = Part(part_of(d, to)?);
        let dest = Connection::open(&part.0)?;
        let handle = Handle::new(&d.conn, &dest)?;
        d.copying = Some(Copying { handle, dest, part, to: to.to_path_buf() });
        Ok(())
    }

    /// Copies some more pages; false when the backup is complete and has its name.
    pub fn backup_step(&mut self, db: i32, pages: i32) -> Result<bool> {
        let d = self.db_mut(db)?;
        if d.copying.is_none() {
            bail!("no backup is started: use BackupStart first");
        }
        if pages < 1 {
            bail!("BackupStep needs a number of pages from 1");
        }
        if !d.conn.is_autocommit() {
            bail!("BackupStep cannot copy inside a transaction: use Commit or Rollback first");
        }
        let Some(c) = d.copying.take() else { return Ok(false) };
        match c.handle.step(pages)? {
            Step::More | Step::Wait => {
                d.copying = Some(c);
                Ok(true)
            }
            Step::Done => {
                let Copying { handle, dest, part, to } = c;
                drop(handle);
                // a copy of a file in the fast mode is one file too
                dest.query_row("PRAGMA journal_mode = delete", [], |_| Ok(()))?;
                drop(dest);
                put_in_place(&part.0, &to)?;
                Ok(false)
            }
        }
    }

    /// How much of the backup is done; 100 when none is on its way.
    pub fn backup_percent(&self, db: i32) -> Result<i32> {
        Ok(self.db(db)?.copying.as_ref().map_or(100, |c| c.handle.percent()))
    }

    /// Replaces everything in the database with what is in the backup.
    pub fn restore(&mut self, db: i32, from: &Path) -> Result<()> {
        let d = self.db_mut(db)?;
        if from.as_os_str().is_empty() {
            bail!("Restore needs a file name");
        }
        if same_file(&d.path, from) {
            bail!("the backup cannot be the database itself: {}", from.display());
        }
        if !d.conn.is_autocommit() || d.copying.is_some() {
            bail!("Restore needs the transaction or the backup before it to be finished");
        }
        let named = |e: rusqlite::Error| {
            let e = DbError::from(e);
            DbError(format!("{}: {}", from.display(), e.0), e.1)
        };
        let source = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        source.busy_timeout(std::time::Duration::from_secs(5))?;
        let state: String = source.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).map_err(named)?;
        if state != "ok" {
            bail!("the backup is damaged, so nothing was changed: {}: {state}", from.display());
        }
        let size = |c: &Connection| c.query_row("PRAGMA page_size", [], |r| r.get::<_, i64>(0));
        let mode = journal(&d.conn)?;
        if (mode == "wal" || mode == "memory") && size(&source)? != size(&d.conn)? {
            bail!("the backup has another page size than this database: open it with Open instead");
        }
        // one step for all: other programs see the old rows or the new ones
        match Handle::new(&source, &d.conn)?.step(-1)? {
            Step::Done => Ok(()),
            Step::More | Step::Wait => Err(failed(ffi::SQLITE_BUSY)),
        }
    }
}
