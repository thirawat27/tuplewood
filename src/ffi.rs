//! `qb_db_*` exports for `bas/db.bas` (`DECLARE DYNAMIC LIBRARY "qb_tuplewood"`).
//!
//! Conventions (the same as the dataframe package's):
//! - Text comes in as (pointer, length): BASIC passes `_OFFSET(s$)`, `LEN(s$)`.
//! - Databases and queries are handles (LONGs from 1) into a store of this thread.
//! - A call that fails returns its failure value and leaves a message read with
//!   [`qb_db_error_len`] / [`qb_db_error_copy`]; a call that works clears it.
//! - Text results go to a result buffer: the call returns the length, and
//!   [`qb_db_result_copy`] reads it, once.
//!   The texts of rows ([`qb_db_str`], [`qb_db_block`]) go to memory of the caller at once.
//! - What programs call less often is in [`qb_db_ask`], [`qb_db_query_ask`] and [`qb_db_build`],
//!   which take the name of what is wanted.
//! - The module looks at [`LEVEL`] when it opens a database.

use std::cell::RefCell;
use std::path::PathBuf;

use rusqlite::types::{Value, ValueRef};

use crate::store::{Store, integer_of, number, number_of, plain, text_of};
use crate::{DbError, Result, bail};

#[derive(Default)]
struct State {
    store: Store,
    result: Vec<u8>,
    error: Vec<u8>,
    /// What SQLite calls the error; see [`crate::DbError`].
    code: i32,
}

/// Goes up when `bas/db.bas` needs functions that an older library has not.
const LEVEL: i64 = 3;

impl State {
    fn text_result(&mut self, s: Vec<u8>) -> i64 {
        self.result = s;
        self.result.len() as i64
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Runs `f` on the state; an error becomes the message and `fail` is returned.
fn run<T>(fail: T, f: impl FnOnce(&mut State) -> Result<T>) -> T {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        match f(&mut s) {
            Ok(v) => {
                s.error.clear();
                s.code = 0;
                v
            }
            Err(e) => {
                s.error = e.0.into_bytes();
                s.code = e.1;
                fail
            }
        }
    })
}

/// # Safety
/// `p` readable for `len` bytes when `len > 0`.
unsafe fn bytes<'a>(p: *const u8, len: i64) -> &'a [u8] {
    if len <= 0 || p.is_null() {
        return &[];
    }
    // SAFETY: caller contract.
    unsafe { std::slice::from_raw_parts(p, len as usize) }
}

fn utf8<'a>(b: &'a [u8], what: &str) -> Result<&'a str> {
    match std::str::from_utf8(b) {
        Ok(s) => Ok(s),
        Err(_) => bail!("{what} is not UTF-8 text"),
    }
}

/// A file name as OPEN reads one: this system's separators.
fn user_path(b: &[u8]) -> Result<PathBuf> {
    let s = utf8(b, "the file name")?;
    Ok(PathBuf::from(if cfg!(windows) { s.replace('/', "\\") } else { s.replace('\\', "/") }))
}

fn copy_out(src: &[u8], dst: *mut u8, cap: i64) -> i64 {
    let n = src.len().min(cap.max(0) as usize);
    if n > 0 && !dst.is_null() {
        // SAFETY: caller passes a buffer of at least `cap` bytes.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst, n) };
    }
    n as i64
}

/// Copies the result and gives its memory back.
///
/// # Safety
/// `dst` writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_result_copy(dst: *mut u8, cap: i64) -> i64 {
    let result = STATE.with(|s| std::mem::take(&mut s.borrow_mut().result));
    copy_out(&result, dst, cap)
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_error_len() -> i64 {
    STATE.with(|s| s.borrow().error.len() as i64)
}

/// Copies the message. With `cap` -1 it copies nothing and gives [`LEVEL`]: a library before
/// there were levels has this function too, and gives 0.
///
/// # Safety
/// `dst` writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_error_copy(dst: *mut u8, cap: i64) -> i64 {
    if cap == -1 {
        return LEVEL;
    }
    STATE.with(|s| copy_out(&s.borrow().error, dst, cap))
}

/// The code SQLite gave the last error, 0 when it is not one of SQLite.
#[unsafe(no_mangle)]
pub extern "C" fn qb_db_error_code() -> i32 {
    STATE.with(|s| s.borrow().code)
}

/// A code as a word (result buffer).
#[unsafe(no_mangle)]
pub extern "C" fn qb_db_error_kind(code: i32) -> i64 {
    STATE.with(|s| s.borrow_mut().text_result(DbError::kind(code).as_bytes().to_vec()))
}

