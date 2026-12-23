//! Open databases and their queries. Both are numbers for the BASIC program: ids count up and
//! are never used twice, so a closed one is always told from an open one.
//!
//! A query runs to its end at once and keeps its rows, so a program that walks through them
//! holds no lock on the file, and may change the same table inside the loop.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OpenFlags};

use crate::{DbError, Result, bail};

/// How long a call waits for another program that is writing to the same file.
const BUSY_WAIT: Duration = Duration::from_secs(5);

/// Pages of the file SQLite may keep in memory, used as they are read: 16 MiB.
const CACHE_KIB: i64 = 16 * 1024;

/// How many queries that were left behind are kept, and the size of their rows in bytes.
const LEFT_MAX: usize = 1000;
const LEFT_SIZE: usize = 64 << 20;

/// Whole numbers up to here are exact in a DOUBLE.
const EXACT: f64 = 9_007_199_254_740_992.0;

#[derive(Default)]
pub struct Store {
    last_id: i32,
    dbs: HashMap<i32, Database>,
    queries: HashMap<i32, Query>,
    /// Which query the variable at an address has. A SUB that prepares a query of its own leaves
    /// it behind when it returns; the next call has a new variable at the same place, which
    /// tells that the query before it was left behind.
    owners: HashMap<i64, i32>,
    /// The queries left behind, the oldest first: id, number in this row, size of its rows. They
    /// go only when there are many: an array that grew has its variables at another place, so a
    /// query that seems left behind may still be in use. The next call for it takes it back.
    left: VecDeque<(i32, u64, usize)>,
    left_size: usize,
    left_last: u64,
}

struct Database {
    conn: Connection,
    path: PathBuf,
    read_only: bool,
}

struct Query {
    db: i32,
    owner: i64,
    sql: String,
    /// Parameter names as written in the statement (`:name`), and their values.
    params: Vec<(Option<String>, Option<Value>)>,
    names: Vec<String>,
    /// The cells of all rows, one row after the other.
    cells: Vec<Value>,
    rows: usize,
    /// The row that is read, counted from 1; 0 is before the first.
    at: usize,
    ran: bool,
    /// Its number in `Store::left`; 0 when it is not left behind.
    left: Cell<u64>,
}

impl Query {
    fn cell(&self, name: &str) -> Result<&Value> {
        let col = self.column(name)?;
        if self.at == 0 || self.at > self.rows {
            bail!("there is no row to read '{name}' from: use it after Fetch returned -1");
        }
        Ok(&self.cells[(self.at - 1) * self.names.len() + col])
    }

    fn column(&self, name: &str) -> Result<usize> {
        let name = name.trim();
        match self.names.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            Some(i) => Ok(i),
            None if self.names.is_empty() => bail!("the statement gives no columns, so there is no '{name}'"),
            None => bail!("no column '{name}'; the query gives {}", self.names.join(", ")),
        }
    }

    fn param(&mut self, name: &str) -> Result<&mut Option<Value>> {
        let bare = name.trim().trim_start_matches([':', '@', '$', '?']);
        let found = match bare.parse::<usize>() {
            // "1" is the first value of a statement that writes its values as ?
            Ok(n) if n >= 1 && n <= self.params.len() => Some(n - 1),
            // SQL tells :a from :A, so the name as it is written comes first
            _ => {
                let find = |same: fn(&str, &str) -> bool| self.params.iter().position(|(n, _)| n.as_deref().is_some_and(|n| same(&n[1..], bare)));
                find(|a, b| a == b).or_else(|| find(|a, b| a.eq_ignore_ascii_case(b)))
            }
        };
        let Some(i) = found else {
            let all: Vec<&str> = self.params.iter().map(|(n, _)| n.as_deref().unwrap_or("?")).collect();
            bail!("no value ':{bare}' in the statement; it has {}", if all.is_empty() { "none".to_string() } else { all.join(", ") });
        };
        Ok(&mut self.params[i].1)
    }
}

impl Store {
    fn new_id(&mut self) -> i32 {
        self.last_id += 1;
        self.last_id
    }

    fn db(&self, id: i32) -> Result<&Database> {
        self.dbs.get(&id).ok_or_else(|| DbError("the database is not open".to_string()))
    }

    fn query(&self, id: i32) -> Result<&Query> {
        self.queries.get(&id).ok_or_else(no_query)
    }

    /// A query that is read: it is in use, not left behind.
    fn used(&self, id: i32) -> Result<&Query> {
        let q = self.query(id)?;
        q.left.set(0);
        Ok(q)
    }

