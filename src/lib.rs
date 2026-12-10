//! The native library of the `tuplewood` package (`qb_tuplewood.dll`, `libqb_tuplewood.so`,
//! `libqb_tuplewood.dylib`).
//!
//! - [`store`]: open databases and their queries, on SQLite.
//! - [`ffi`]: the `qb_db_*` functions the BASIC module `bas/db.bas` reaches with
//!   `DECLARE DYNAMIC LIBRARY "qb_tuplewood"`.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod ffi;
pub mod store;

/// An error with a message for the BASIC program (it becomes `LastError`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DbError(pub String);

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError(match e {
            // the statement is what the programmer wrote: show the part SQLite stopped at
            rusqlite::Error::SqlInputError { msg, sql, offset, .. } => {
                let near: String = usize::try_from(offset).ok().and_then(|o| sql.get(o..)).unwrap_or(&sql).chars().take(60).collect();
                format!("{msg}, at: {near}")
            }
            rusqlite::Error::MultipleStatement => "Prepare takes one SQL statement; run several with Exec of the database".to_string(),
            rusqlite::Error::SqliteFailure(e, _) if e.code == rusqlite::ErrorCode::DatabaseBusy => {
                "the database is in use: another program (or another Db of this one) did not finish its changes in time".to_string()
            }
            other => other.to_string(),
        })
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

/// `Err(DbError(format!(...)))`.
#[macro_export]
macro_rules! bail {
    ($($t:tt)*) => {
        return Err($crate::DbError(format!($($t)*)))
    };
}

/// The version of the package interface this library keeps (package.toml `abi`).
#[unsafe(no_mangle)]
pub extern "C" fn qb_tuplewood_abi() -> i32 {
    1
}