// ------------------------------------------------------------ databases

/// Opens a file; the handle, or 0.
///
/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_open(p: *const u8, l: i64, read_only: i32) -> i32 {
    let name = unsafe { bytes(p, l) };
    run(0, |st| st.store.open(&user_path(name)?, read_only != 0))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_close(db: i32) -> i32 {
    run(0, |st| st.store.close(db).map(|()| 1))
}

/// Runs one or more statements; 1 when done.
///
/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_exec(db: i32, p: *const u8, l: i64) -> i32 {
    let sql = unsafe { bytes(p, l) };
    run(0, |st| st.store.exec(db, utf8(sql, "the SQL")?).map(|()| 1))
}

/// The first value of the first row as a number; 0 when there is no row.
///
/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_one_num(db: i32, p: *const u8, l: i64) -> f64 {
    let sql = unsafe { bytes(p, l) };
    run(0.0, |st| st.store.one(db, utf8(sql, "the SQL")?)?.map_or(Ok(0.0), |v| number_of((&v).into())))
}

/// The first value of the first row as text (result buffer); its length, or -1.
///
/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_one_text(db: i32, p: *const u8, l: i64) -> i64 {
    let sql = unsafe { bytes(p, l) };
    run(-1, |st| {
        let v = st.store.one(db, utf8(sql, "the SQL")?)?;
        Ok(st.text_result(v.as_ref().map(|v| text_of(v.into())).unwrap_or_default()))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_last_id(db: i32) -> i64 {
    run(0, |st| st.store.last_id(db))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_changes(db: i32) -> i64 {
    run(0, |st| st.store.changes(db))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_begin(db: i32) -> i32 {
    run(0, |st| st.store.begin(db).map(|()| 1))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_fast(db: i32, on: i32) -> i32 {
    run(0, |st| st.store.fast(db, on != 0).map(|()| 1))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_in_transaction(db: i32) -> i32 {
    run(0, |st| st.store.in_transaction(db).map(i32::from))
}

/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_has_table(db: i32, p: *const u8, l: i64) -> i32 {
    let name = unsafe { bytes(p, l) };
    run(0, |st| st.store.has_table(db, utf8(name, "the name")?).map(i32::from))
}

/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_backup(db: i32, p: *const u8, l: i64) -> i32 {
    let name = unsafe { bytes(p, l) };
    run(0, |st| st.store.backup(db, &user_path(name)?).map(|()| 1))
}

/// Everything else a database does, by its name, with up to three texts. The answer is text
/// (result buffer): its length, or -1.
///
/// # Safety
/// Each pointer readable for the length after it.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn qb_db_ask(db: i32, wp: *const u8, wl: i64, ap: *const u8, al: i64, bp: *const u8, bl: i64, cp: *const u8, cl: i64) -> i64 {
    let (what, raw, b, c) = unsafe { (bytes(wp, wl), bytes(ap, al), bytes(bp, bl), bytes(cp, cl)) };
    run(-1, |st| {
        let s = &mut st.store;
        let a = utf8(raw, "the text")?;
        // CSV says itself which of its lines is not UTF-8
        if what == b"importcsv" || what == b"importframe" {
            let c = utf8(c, "the separator")?;
            let count = if what == b"importcsv" { s.import_csv(db, a, b, c, None)? } else { s.import_csv(db, a, b, ",", Some(c))? };
            return Ok(st.text_result(count.to_string().into_bytes()));
        }
        let (b, c) = (utf8(b, "the text")?, utf8(c, "the text")?);
        let on = a == "1";
        let nothing = |()| Vec::new();
        let done = match what {
            b"count" => s.count(db, a, b, c)?.to_string().into_bytes(),
            b"exists" => flag(s.exists(db, a, b, c)?),
            b"lookup" => {
                // two names in one text: a name has no line end
                let Some((want, column)) = b.split_once('\n') else { bail!("Lookup needs two columns") };
                s.lookup(db, a, want, column, c)?
            }
            b"createtable" => s.create_table(db, a, b).map(nothing)?,
            b"addcolumn" => s.add_column(db, a, b).map(nothing)?,
            b"createindex" => s.create_index(db, a, b, c == "1").map(nothing)?,
            b"createsearch" => s.create_search(db, a, b).map(nothing)?,
            b"columntype" => s.column_type(db, a, b)?.map_or_else(Vec::new, |t| format!("+{t}").into_bytes()),
            b"version" => s.version(db)?.to_string().into_bytes(),
            b"migrate" => flag(s.migrate(db, a, b)?),
            b"savepoint" => s.savepoint(db, a).map(nothing)?,
            b"release" => s.release(db, a).map(nothing)?,
            b"rollbackto" => s.rollback_to(db, a).map(nothing)?,
            b"pragma" => s.pragma(db, a)?,
            b"setpragma" => s.set_pragma(db, a, b).map(nothing)?,
            b"foreignkeys" => s.foreign_keys(db, on).map(nothing)?,
            b"busywait" => s.busy_wait(db, seconds(a)?).map(nothing)?,
            b"timelimit" => s.time_limit(db, seconds(a)?).map(nothing)?,
            b"check" => s.check(db)?.into_bytes(),
            b"vacuum" => s.vacuum(db).map(nothing)?,
            b"attach" => s.attach(db, &user_path(raw)?, b).map(nothing)?,
            b"detach" => s.detach(db, a).map(nothing)?,
            b"loadcsv" => s.load_csv(db, a, &user_path(b.as_bytes())?, c)?.to_string().into_bytes(),
            b"backupstart" => s.backup_start(db, &user_path(raw)?).map(nothing)?,
            b"backupstep" => flag(s.backup_step(db, whole(a)?)?),
            b"backuppercent" => s.backup_percent(db)?.to_string().into_bytes(),
            b"restore" => s.restore(db, &user_path(raw)?).map(nothing)?,
            _ => bail!("the library does not know '{}'", String::from_utf8_lossy(what)),
        };
        Ok(st.text_result(done))
    })
}

fn flag(on: bool) -> Vec<u8> {
    if on { b"1".to_vec() } else { b"0".to_vec() }
}

fn seconds(text: &str) -> Result<f64> {
    // BASIC writes a very small number as 1D-05
    match text.trim().replace('D', "E").parse() {
        Ok(v) => Ok(v),
        Err(_) => bail!("'{text}' is not a number of seconds"),
    }
}

fn whole<T: std::str::FromStr>(text: &str) -> Result<T> {
    match text.trim().parse() {
        Ok(v) => Ok(v),
        Err(_) => bail!("'{text}' is not a whole number here"),
    }
}

// ------------------------------------------------------------ queries

/// Checks a statement and keeps it in `old` (0: a new query); the handle, or 0. `owner` is the
/// address of the variable that has the query.
///
/// # Safety
/// `p` readable for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_prepare(db: i32, old: i32, owner: i64, p: *const u8, l: i64) -> i32 {
    let sql = unsafe { bytes(p, l) };
    run(0, |st| st.store.prepare(db, old, owner, utf8(sql, "the SQL")?))
}

/// Makes a statement from names, see [`Store::build`], and keeps it like [`qb_db_prepare`].
///
/// # Safety
/// Each pointer readable for the length after it.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn qb_db_build(
    db: i32,
    old: i32,
    owner: i64,
    wp: *const u8,
    wl: i64,
    tp: *const u8,
    tl: i64,
    ap: *const u8,
    al: i64,
    bp: *const u8,
    bl: i64,
) -> i32 {
    let (what, table, a, b) = unsafe { (bytes(wp, wl), bytes(tp, tl), bytes(ap, al), bytes(bp, bl)) };
    run(0, |st| st.store.build(db, (old, owner), utf8(what, "the name")?, utf8(table, "the table")?, utf8(a, "the text")?, utf8(b, "the text")?))
}

/// Everything else a query does, by its name, with up to two texts. The answer is text (result
/// buffer): its length, or -1.
///
/// # Safety
/// Each pointer readable for the length after it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_query_ask(q: i32, wp: *const u8, wl: i64, ap: *const u8, al: i64, bp: *const u8, bl: i64) -> i64 {
    let (what, raw, b) = unsafe { (bytes(wp, wl), bytes(ap, al), bytes(bp, bl)) };
    run(-1, |st| {
        let s = &mut st.store;
        let a = utf8(raw, "the text")?;
        let nothing = |()| Vec::new();
        let done = match what {
            b"first" => flag(s.first(q)?),
            b"page" => s.page(q, whole(a)?, whole(utf8(b, "the text")?)?).map(nothing)?,
            b"total" => s.total(q)?.to_string().into_bytes(),
            b"plan" => s.plan(q)?.into_bytes(),
            b"framehead" => s.frame_head(q)?,
            b"json" => s.json(q)?,
            b"savejson" => s.save_json(q, &user_path(raw)?).map(nothing)?,
            b"savecsv" => s.save_csv(q, &user_path(raw)?, b == b"1").map(nothing)?,
            b"setfile" => s.set_file(q, a, &user_path(b)?).map(nothing)?,
            b"savefile" => s.save_file(q, a, &user_path(b)?).map(nothing)?,
            _ => bail!("the library does not know '{}'", String::from_utf8_lossy(what)),
        };
        Ok(st.text_result(done))
    })
}

/// Sets a value to text (`kind` 0), bytes (1) or NULL (2).
///
/// # Safety
/// `np` readable for `nl` bytes, `p` for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_set_text(q: i32, np: *const u8, nl: i64, p: *const u8, l: i64, kind: i32) -> i32 {
    let (name, v) = unsafe { (bytes(np, nl), bytes(p, l)) };
    run(0, |st| {
        let name = utf8(name, "the name")?;
        match kind {
            0 => st.store.set_text(q, name, v),
            1 => st.store.set_bytes(q, name, v),
            _ => st.store.set(q, name, Value::Null),
        }
        .map(|()| 1)
    })
}

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_set_num(q: i32, np: *const u8, nl: i64, v: f64) -> i32 {
    let name = unsafe { bytes(np, nl) };
    run(0, |st| st.store.set(q, utf8(name, "the name")?, number(v)?).map(|()| 1))
}

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_set_int(q: i32, np: *const u8, nl: i64, v: i64) -> i32 {
    let name = unsafe { bytes(np, nl) };
    run(0, |st| st.store.set(q, utf8(name, "the name")?, Value::Integer(v)).map(|()| 1))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_run(q: i32) -> i32 {
    run(0, |st| st.store.run(q).map(|()| 1))
}

/// 1 when there is a next row, 0 after the last one and on failure.
#[unsafe(no_mangle)]
pub extern "C" fn qb_db_fetch(q: i32) -> i32 {
    run(0, |st| st.store.fetch(q).map(i32::from))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_rows(q: i32) -> i32 {
    run(0, |st| match i32::try_from(st.store.rows(q)?) {
        Ok(n) => Ok(n),
        Err(_) => bail!("the result has too many rows"),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_cols(q: i32) -> i32 {
    run(0, |st| Ok(st.store.cols(q)? as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_col_name(q: i32, i: i32) -> i64 {
    run(-1, |st| {
        let s = st.store.col_name(q, i)?;
        Ok(st.text_result(s.into_bytes()))
    })
}

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_num(q: i32, np: *const u8, nl: i64) -> f64 {
    let name = unsafe { bytes(np, nl) };
    run(0.0, |st| number_of(st.store.cell(q, utf8(name, "the name")?)?))
}

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_int(q: i32, np: *const u8, nl: i64) -> i64 {
    let name = unsafe { bytes(np, nl) };
    run(0, |st| integer_of(st.store.cell(q, utf8(name, "the name")?)?))
}

/// The text of a column in this row, copied to `dst` when it fits in `cap` bytes; its length,
/// or -1.
///
/// # Safety
/// `np` readable for `nl` bytes, `dst` writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_str(q: i32, np: *const u8, nl: i64, dst: *mut u8, cap: i64) -> i64 {
    let name = unsafe { bytes(np, nl) };
    run(-1, |st| {
        let mut space = Vec::new();
        let text = plain(st.store.cell(q, utf8(name, "the name")?)?, &mut space);
        let length = text.len() as i64;
        if length <= cap {
            copy_out(text, dst, cap);
        }
        Ok(length)
    })
}

/// Many cells at once, see [`Store::block`]; the bytes that were written, or the size that is
/// needed when it is above `cap`, or -1.
///
/// # Safety
/// `dst` writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_block(q: i32, col: i32, done: i64, dst: *mut u8, cap: i64) -> i64 {
    let out = if cap <= 0 || dst.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(dst, cap as usize) } };
    run(-1, |st| match (usize::try_from(col), usize::try_from(done)) {
        (Ok(col), Ok(done)) => Ok(st.store.block(q, col, done, out)? as i64),
        _ => bail!("column {col} is not in the result"),
    })
}

/// 1 when the column has no value in this row, 0 when it has one, -1 on failure.
///
/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_is_null(q: i32, np: *const u8, nl: i64) -> i32 {
    let name = unsafe { bytes(np, nl) };
    run(-1, |st| Ok(i32::from(st.store.cell(q, utf8(name, "the name")?)? == ValueRef::Null)))
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_csv(q: i32) -> i64 {
    run(-1, |st| {
        let s = st.store.csv(q)?;
        Ok(st.text_result(s))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn qb_db_free(q: i32) {
    // the message stays: a query is freed after its Prepare failed, too
    STATE.with(|s| s.borrow_mut().store.free(q));
}