    fn query_mut(&mut self, id: i32) -> Result<&mut Query> {
        self.queries.get_mut(&id).ok_or_else(no_query)
    }

    // -------------------------------------------------------- databases

    /// Opens a file, making it when it is not there, or `:memory:`.
    pub fn open(&mut self, path: &Path, read_only: bool) -> Result<i32> {
        if path.as_os_str().is_empty() {
            bail!("Open needs a file name");
        }
        let flags = if read_only { OpenFlags::SQLITE_OPEN_READ_ONLY } else { OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE };
        let conn = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        conn.busy_timeout(BUSY_WAIT)?;
        conn.set_prepared_statement_cache_capacity(64);
        conn.pragma_update(None, "cache_size", -CACHE_KIB)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        // SQLite looks at the file only when it is used: say now that it is not a database
        conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())).map_err(|e| DbError(format!("{}: {e}", path.display())))?;
        // the fast mode needs memory shared between the programs, which a network drive has not
        if !read_only && journal(&conn)? == "wal" && on_network(path) && set_journal(&conn, "delete")? != "delete" {
            bail!("{} is in the fast mode, which does not work on a network drive, and another program has it open", path.display());
        }
        let id = self.new_id();
        self.dbs.insert(id, Database { conn, path: path.to_path_buf(), read_only });
        Ok(id)
    }

    pub fn close(&mut self, db: i32) -> Result<()> {
        if self.in_transaction(db)? {
            bail!("a transaction is not finished: use Commit to keep its changes or Rollback to drop them, then Close");
        }
        self.queries.retain(|_, q| q.db != db);
        self.owners.retain(|_, q| self.queries.contains_key(q));
        self.left.retain(|(q, _, _)| self.queries.contains_key(q));
        self.left_size = self.left.iter().map(|&(_, _, size)| size).sum();
        self.dbs.remove(&db);
        Ok(())
    }

    /// Runs one or more statements, separated by `;`.
    pub fn exec(&self, db: i32, sql: &str) -> Result<()> {
        Ok(self.db(db)?.conn.execute_batch(sql)?)
    }

    /// Starts a transaction that may write at once: two programs that both read first and write
    /// later would have to give up, instead of one waiting for the other.
    pub fn begin(&self, db: i32) -> Result<()> {
        let d = self.db(db)?;
        Ok(d.conn.execute_batch(if d.read_only { "BEGIN" } else { "BEGIN IMMEDIATE" })?)
    }

    /// The fast mode (SQLite's write-ahead log) on or off. It stays with the file.
    pub fn fast(&self, db: i32, on: bool) -> Result<()> {
        let d = self.db(db)?;
        if on && on_network(&d.path) {
            bail!("the fast mode does not work on a network drive: {}", d.path.display());
        }
        let want = if on { "wal" } else { "delete" };
        let now = set_journal(&d.conn, want)?;
        // a database in memory has no file to be fast with
        if now != want && now != "memory" {
            bail!("the mode of the file could not be changed; it stays '{now}'");
        }
        Ok(())
    }

    pub fn in_transaction(&self, db: i32) -> Result<bool> {
        Ok(!self.db(db)?.conn.is_autocommit())
    }

    /// The first value of the first row; nothing when there is no row.
    pub fn one(&self, db: i32, sql: &str) -> Result<Option<Value>> {
        let conn = &self.db(db)?.conn;
        let mut st = conn.prepare_cached(sql)?;
        if st.column_count() == 0 {
            bail!("the statement gives no value; run it with Exec");
        }
        let mut rows = st.query([])?;
        Ok(match rows.next()? {
            Some(r) => Some(owned(r.get_ref(0)?)),
            None => None,
        })
    }

    pub fn last_id(&self, db: i32) -> Result<i64> {
        Ok(self.db(db)?.conn.last_insert_rowid())
    }

    pub fn changes(&self, db: i32) -> Result<i64> {
        Ok(self.db(db)?.conn.changes() as i64)
    }

    pub fn has_table(&self, db: i32, name: &str) -> Result<bool> {
        let sql = "SELECT count(*) FROM sqlite_schema WHERE type IN ('table', 'view') AND name = ?1 COLLATE NOCASE";
        Ok(self.db(db)?.conn.query_row(sql, [name.trim()], |r| r.get::<_, i64>(0))? > 0)
    }

    /// Writes a whole copy of the database. The copy replaces an older one only once it is complete.
    pub fn backup(&self, db: i32, to: &Path) -> Result<()> {
        let d = self.db(db)?;
        if to.as_os_str().is_empty() {
            bail!("Backup needs a file name");
        }
        if let (Ok(a), Ok(b)) = (d.path.canonicalize(), to.canonicalize())
            && a == b
        {
            bail!("the backup cannot be the database itself: {}", to.display());
        }
        let mut part = to.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let _ = std::fs::remove_file(&part);
        let Some(name) = part.to_str() else { bail!("the file name is not valid text: {}", to.display()) };
        let done = d.conn.execute("VACUUM INTO ?1", [name]).map_err(DbError::from);
        // on the disk before it replaces the older copy: SQLite does not wait for that here
        let done = done.and_then(|_| {
            let synced = std::fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all());
            synced.and_then(|()| std::fs::rename(&part, to)).map_err(|e| DbError(format!("cannot write {}: {e}", to.display())))
        });
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    // -------------------------------------------------------- queries

    /// Checks a statement and keeps it. `old` is the query it replaces (0: none), `owner` the
    /// address of the variable that has it (0: not known).
    pub fn prepare(&mut self, db: i32, old: i32, owner: i64, sql: &str) -> Result<i32> {
        let q = {
            let st = self.db(db)?.conn.prepare_cached(sql)?;
            Query {
                db,
                owner,
                sql: sql.to_string(),
                params: (1..=st.parameter_count()).map(|i| (st.parameter_name(i).map(str::to_string), None)).collect(),
                names: st.column_names().map(str::to_string).collect(),
                cells: Vec::new(),
                rows: 0,
                at: 0,
                ran: false,
                left: Cell::new(0),
            }
        };
        let known = self.queries.contains_key(&old);
        let id = if known { old } else { self.new_id() };
        if let Some(before) = self.queries.insert(id, q)
            && self.owners.get(&before.owner) == Some(&id)
        {
            self.owners.remove(&before.owner);
        }
        if owner != 0
            && let Some(left) = self.owners.insert(owner, id)
            && left != id
            // a variable that has a query already came here by SWAP or in an array that moved:
            // the one that was here is in another variable then
            && !known
        {
            self.leave_behind(left);
        }
        Ok(id)
    }

    /// Puts a query with the ones left behind, and drops the oldest of them when there are many.
    fn leave_behind(&mut self, id: i32) {
        let Some(q) = self.queries.get_mut(&id) else { return };
        self.left_last += 1;
        q.left.set(self.left_last);
        let size = q.cells.iter().map(size_of_cell).sum();
        self.left.push_back((id, self.left_last, size));
        self.left_size += size;
        while self.left.len() > LEFT_MAX || (self.left.len() > 1 && self.left_size > LEFT_SIZE) {
            let Some((id, number, size)) = self.left.pop_front() else { return };
            self.left_size -= size;
            if self.queries.get(&id).is_some_and(|q| q.left.get() == number) {
                self.queries.remove(&id);
            }
        }
    }

    pub fn set(&mut self, query: i32, name: &str, v: Value) -> Result<()> {
        let q = self.query_mut(query)?;
        q.left.set(0);
        *q.param(name)? = Some(v);
        q.ran = false;
        Ok(())
    }

    /// Runs the statement with the values it has now, and goes before its first row.
    pub fn run(&mut self, query: i32) -> Result<()> {
        // when it fails there are no rows, not the ones of the run before
        let q = self.query_mut(query)?;
        (q.rows, q.at, q.ran) = (0, 0, false);
        q.left.set(0);
        q.cells = Vec::new();
        let q = self.query(query)?;
        let mut values = Vec::with_capacity(q.params.len());
        for (i, (name, v)) in q.params.iter().enumerate() {
            match v {
                Some(v) => values.push(v),
                None => bail!("the value {} is not set (SetNull makes it empty)", name.clone().unwrap_or_else(|| (i + 1).to_string())),
            }
        }
        let (names, cells) = {
            let mut st = self.db(q.db)?.conn.prepare_cached(&q.sql)?;
            let mut out = Vec::new();
            let mut rows = st.query(rusqlite::params_from_iter(values))?;
            while let Some(r) = rows.next()? {
                // a table may have got a column since Prepare: count them in the row
                let mut i = 0;
                while let Ok(v) = r.get_ref(i) {
                    out.push(owned(v));
                    i += 1;
                }
            }
            drop(rows);
            (st.column_names().map(str::to_string).collect::<Vec<_>>(), out)
        };
        let q = self.query_mut(query)?;
        (q.rows, q.at, q.ran) = (cells.len().checked_div(names.len()).unwrap_or(0), 0, true);
        (q.names, q.cells) = (names, cells);
        Ok(())
    }

    fn ready(&mut self, query: i32) -> Result<&mut Query> {
        if !self.query(query)?.ran {
            self.run(query)?;
        }
        let q = self.query_mut(query)?;
        q.left.set(0);
        Ok(q)
    }

    /// Goes to the next row; false after the last.
    pub fn fetch(&mut self, query: i32) -> Result<bool> {
        let q = self.ready(query)?;
        if q.at <= q.rows {
            q.at += 1;
        }
        Ok(q.at <= q.rows)
    }

    pub fn rows(&mut self, query: i32) -> Result<usize> {
        Ok(self.ready(query)?.rows)
    }

    pub fn cols(&self, query: i32) -> Result<usize> {
        Ok(self.used(query)?.names.len())
    }

    /// The name of column `i`, counted from 1.
    pub fn col_name(&self, query: i32, i: i32) -> Result<String> {
        let names = &self.used(query)?.names;
        match usize::try_from(i).ok().and_then(|i| i.checked_sub(1)).and_then(|i| names.get(i)) {
            Some(n) => Ok(n.clone()),
            None => bail!("column {i} is outside 1 to {}", names.len()),
        }
    }

    pub fn cell(&self, query: i32, name: &str) -> Result<&Value> {
        self.used(query)?.cell(name)
    }

    /// The cell at `row`, `col`, both counted from 1.
    pub fn cell_at(&self, query: i32, row: i32, col: i32) -> Result<&Value> {
        let q = self.used(query)?;
        let at = |n: i32, size: usize| usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).filter(|&n| n < size);
        let v = at(row, q.rows).zip(at(col, q.names.len())).and_then(|(r, c)| q.cells.get(r * q.names.len() + c));
        v.ok_or_else(|| DbError(format!("there is no cell in row {row}, column {col}")))
    }

    /// The whole result as CSV (RFC 4180) with the column names on the first line.
    pub fn csv(&mut self, query: i32) -> Result<Vec<u8>> {
        let q = self.ready(query)?;
        let mut out = Vec::new();
        csv_line(&mut out, q.names.iter().map(|n| n.as_bytes().to_vec()));
        for r in q.cells.chunks(q.names.len().max(1)) {
            csv_line(&mut out, r.iter().map(text_of));
        }
        Ok(out)
    }

    pub fn free(&mut self, query: i32) {
        if let Some(q) = self.queries.remove(&query)
            && self.owners.get(&q.owner) == Some(&query)
        {
            self.owners.remove(&q.owner);
        }
    }

    /// How many queries are kept.
    pub fn query_count(&self) -> usize {
        self.queries.len()
    }
}

