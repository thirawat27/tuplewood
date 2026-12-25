//! What a database is made of: tables, columns, indexes, its version, and the settings and
//! checks of SQLite.

use rusqlite::Connection;

use crate::build::{Table, names, order, quote, search_name};
use crate::store::{Store, on_network, text_of};
use crate::{DbError, Result, bail};

/// Runs `f` so that all of its changes are saved, or none: in a transaction of its own, or as a
/// part of the one that is open.
pub(crate) fn together<T>(conn: &Connection, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let own = conn.is_autocommit();
    conn.execute_batch(if own { "BEGIN IMMEDIATE" } else { "SAVEPOINT qb_tuplewood" })?;
    let done = f(conn).and_then(|v| {
        conn.execute_batch(if own { "COMMIT" } else { "RELEASE qb_tuplewood" })?;
        Ok(v)
    });
    // after some errors, such as a full disk, SQLite has dropped the transaction already
    if done.is_err() && !conn.is_autocommit() {
        let _ = conn.execute_batch(if own { "ROLLBACK" } else { "ROLLBACK TO qb_tuplewood; RELEASE qb_tuplewood" });
    }
    done
}

fn number(conn: &Connection, sql: &str) -> Result<i64> {
    Ok(conn.query_row(sql, [], |r| r.get(0))?)
}

impl Store {
    /// The statement stands between the brackets of CREATE TABLE.
    pub fn create_table(&self, db: i32, table: &str, columns: &str) -> Result<()> {
        let conn = &self.db(db)?.conn;
        conn.execute(&format!("CREATE TABLE IF NOT EXISTS {} (\n{columns}\n)", Table::read(conn, table)?.sql()?), [])?;
        Ok(())
    }

