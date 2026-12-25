//! Open databases and their queries. Both are numbers for the BASIC program: ids count up and
//! are never used twice, so a closed one is always told from an open one.
//!
//! A query runs to its end at once and keeps its rows, so a program that walks through them
//! holds no lock on the file, and may change the same table inside the loop.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OpenFlags, Statement};

use crate::copy::Copying;
use crate::{DbError, Result, bail};

/// How long a call waits for another program that is writing to the same file.
const BUSY_WAIT: Duration = Duration::from_secs(5);

/// Pages of the file SQLite may keep in memory, used as they are read: 16 MiB.
const CACHE_KIB: i64 = 16 * 1024;

/// How many queries that were left behind are kept, and the size of their rows in bytes.
const LEFT_MAX: usize = 1000;
const LEFT_SIZE: usize = 64 << 20;

/// The largest value SQLite stores.
pub(crate) const MAX_BYTES: usize = 1_000_000_000;

/// Up to this size the memory of a value or a result is kept for the next one.
const KEEP_SIZE: usize = 64 << 10;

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

pub(crate) struct Database {
    /// A backup that is made in steps. It stands before `conn`: SQLite wants it ended first.
    pub(crate) copying: Option<Copying>,
    pub(crate) conn: Connection,
    pub(crate) path: PathBuf,
    read_only: bool,
    limit: Option<Limit>,
}

/// How long one call may work.
struct Limit {
    start: Instant,
    millis: u64,
    /// When the call that runs now has to be done, in milliseconds from `start`.
    until: Arc<AtomicU64>,
}

pub(crate) struct Query {
    db: i32,
    owner: i64,
    pub(crate) sql: String,
    /// Only these rows of the result: how many, and how many are left out before them.
    pub(crate) page: Option<(i64, i64)>,
    /// Parameter names as written in the statement (`:name`), and their values.
    params: Vec<(Option<String>, Option<Value>)>,
    pub(crate) names: Vec<String>,
    pub(crate) cells: Cells,
    pub(crate) rows: usize,
    /// The row that is read, counted from 1; 0 is before the first.
    pub(crate) at: usize,
    pub(crate) ran: bool,
    /// Its number in `Store::left`; 0 when it is not left behind.
    left: Cell<u64>,
}

/// The cells of all rows, one row after the other. The texts stand in one piece of memory: a
/// million rows are a few large pieces then, and not one for each text.
#[derive(Default)]
pub(crate) struct Cells {
    list: Vec<Kept>,
    bytes: Vec<u8>,
}

enum Kept {
    Null,
    Integer(i64),
    Real(f64),
    /// Where it starts in the bytes, and its length: SQLite has no value above 2 GB.
    Text(usize, u32),
    Blob(usize, u32),
}

impl Cells {
    /// Takes the cells away. A small piece of memory is used again.
    fn clear(&mut self) {
        if self.size() > KEEP_SIZE {
            *self = Cells::default();
        }
        self.list.clear();
        self.bytes.clear();
    }

    fn push(&mut self, v: ValueRef<'_>) -> Result<()> {
        let start = self.bytes.len();
        let size = if let ValueRef::Text(b) | ValueRef::Blob(b) = v { b.len() } else { 0 };
        if self.list.try_reserve(1).is_err() || self.bytes.try_reserve(size).is_err() {
            bail!("the result does not fit in memory after {} values: ask for fewer rows, or use Page", self.list.len());
        }
        self.list.push(match v {
            ValueRef::Null => Kept::Null,
            ValueRef::Integer(i) => Kept::Integer(i),
            ValueRef::Real(f) => Kept::Real(f),
            ValueRef::Text(b) | ValueRef::Blob(b) => {
                self.bytes.extend_from_slice(b);
                // text of another program that is not UTF-8 is kept as bytes
                let is_text = matches!(v, ValueRef::Text(_)) && std::str::from_utf8(b).is_ok();
                if is_text { Kept::Text(start, b.len() as u32) } else { Kept::Blob(start, b.len() as u32) }
            }
        });
        Ok(())
    }

    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(crate) fn get(&self, i: usize) -> Option<ValueRef<'_>> {
        self.list.get(i).map(|c| self.value(c))
    }

    fn value(&self, c: &Kept) -> ValueRef<'_> {
        let part = |at: usize, len: u32| &self.bytes[at..at + len as usize];
        match *c {
            Kept::Null => ValueRef::Null,
            Kept::Integer(i) => ValueRef::Integer(i),
            Kept::Real(f) => ValueRef::Real(f),
            Kept::Text(at, len) => ValueRef::Text(part(at, len)),
            Kept::Blob(at, len) => ValueRef::Blob(part(at, len)),
        }
    }

    /// The rows, each with this many cells.
    pub(crate) fn rows(&self, cols: usize) -> impl Iterator<Item = impl Iterator<Item = ValueRef<'_>>> {
        self.list.chunks(cols.max(1)).map(|row| row.iter().map(|c| self.value(c)))
    }

    /// About how much memory they take.
    fn size(&self) -> usize {
        self.list.capacity() * size_of::<Kept>() + self.bytes.capacity()
    }
}