fn journal(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))?.to_ascii_lowercase())
}

/// Asks for a journal mode and gives the one the file has then.
fn set_journal(conn: &Connection, mode: &str) -> Result<String> {
    Ok(conn.query_row(&format!("PRAGMA journal_mode={mode}"), [], |r| r.get::<_, String>(0))?.to_ascii_lowercase())
}

/// Whether the file is on another computer.
fn on_network(path: &Path) -> bool {
    let Ok(full) = path.canonicalize() else { return false };
    if cfg!(windows) {
        // a drive letter of a share is resolved to the share's name
        return full.to_string_lossy().starts_with(r"\\?\UNC\");
    }
    // the file systems, one to a line: "<what> <folder> <type> ..." on Linux and
    // "<what> on <folder> (<type>, ...)" from the mount command on macOS
    let mounts = if cfg!(target_os = "macos") {
        std::process::Command::new("/sbin/mount").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        std::fs::read_to_string("/proc/self/mounts")
    };
    is_network_mount(&mounts.unwrap_or_default(), &full)
}

/// The type of the mounted folder closest to the file.
pub fn is_network_mount(mounts: &str, file: &Path) -> bool {
    const KINDS: [&str; 10] = ["nfs", "nfs4", "cifs", "smb3", "smbfs", "afpfs", "webdav", "9p", "fuse.sshfs", "fuse.rclone"];
    let found = mounts.lines().filter_map(|l| {
        let (folder, kind) = match l.split_once(" on ").and_then(|(_, r)| r.rsplit_once(" (")) {
            Some((folder, r)) => (folder.to_string(), r.split([',', ')']).next()?),
            None => {
                let mut f = l.split(' ').skip(1);
                (f.next()?.replace("\\040", " "), f.next()?)
            }
        };
        file.starts_with(&folder).then_some((folder.len(), kind))
    });
    // of two on the same folder the later one covers the first
    found.max_by_key(|&(n, _)| n).is_some_and(|(_, kind)| KINDS.contains(&kind))
}

fn no_query() -> DbError {
    DbError("the query has no statement: use Prepare first (closing the database ends its queries)".to_string())
}

fn csv_line(out: &mut Vec<u8>, cells: impl Iterator<Item = Vec<u8>>) {
    let mut cells = cells.peekable();
    let (start, any) = (out.len(), cells.peek().is_some());
    for (i, c) in cells.enumerate() {
        if i > 0 {
            out.push(b',');
        }
        if c.iter().any(|b| matches!(b, b',' | b'"' | b'\r' | b'\n')) {
            out.push(b'"');
            for b in c {
                if b == b'"' {
                    out.push(b'"');
                }
                out.push(b);
            }
            out.push(b'"');
        } else {
            out.extend(c);
        }
    }
    // a line with nothing on it is no row to most programs
    if any && out.len() == start {
        out.extend(b"\"\"");
    }
    out.push(b'\n');
}

// ------------------------------------------------------------ values

/// A value to keep. Text of another program that is not UTF-8 is kept as its bytes.
fn owned(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::Integer(i),
        ValueRef::Real(f) => Value::Real(f),
        ValueRef::Text(b) => String::from_utf8(b.to_vec()).map_or_else(|e| Value::Blob(e.into_bytes()), Value::Text),
        ValueRef::Blob(b) => Value::Blob(b.to_vec()),
    }
}

