//! The native library of the `tuplewood` package (`qb_tuplewood.dll`, `libqb_tuplewood.so`,
//! `libqb_tuplewood.dylib`).
//!
//! - [`store`]: open databases and their queries, on SQLite.
//! - [`build`]: statements made from names and values (Find, Insert, Update, Upsert, Delete, Search).
//! - [`schema`]: tables, columns and indexes, versions, savepoints, settings and checks.
//! - [`exchange`]: CSV in and out, JSON out, bytes from and to files.
//! - [`copy`]: a backup in steps, and a backup put back.
//! - [`ffi`]: the `qb_db_*` functions the BASIC module `bas/db.bas` reaches with
//!   `DECLARE DYNAMIC LIBRARY "qb_tuplewood"`.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod build;
pub mod copy;
pub mod exchange;
pub mod ffi;
pub mod schema;
pub mod store;

/// An error with a message for the BASIC program (it becomes `LastError`), and the code SQLite
/// gave it (its extended one); 0 when it is not an error of SQLite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DbError(pub String, pub i32);

impl DbError {
    pub fn new(message: impl Into<String>) -> Self {
        DbError(message.into(), 0)
    }

    /// A code as a word that a program can compare.
    pub fn kind(code: i32) -> &'static str {
        match code {
            1555 | 2067 | 2579 => "unique",
            1299 => "notnull",
            787 => "foreignkey",
            275 => "check",
            _ => match code & 0xff {
                0 => "usage",
                1 => "sql",
                5 | 6 => "busy",
                8 => "readonly",
                9 => "timeout",
                11 => "damaged",
                13 => "full",
                10 | 14 => "file",
                19 => "constraint",
                26 => "notadatabase",
                _ => "other",
            },
        }
    }
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        let code = match &e {
            rusqlite::Error::SqliteFailure(e, _) | rusqlite::Error::SqlInputError { error: e, .. } => e.extended_code.get(),
            _ => 0,
        };
        let message = match e {
            // the statement is what the programmer wrote: show the part SQLite stopped at
            rusqlite::Error::SqlInputError { msg, sql, offset, .. } => {
                let near: String = usize::try_from(offset).ok().and_then(|o| sql.get(o..)).unwrap_or(&sql).chars().take(60).collect();
                format!("{msg}, at: {near}")
            }
            rusqlite::Error::MultipleStatement => "Prepare takes one SQL statement; run several with Exec of the database".to_string(),
            rusqlite::Error::SqliteFailure(e, _) if e.code == rusqlite::ErrorCode::DatabaseBusy => {
                "the database is in use: another program (or another Db of this one) did not finish its changes in time".to_string()
            }
            rusqlite::Error::SqliteFailure(e, _) if e.code == rusqlite::ErrorCode::OperationInterrupted => {
                "the statement took longer than TimeLimit allows and was stopped".to_string()
            }
            other => other.to_string(),
        };
        DbError(message, code)
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

/// `Err(DbError::new(format!(...)))`.
#[macro_export]
macro_rules! bail {
    ($($t:tt)*) => {
        return Err($crate::DbError::new(format!($($t)*)))
    };
}

/// The version of the package interface this library keeps (package.toml `abi`).
#[unsafe(no_mangle)]
pub extern "C" fn qb_tuplewood_abi() -> i32 {
    1
}