impl Query {
    fn cell(&self, name: &str) -> Result<ValueRef<'_>> {
        let col = self.column(name)?;
        if self.at == 0 || self.at > self.rows {
            bail!("there is no row to read '{name}' from: use it after Fetch returned -1");
        }
        Ok(self.cells.get((self.at - 1) * self.names.len() + col).unwrap_or(ValueRef::Null))
    }

    fn column(&self, name: &str) -> Result<usize> {
        let name = name.trim();
        match self.names.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            Some(i) => Ok(i),
            None if self.names.is_empty() => bail!("the statement gives no columns, so there is no '{name}'"),
            None => bail!("no column '{name}'; the query gives {}", self.names.join(", ")),
        }
    }

    /// Which value has this name.
    fn param(&self, name: &str) -> Result<usize> {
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
        Ok(i)
    }

    /// The values in the order of the statement; every one must be set.
    fn values(&self) -> Result<Vec<&Value>> {
        let mut out = Vec::with_capacity(self.params.len());
        for (i, (name, v)) in self.params.iter().enumerate() {
            match v {
                Some(v) => out.push(v),
                None => bail!("the value {} is not set (SetNull makes it empty)", name.clone().unwrap_or_else(|| (i + 1).to_string())),
            }
        }
        Ok(out)
    }
}

impl Store {
    fn new_id(&mut self) -> i32 {
        self.last_id += 1;
        self.last_id
    }

    /// The database a call works on; the time of [`Store::time_limit`] starts here.
    pub(crate) fn db(&self, id: i32) -> Result<&Database> {
        let d = self.dbs.get(&id).ok_or_else(not_open)?;
        if let Some(l) = &d.limit {
            l.until.store(l.start.elapsed().as_millis() as u64 + l.millis, Ordering::Relaxed);
        }
        Ok(d)
    }

    pub(crate) fn db_mut(&mut self, id: i32) -> Result<&mut Database> {
        self.db(id)?;
        self.dbs.get_mut(&id).ok_or_else(not_open)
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

    pub(crate) fn query_mut(&mut self, id: i32) -> Result<&mut Query> {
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
        conn.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())).map_err(|e| {
            let e = DbError::from(e);
            DbError(format!("{}: {}", path.display(), e.0), e.1)
        })?;
        // the fast mode needs memory shared between the programs, which a network drive has not
        if !read_only && journal(&conn)? == "wal" && on_network(path) && set_journal(&conn, "delete")? != "delete" {
            bail!("{} is in the fast mode, which does not work on a network drive, and another program has it open", path.display());
        }
        let id = self.new_id();
        self.dbs.insert(id, Database { copying: None, conn, path: path.to_path_buf(), read_only, limit: None });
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

    /// Stops a call that works longer than this; 0 takes the limit away.
    pub fn time_limit(&mut self, db: i32, seconds: f64) -> Result<()> {
        let millis = millis(seconds, "TimeLimit")?;
        let d = self.db_mut(db)?;
        d.limit = None;
        d.conn.progress_handler(0, None::<fn() -> bool>)?;
        if millis > 0 {
            let (start, until) = (Instant::now(), Arc::new(AtomicU64::new(u64::MAX)));
            let seen = until.clone();
            // about every 10,000 steps of SQLite, which is well below a millisecond
            d.conn.progress_handler(10_000, Some(move || start.elapsed().as_millis() as u64 > seen.load(Ordering::Relaxed)))?;
            d.limit = Some(Limit { start, millis, until });
        }
        Ok(())
    }