    /// Adds a column, `note TEXT`, when the table has none with this name.
    pub fn add_column(&self, db: i32, table: &str, column: &str) -> Result<()> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        let column = column.trim();
        let end = match column.chars().next() {
            None => bail!("AddColumn needs a name and a type, such as note TEXT"),
            Some(q @ ('"' | '`' | '[')) => column[1..].find(if q == '[' { ']' } else { q }).map(|i| (1, i + 1)),
            Some(_) => Some((0, column.find(char::is_whitespace).unwrap_or(column.len()))),
        };
        let Some((from, to)) = end else { bail!("the name in '{column}' has no end") };
        if !t.columns(conn)?.0.iter().any(|c| c.eq_ignore_ascii_case(&column[from..to])) {
            conn.execute(&format!("ALTER TABLE {} ADD COLUMN {column}", t.sql()?), [])?;
        }
        Ok(())
    }

    pub fn create_index(&self, db: i32, table: &str, columns: &str, unique: bool) -> Result<()> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        let words: Vec<String> = names(columns, "CreateIndex")?.iter().map(|n| n.split_whitespace().collect::<Vec<_>>().join("_")).collect();
        let (kind, end) = if unique { ("UNIQUE INDEX", "unique") } else { ("INDEX", "index") };
        let index = t.beside(&format!("{}_{}_{end}", t.name, words.join("_")))?;
        conn.execute(&format!("CREATE {kind} IF NOT EXISTS {index} ON {} ({})", quote(&t.name)?, order(columns)?), [])?;
        Ok(())
    }

    /// The type a column was made with; nothing when the table has no such column.
    pub fn column_type(&self, db: i32, table: &str, column: &str) -> Result<Option<String>> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        t.columns(conn)?;
        let sql = "SELECT type FROM pragma_table_xinfo(?1, ?2) WHERE hidden <> 1 AND name = ?3 COLLATE NOCASE";
        let mut st = conn.prepare_cached(sql)?;
        let mut rows = st.query((&t.name, &t.schema, column.trim()))?;
        Ok(match rows.next()? {
            Some(r) => Some(r.get(0)?),
            None => None,
        })
    }

    /// Keeps a search table next to the table. It has a copy of the text: one that only points
    /// at the table would be damaged by INSERT OR REPLACE, which tells no trigger what it deletes.
    pub fn create_search(&self, db: i32, table: &str, columns: &str) -> Result<()> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        let columns = names(columns, "CreateSearch")?;
        let (all, key) = t.columns(conn)?;
        if let Some(c) = columns.iter().find(|c| !all.iter().any(|a| a.eq_ignore_ascii_case(c))) {
            bail!("no column '{c}' in '{}'; it has {}", t.name, all.join(", "));
        }
        let Some(key) = key else { bail!("CreateSearch needs a table with an INTEGER PRIMARY KEY; '{}' has none", t.name) };
        let index = Table { schema: t.schema.clone(), name: search_name(&t.name) };
        // the columns may be others now, so an old search table goes; one of the program's own stays
        let other = "SELECT count(*) FROM pragma_table_list WHERE schema = coalesce(?1, 'main') COLLATE NOCASE AND name = ?2 COLLATE NOCASE AND type <> 'virtual'";
        if conn.query_row(other, (&index.schema, &index.name), |r| r.get::<_, i64>(0))? > 0 {
            bail!("CreateSearch keeps its texts in '{}', and there is another table with that name", index.name);
        }
        if let Ok((now, _)) = index.columns(conn)
            && now.len() == columns.len()
            && now.iter().zip(&columns).all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return Ok(());
        }
        let (key, s, own) = (quote(&key)?, quote(&index.name)?, quote(&t.name)?);
        let cols: Vec<String> = columns.iter().map(|c| quote(c)).collect::<Result<_>>()?;
        let list = cols.join(", ");
        let new = cols.iter().map(|c| format!("new.{c}")).collect::<Vec<_>>().join(", ");
        let mut sql = format!("DROP TABLE IF EXISTS {0};\nCREATE VIRTUAL TABLE {0} USING fts5({list}, tokenize = 'trigram');\n", index.sql()?);
        for (when, what) in [("insert", "INSERT"), ("update", "UPDATE"), ("delete", "DELETE")] {
            let trigger = t.beside(&format!("{}_{when}", index.name))?;
            let old = if what == "INSERT" { "new" } else { "old" };
            sql += &format!("DROP TRIGGER IF EXISTS {trigger};\nCREATE TRIGGER {trigger} AFTER {what} ON {own} BEGIN\n");
            sql += &format!("  DELETE FROM {s} WHERE rowid = {old}.{key};\n");
            if what != "DELETE" {
                sql += &format!("  INSERT INTO {s} (rowid, {list}) VALUES (new.{key}, {new});\n");
            }
            sql += "END;\n";
        }
        sql += &format!("INSERT INTO {} (rowid, {list}) SELECT {key}, {list} FROM {};", index.sql()?, t.sql()?);
        together(conn, |c| Ok(c.execute_batch(&sql)?))
    }

    // -------------------------------------------------------- one value

    pub fn count(&self, db: i32, table: &str, column: &str, value: &str) -> Result<i64> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?.sql()?;
        if column.trim().is_empty() {
            return number(conn, &format!("SELECT count(*) FROM {t}"));
        }
        Ok(conn.prepare_cached(&format!("SELECT count(*) FROM {t} WHERE {} = ?1", quote(column)?))?.query_row([value], |r| r.get(0))?)
    }

    pub fn exists(&self, db: i32, table: &str, column: &str, value: &str) -> Result<bool> {
        let conn = &self.db(db)?.conn;
        let sql = format!("SELECT 1 FROM {} WHERE {} = ?1", Table::read(conn, table)?.sql()?, quote(column)?);
        Ok(conn.prepare_cached(&sql)?.exists([value])?)
    }

    /// The value of the column `want` in the first row where `column` is `value`.
    pub fn lookup(&self, db: i32, table: &str, want: &str, column: &str, value: &str) -> Result<Vec<u8>> {
        let conn = &self.db(db)?.conn;
        let sql = format!("SELECT {} FROM {} WHERE {} = ?1 LIMIT 1", quote(want)?, Table::read(conn, table)?.sql()?, quote(column)?);
        let mut st = conn.prepare_cached(&sql)?;
        let mut rows = st.query([value])?;
        Ok(match rows.next()? {
            Some(r) => text_of(r.get_ref(0)?),
            None => Vec::new(),
        })
    }

    // -------------------------------------------------------- versions and savepoints

    pub fn version(&self, db: i32) -> Result<i64> {
        number(&self.db(db)?.conn, "PRAGMA user_version")
    }

    /// Runs the statements and gives the file the version, unless it has it already.
    pub fn migrate(&self, db: i32, version: &str, sql: &str) -> Result<bool> {
        let Some(version) = version.parse::<i32>().ok().filter(|&v| v > 0) else { bail!("Migrate needs a version from 1") };
        if self.version(db)? >= version.into() {
            return Ok(false);
        }
        together(&self.db(db)?.conn, |conn| {
            // another program may have done it while this one waited
            if number(conn, "PRAGMA user_version")? >= version.into() {
                return Ok(false);
            }
            conn.execute_batch(sql).map_err(|e| {
                let e = DbError::from(e);
                DbError(format!("version {version}: {}", e.0), e.1)
            })?;
            if conn.is_autocommit() {
                bail!("version {version}: the SQL ended the transaction it runs in: leave out BEGIN, COMMIT and ROLLBACK");
            }
            conn.pragma_update(None, "user_version", version)?;
            Ok(true)
        })
    }

    pub fn savepoint(&self, db: i32, name: &str) -> Result<()> {
        Ok(self.db(db)?.conn.execute_batch(&format!("SAVEPOINT {}", quote(name)?))?)
    }

    pub fn release(&self, db: i32, name: &str) -> Result<()> {
        Ok(self.db(db)?.conn.execute_batch(&format!("RELEASE {}", quote(name)?))?)
    }

    /// Drops the changes since the savepoint, and the savepoint with them.
    pub fn rollback_to(&self, db: i32, name: &str) -> Result<()> {
        let name = quote(name)?;
        Ok(self.db(db)?.conn.execute_batch(&format!("ROLLBACK TO {name}; RELEASE {name}"))?)
    }

    // -------------------------------------------------------- settings and checks

    fn pragma_name(&self, db: i32, name: &str) -> Result<()> {
        let known = "SELECT count(*) FROM pragma_pragma_list WHERE name = ?1 COLLATE NOCASE";
        if self.db(db)?.conn.query_row(known, [name], |r| r.get::<_, i64>(0))? == 0 {
            bail!("SQLite has no pragma '{name}'");
        }
        Ok(())
    }

    pub fn pragma(&self, db: i32, name: &str) -> Result<Vec<u8>> {
        let name = name.trim();
        self.pragma_name(db, name)?;
        let mut st = self.db(db)?.conn.prepare(&format!("PRAGMA {name}"))?;
        let mut rows = st.query([])?;
        Ok(match rows.next()? {
            Some(r) => text_of(r.get_ref(0)?),
            None => Vec::new(),
        })
    }

    pub fn set_pragma(&self, db: i32, name: &str, value: &str) -> Result<()> {
        let (name, value) = (name.trim(), value.trim());
        self.pragma_name(db, name)?;
        if value.is_empty() || !value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
            bail!("the value of a pragma is a word or a number, not '{value}'");
        }
        let d = self.db(db)?;
        if name.eq_ignore_ascii_case("journal_mode") && value.eq_ignore_ascii_case("wal") && on_network(&d.path) {
            bail!("the fast mode does not work on a network drive: {}", d.path.display());
        }
        let mut st = d.conn.prepare(&format!("PRAGMA {name} = {value}"))?;
        let mut rows = st.query([])?;
        while rows.next()?.is_some() {}
        Ok(())
    }

    pub fn foreign_keys(&self, db: i32, on: bool) -> Result<()> {
        let conn = &self.db(db)?.conn;
        if !conn.is_autocommit() {
            bail!("ForeignKeys cannot change inside a transaction: use it before Begin or after Commit");
        }
        Ok(conn.pragma_update(None, "foreign_keys", on)?)
    }

    /// What is wrong with the file, one thing to a line; nothing when all is well.
    pub fn check(&self, db: i32) -> Result<String> {
        match problems(&self.db(db)?.conn) {
            // so damaged that SQLite cannot go through it
            Err(e) if matches!(e.1 & 0xff, 11 | 26) => Ok(e.0),
            other => Ok(other?.join("\n")),
        }
    }

    /// Gives the space of deleted rows back to the disk.
    pub fn vacuum(&self, db: i32) -> Result<()> {
        let conn = &self.db(db)?.conn;
        if !conn.is_autocommit() {
            bail!("Vacuum cannot run inside a transaction: use it after Commit");
        }
        Ok(conn.execute_batch("VACUUM")?)
    }

    pub fn attach(&self, db: i32, file: &std::path::Path, name: &str) -> Result<()> {
        quote(name)?;
        let Some(text) = file.to_str().filter(|f| !f.is_empty()) else { bail!("Attach needs a file name") };
        let d = self.db(db)?;
        let named = |e: rusqlite::Error| {
            let e = DbError::from(e);
            DbError(format!("{}: {}", file.display(), e.0), e.1)
        };
        d.conn.execute("ATTACH ?1 AS ?2", [text, name.trim()]).map_err(named)?;
        // SQLite looks at some files only when they are used: say now that it is not a database
        let looked = d.conn.query_row(&format!("SELECT count(*) FROM {}.sqlite_schema", quote(name)?), [], |_| Ok(()));
        if let Err(e) = looked {
            let _ = d.conn.execute("DETACH ?1", [name.trim()]);
            return Err(named(e));
        }
        Ok(())
    }

    pub fn detach(&self, db: i32, name: &str) -> Result<()> {
        let conn = &self.db(db)?.conn;
        conn.flush_prepared_statement_cache();
        conn.execute("DETACH ?1", [name.trim()])?;
        Ok(())
    }
}

fn problems(conn: &Connection) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut st = conn.prepare("PRAGMA integrity_check")?;
    for line in st.query_map([], |r| r.get::<_, String>(0))? {
        let line = line?;
        if line != "ok" {
            out.push(line);
        }
    }
    let mut st = conn.prepare("PRAGMA foreign_key_check")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()?
        && out.len() < 200
    {
        let (table, row, parent): (String, Option<i64>, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let row = row.map_or_else(String::new, |r| format!(" {r}"));
        out.push(format!("row{row} of {table} points at a row of {parent} that is not there"));
    }
    Ok(out)
}
