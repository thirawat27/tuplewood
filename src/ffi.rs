//! `qb_db_*` exports for `bas/db.bas` (`DECLARE DYNAMIC LIBRARY "qb_tuplewood"`).
//!
//! Conventions (the same as the dataframe package's):
//! - Text comes in as (pointer, length): BASIC passes `_OFFSET(s$)`, `LEN(s$)`.
//! - Databases and queries are handles (LONGs from 1) into a store of this thread.
//! - A call that fails returns its failure value and leaves a message read with
//!   [`qb_db_error_len`] / [`qb_db_error_copy`]; a call that works clears it.
//! - Text results go to a result buffer: the call returns the length, and
//!   [`qb_db_result_copy`] reads it, once.

use std::cell::RefCell;
use std::path::PathBuf;

use rusqlite::types::Value;

use crate::store::{Store, integer_of, number, number_of, string, text_of};
use crate::{Result, bail};

#[derive(Default)]
struct State {
    store: Store,
    result: Vec<u8>,
    error: Vec<u8>,
}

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
                v
            }
            Err(e) => {
                s.error = e.0.into_bytes();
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

/// # Safety
/// `dst` writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_error_copy(dst: *mut u8, cap: i64) -> i64 {
    STATE.with(|s| copy_out(&s.borrow().error, dst, cap))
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
    run(0.0, |st| st.store.one(db, utf8(sql, "the SQL")?)?.map_or(Ok(0.0), |v| number_of(&v)))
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
        Ok(st.text_result(v.as_ref().map(text_of).unwrap_or_default()))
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

/// Sets a value to text (`kind` 0), bytes (1) or NULL (2).
///
/// # Safety
/// `np` readable for `nl` bytes, `p` for `l` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_set_text(q: i32, np: *const u8, nl: i64, p: *const u8, l: i64, kind: i32) -> i32 {
    let (name, v) = unsafe { (bytes(np, nl), bytes(p, l)) };
    run(0, |st| {
        let v = match kind {
            0 => string(v)?,
            1 => Value::Blob(v.to_vec()),
            _ => Value::Null,
        };
        st.store.set(q, utf8(name, "the name")?, v).map(|()| 1)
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

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_text(q: i32, np: *const u8, nl: i64) -> i64 {
    let name = unsafe { bytes(np, nl) };
    run(-1, |st| {
        let s = text_of(st.store.cell(q, utf8(name, "the name")?)?);
        Ok(st.text_result(s))
    })
}

/// # Safety
/// `np` readable for `nl` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qb_db_is_null(q: i32, np: *const u8, nl: i64) -> i32 {
    let name = unsafe { bytes(np, nl) };
    run(0, |st| Ok(i32::from(*st.store.cell(q, utf8(name, "the name")?)? == Value::Null)))
}

/// The cell at a row and column, both from 1, as text (result buffer).
#[unsafe(no_mangle)]
pub extern "C" fn qb_db_cell(q: i32, row: i32, col: i32) -> i64 {
    run(-1, |st| {
        let s = text_of(st.store.cell_at(q, row, col)?);
        Ok(st.text_result(s))
    })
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
    run((), |st| {
        st.store.free(q);
        Ok(())
    });
}