    /// How long a call waits for another program that is writing to the same file.
    pub fn busy_wait(&self, db: i32, seconds: f64) -> Result<()> {
        Ok(self.db(db)?.conn.busy_timeout(Duration::from_millis(millis(seconds, "BusyWait")?))?)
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
        let part = part_of(d, to)?;
        let Some(name) = part.to_str() else { bail!("the file name is not valid text: {}", to.display()) };
        let done = d.conn.execute("VACUUM INTO ?1", [name]).map_err(DbError::from);
        let done = done.and_then(|_| put_in_place(&part, to));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    // -------------------------------------------------------- queries

    /// Checks a statement and keeps it. `old` is the query it replaces (0: none), `owner` the
    /// address of the variable that has it (0: not known).
    pub fn prepare(&mut self, db: i32, old: i32, owner: i64, sql: &str) -> Result<i32> {
        self.prepare_named(db, old, owner, sql, None)
    }

    /// The same for a statement made here, whose values are `?` with these names.
    pub(crate) fn prepare_named(&mut self, db: i32, old: i32, owner: i64, sql: &str, names: Option<Vec<(String, Option<Value>)>>) -> Result<i32> {
        let q = {
            let st = self.db(db)?.conn.prepare_cached(sql)?;
            Query {
                db,
                owner,
                sql: sql.to_string(),
                page: None,
                params: match names {
                    Some(names) => names.into_iter().map(|(n, v)| (Some(format!(":{n}")), v)).collect(),
                    None => (1..=st.parameter_count()).map(|i| (st.parameter_name(i).map(str::to_string), None)).collect(),
                },
                names: st.column_names().map(str::to_string).collect(),
                cells: Cells::default(),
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
        let size = q.cells.size();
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
        *self.place(query, name)? = Some(v);
        Ok(())
    }

    pub fn set_bytes(&mut self, query: i32, name: &str, bytes: &[u8]) -> Result<()> {
        fits(bytes)?;
        self.set(query, name, Value::Blob(bytes.to_vec()))
    }

    /// Text must be UTF-8, as the file says it is. Other bytes are refused rather than changed.
    pub fn set_text(&mut self, query: i32, name: &str, text: &[u8]) -> Result<()> {
        fits(text)?;
        let Ok(text) = std::str::from_utf8(text) else { bail!("the text is not UTF-8; store bytes that are not text with SetBlob") };
        match self.place(query, name)? {
            // the memory of the text before it is used again
            Some(Value::Text(s)) if s.capacity() <= KEEP_SIZE => {
                s.clear();
                s.push_str(text);
            }
            other => *other = Some(Value::Text(text.to_string())),
        }
        Ok(())
    }

    /// Where a value of the statement is kept; what it gave before is out of date.
    fn place(&mut self, query: i32, name: &str) -> Result<&mut Option<Value>> {
        let q = self.query_mut(query)?;
        q.left.set(0);
        let i = q.param(name)?;
        q.ran = false;
        Ok(&mut q.params[i].1)
    }

    /// Runs the statement with the values it has now, and goes before its first row.
    pub fn run(&mut self, query: i32) -> Result<()> {
        // when it fails there are no rows, not the ones of the run before
        let q = self.query_mut(query)?;
        (q.rows, q.at, q.ran) = (0, 0, false);
        q.left.set(0);
        q.cells.clear();
        let mut cells = std::mem::take(&mut q.cells);
        let names = self.read(query, &mut cells)?;
        let q = self.query_mut(query)?;
        if let Some(names) = names {
            q.names = names;
        }
        (q.rows, q.ran) = (cells.len().checked_div(q.names.len()).unwrap_or(0), true);
        q.cells = cells;
        Ok(())
    }

    /// Puts all rows in `cells`, and gives the names of the columns when they are not the ones
    /// the query has.
    fn read(&self, query: i32, cells: &mut Cells) -> Result<Option<Vec<String>>> {
        let q = self.query(query)?;
        let values = q.values()?;
        let conn = &self.db(q.db)?.conn;
        // a page would name two equal columns apart: it takes the names of the statement
        let (mut st, own) = match q.page {
            None => (conn.prepare_cached(&q.sql)?, None),
            Some((size, skip)) => {
                let own = new_names(&*conn.prepare_cached(&q.sql)?, &q.names).unwrap_or_else(|| q.names.clone());
                (around(conn, &q.sql, "SELECT * FROM", &format!("LIMIT {size} OFFSET {skip}"))?, Some(own))
            }
        };
        let mut rows = st.query(rusqlite::params_from_iter(values))?;
        while let Some(r) = rows.next()? {
            // a table may have got a column since Prepare: count them in the row
            let mut i = 0;
            while let Ok(v) = r.get_ref(i) {
                cells.push(v)?;
                i += 1;
            }
        }
        drop(rows);
        let count = st.column_count();
        Ok(own.filter(|own| own.len() == count).or_else(|| new_names(&st, &q.names)))
    }

    pub(crate) fn ready(&mut self, query: i32) -> Result<&mut Query> {
        if !self.query(query)?.ran {
            self.run(query)?;
        }
        let q = self.query_mut(query)?;
        q.left.set(0);
        Ok(q)
    }

    /// How many rows the statement gives without its page.
    pub fn total(&self, query: i32) -> Result<i64> {
        let q = self.used(query)?;
        let values = q.values()?;
        let conn = &self.db(q.db)?.conn;
        // the statement as it is first: a mistake in it gets SQLite's own message
        conn.prepare_cached(&q.sql)?;
        Ok(around(conn, &q.sql, "SELECT count(*) FROM", "")?.query_row(rusqlite::params_from_iter(values), |r| r.get(0))?)
    }

    /// How SQLite will search, one step to a line.
    pub fn plan(&self, query: i32) -> Result<String> {
        let q = self.used(query)?;
        let mut st = self.db(q.db)?.conn.prepare(&format!("EXPLAIN QUERY PLAN {}", q.sql))?;
        let mut rows = st.raw_query();
        let (mut out, mut depth) = (String::new(), HashMap::new());
        while let Some(r) = rows.next()? {
            let (id, parent, what): (i64, i64, String) = (r.get(0)?, r.get(1)?, r.get(3)?);
            let d = depth.get(&parent).map_or(0, |d| d + 1);
            depth.insert(id, d);
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&"  ".repeat(d));
            out.push_str(&what);
        }
        Ok(out)
    }

    /// Goes to the first row; false when there is none.
    pub fn first(&mut self, query: i32) -> Result<bool> {
        let q = self.ready(query)?;
        q.at = 1;
        Ok(q.rows > 0)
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

    pub fn cell(&self, query: i32, name: &str) -> Result<ValueRef<'_>> {
        self.used(query)?.cell(name)
    }

    /// The cell at `row`, `col`, both counted from 1.
    pub fn cell_at(&self, query: i32, row: i32, col: i32) -> Result<ValueRef<'_>> {
        let q = self.used(query)?;
        let at = |n: i32, size: usize| usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).filter(|&n| n < size);
        let v = at(row, q.rows).zip(at(col, q.names.len())).and_then(|(r, c)| q.cells.get(r * q.names.len() + c));
        v.ok_or_else(|| DbError::new(format!("there is no cell in row {row}, column {col}")))
    }