/// About how much memory a kept value takes.
fn size_of_cell(v: &Value) -> usize {
    size_of::<Value>()
        + match v {
            Value::Text(s) => s.len(),
            Value::Blob(b) => b.len(),
            _ => 0,
        }
}

/// A BASIC number: a whole one is stored as an integer, so that 20 stays 20 and not 20.0.
pub fn number(v: f64) -> Result<Value> {
    if !v.is_finite() {
        bail!("{v} cannot be stored: it is not a number");
    }
    Ok(if v.fract() == 0.0 && v.abs() <= EXACT { Value::Integer(v as i64) } else { Value::Real(v) })
}

/// Text must be UTF-8, as the file says it is. Other bytes are refused rather than changed.
pub fn string(bytes: &[u8]) -> Result<Value> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(Value::Text(s.to_string())),
        Err(_) => bail!("the text is not UTF-8; store bytes that are not text with SetBlob"),
    }
}

/// A value as text: nothing for NULL, a number the way BASIC would write it without spaces.
pub fn text_of(v: &Value) -> Vec<u8> {
    match ValueRef::from(v) {
        ValueRef::Null => Vec::new(),
        ValueRef::Integer(i) => i.to_string().into_bytes(),
        ValueRef::Real(f) if f != 0.0 && !(1e-5..1e16).contains(&f.abs()) => format!("{f:e}").into_bytes(),
        ValueRef::Real(f) => f.to_string().into_bytes(),
        ValueRef::Text(b) | ValueRef::Blob(b) => b.to_vec(),
    }
}

/// A value as a number: 0 for NULL; text must hold a number.
pub fn number_of(v: &Value) -> Result<f64> {
    Ok(match v {
        Value::Null => 0.0,
        Value::Integer(i) => *i as f64,
        Value::Real(f) => *f,
        Value::Text(s) => match s.trim().parse::<f64>() {
            Ok(f) if f.is_finite() => f,
            _ => bail!("'{}' is not a number; read it with Str", s.chars().take(40).collect::<String>()),
        },
        Value::Blob(_) => bail!("the value is bytes, not a number; read it with Str"),
    })
}

/// A value as a whole number, exact over the whole range of `_INTEGER64`.
pub fn integer_of(v: &Value) -> Result<i64> {
    if let Value::Integer(i) = v {
        return Ok(*i);
    }
    if let Value::Text(s) = v
        && let Ok(i) = s.trim().parse::<i64>()
    {
        return Ok(i);
    }
    let f = number_of(v)?;
    if f.fract() != 0.0 || f.abs() > EXACT {
        bail!("{f} is not a whole number; read it with Num");
    }
    Ok(f as i64)
}