    /// Writes cells as text into `out`, as many as fit, and gives the bytes that were used: the
    /// length of each in 4 bytes (the lowest first), then its text. `col` is the column from 1,
    /// or 0 for the cells of all columns, and `done` how many of them were read before. When
    /// not even one fits, nothing is written and the answer is the size it needs.
    pub fn block(&self, query: i32, col: usize, done: usize, out: &mut [u8]) -> Result<usize> {
        let q = self.used(query)?;
        let cols = q.names.len();
        if col > cols {
            bail!("column {col} is outside 1 to {cols}");
        }
        if done > q.cells.len() {
            return Ok(0);
        }
        let (first, step) = if col == 0 { (0, 1) } else { (col - 1, cols) };
        let (mut used, mut text) = (0, Vec::new());
        for i in (done..).map(|n| first + n * step) {
            let Some(v) = q.cells.get(i) else { break };
            let v = plain(v, &mut text);
            let end = used + 4 + v.len();
            let Some(to) = out.get_mut(used..end) else { return Ok(if used == 0 { end } else { used }) };
            to[..4].copy_from_slice(&(v.len() as u32).to_le_bytes());
            to[4..].copy_from_slice(v);
            used = end;
        }
        Ok(used)
    }

    /// The whole result as CSV (RFC 4180) with the column names on the first line.
    pub fn csv(&mut self, query: i32) -> Result<Vec<u8>> {
        let q = self.ready(query)?;
        let mut out = Vec::new();
        csv_line(&mut out, q.names.iter().map(|n| ValueRef::Text(n.as_bytes())));
        for row in q.cells.rows(q.names.len()) {
            csv_line(&mut out, row);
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

/// Before a copy is made of a value that SQLite would refuse.
fn fits(value: &[u8]) -> Result<()> {
    if value.len() > MAX_BYTES {
        bail!("the value is too large: {} bytes, and {MAX_BYTES} are possible", value.len());
    }
    Ok(())
}

fn not_open() -> DbError {
    DbError::new("the database is not open")
}

fn millis(seconds: f64, what: &str) -> Result<u64> {
    if !(0.0..=1_000_000.0).contains(&seconds) {
        bail!("{what} needs a number of seconds from 0 to 1000000");
    }
    Ok((seconds * 1000.0).ceil() as u64)
}

/// The statement as a table inside another one: `<before> (<sql>) <after>`.
fn around<'c>(conn: &'c Connection, sql: &str, before: &str, after: &str) -> Result<rusqlite::CachedStatement<'c>> {
    // the line breaks end a comment on the last line
    let sql = sql.trim_end().trim_end_matches(';');
    match conn.prepare_cached(&format!("{before} (\n{sql}\n) {after}")) {
        Ok(st) => Ok(st),
        Err(_) => bail!("Page and Total need one SELECT statement, with nothing behind it"),
    }
}

/// The file a copy is written to until it is complete.
pub(crate) fn part_of(d: &Database, to: &Path) -> Result<PathBuf> {
    if to.as_os_str().is_empty() {
        bail!("Backup needs a file name");
    }
    if same_file(&d.path, to) {
        bail!("the backup cannot be the database itself: {}", to.display());
    }
    Ok(new_part(to))
}

pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// The name `<file>.part`, with an older one of a stopped program removed.
pub(crate) fn new_part(to: &Path) -> PathBuf {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    part
}

/// Gives a complete file its name; an older one is replaced.
pub(crate) fn put_in_place(part: &Path, to: &Path) -> Result<()> {
    // on the disk before it replaces the older file: SQLite does not wait for that here
    let synced = std::fs::OpenOptions::new().write(true).open(part).and_then(|f| f.sync_all());
    synced.and_then(|()| std::fs::rename(part, to)).map_err(|e| DbError::new(format!("cannot write {}: {e}", to.display())))
}

pub(crate) fn journal(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))?.to_ascii_lowercase())
}

/// Asks for a journal mode and gives the one the file has then.
fn set_journal(conn: &Connection, mode: &str) -> Result<String> {
    Ok(conn.query_row(&format!("PRAGMA journal_mode={mode}"), [], |r| r.get::<_, String>(0))?.to_ascii_lowercase())
}

/// Whether the file is on another computer.
pub(crate) fn on_network(path: &Path) -> bool {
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

/// The names of the columns of a statement; nothing when they are the ones in `now`.
fn new_names(st: &Statement, now: &[String]) -> Option<Vec<String>> {
    let same = st.column_count() == now.len() && now.iter().enumerate().all(|(i, n)| st.column_name(i).is_ok_and(|c| c == n));
    (!same).then(|| st.column_names().map(str::to_string).collect())
}

fn no_query() -> DbError {
    DbError::new("the query has no statement: use Prepare first (closing the database ends its queries)")
}

pub(crate) fn csv_line<'a>(out: &mut Vec<u8>, cells: impl Iterator<Item = ValueRef<'a>>) {
    let (start, mut any) = (out.len(), false);
    for v in cells {
        if any {
            out.push(b',');
        }
        any = true;
        let (ValueRef::Text(c) | ValueRef::Blob(c)) = v else {
            put_text(out, v);
            continue;
        };
        if c.iter().any(|b| matches!(b, b',' | b'"' | b'\r' | b'\n')) {
            out.push(b'"');
            for part in c.split_inclusive(|&b| b == b'"') {
                out.extend_from_slice(part);
                if part.ends_with(b"\"") {
                    out.push(b'"');
                }
            }
            out.push(b'"');
        } else {
            out.extend_from_slice(c);
        }
    }
    // a line with nothing on it is no row to most programs
    if any && out.len() == start {
        out.extend_from_slice(b"\"\"");
    }
    out.push(b'\n');
}

// ------------------------------------------------------------ values

/// A value to keep. Text of another program that is not UTF-8 is kept as its bytes.
pub(crate) fn owned(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::Integer(i),
        ValueRef::Real(f) => Value::Real(f),
        ValueRef::Text(b) => String::from_utf8(b.to_vec()).map_or_else(|e| Value::Blob(e.into_bytes()), Value::Text),
        ValueRef::Blob(b) => Value::Blob(b.to_vec()),
    }
}

/// A BASIC number: a whole one is stored as an integer, so that 20 stays 20 and not 20.0.
pub fn number(v: f64) -> Result<Value> {
    if !v.is_finite() {
        bail!("{v} cannot be stored: it is not a number");
    }
    Ok(if v.fract() == 0.0 && v.abs() <= EXACT { Value::Integer(v as i64) } else { Value::Real(v) })
}

/// Adds a value as text: nothing for NULL, a number the way BASIC would write it without spaces.
pub(crate) fn put_text(out: &mut Vec<u8>, v: ValueRef<'_>) {
    use std::io::Write;
    // writing to memory cannot fail
    let _ = match v {
        ValueRef::Null => Ok(()),
        ValueRef::Integer(i) => write!(out, "{i}"),
        ValueRef::Real(f) if f != 0.0 && !(1e-5..1e16).contains(&f.abs()) => write!(out, "{f:e}"),
        ValueRef::Real(f) => write!(out, "{f}"),
        ValueRef::Text(b) | ValueRef::Blob(b) => out.write_all(b),
    };
}

/// The same without a copy of a text; a number is written to `space`.
pub(crate) fn plain<'a>(v: ValueRef<'a>, space: &'a mut Vec<u8>) -> &'a [u8] {
    if let ValueRef::Text(b) | ValueRef::Blob(b) = v {
        return b;
    }
    space.clear();
    put_text(space, v);
    space
}

pub fn text_of(v: ValueRef<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    put_text(&mut out, v);
    out
}

/// A value as a number: 0 for NULL; text must hold a number.
pub fn number_of(v: ValueRef<'_>) -> Result<f64> {
    Ok(match v {
        ValueRef::Null => 0.0,
        ValueRef::Integer(i) => i as f64,
        ValueRef::Real(f) => f,
        ValueRef::Text(b) => {
            let s = String::from_utf8_lossy(b);
            match s.trim().parse::<f64>() {
                Ok(f) if f.is_finite() => f,
                _ => bail!("'{}' is not a number; read it with Str", s.chars().take(40).collect::<String>()),
            }
        }
        ValueRef::Blob(_) => bail!("the value is bytes, not a number; read it with Str"),
    })
}

/// A value as a whole number, exact over the whole range of `_INTEGER64`.
pub fn integer_of(v: ValueRef<'_>) -> Result<i64> {
    if let ValueRef::Integer(i) = v {
        return Ok(i);
    }
    if let ValueRef::Text(b) = v
        && let Ok(i) = String::from_utf8_lossy(b).trim().parse::<i64>()
    {
        return Ok(i);
    }
    let f = number_of(v)?;
    if f.fract() != 0.0 || f.abs() > EXACT {
        bail!("{f} is not a whole number; read it with Num");
    }
    Ok(f as i64)
}
