//! Statements made from names: the program gives a table and its columns, and sets the values
//! by the names of the columns. A name is always quoted, so it is never read as SQL.

use rusqlite::Connection;
use rusqlite::types::Value;

use crate::store::Store;
use crate::{Result, bail};

/// The letters of the shortest word a trigram index finds.
const TRIGRAM: usize = 3;

/// A name as SQL reads it. With backticks a name that is not there is an error; in "double
/// quotes" SQLite would take it as a text.
pub(crate) fn quote(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        bail!("a name is empty");
    }
    if name.contains('\0') {
        bail!("a name has a character with the code 0 in it");
    }
    Ok(format!("`{}`", name.replace('`', "``")))
}

/// A table: its name, and the attached database it is in when it is written `shelf.book`.
pub(crate) struct Table {
    pub schema: Option<String>,
    pub name: String,
}

impl Table {
    pub fn read(conn: &Connection, text: &str) -> Result<Table> {
        let text = text.trim();
        if let Some((schema, name)) = text.split_once('.') {
            let known = "SELECT count(*) FROM pragma_database_list WHERE name = ?1 COLLATE NOCASE";
            if conn.query_row(known, [schema.trim()], |r| r.get::<_, i64>(0))? > 0 {
                return Ok(Table { schema: Some(schema.trim().to_string()), name: name.trim().to_string() });
            }
        }
        Ok(Table { schema: None, name: text.to_string() })
    }

    /// Another thing (an index, a trigger) in the same database, ready for SQL.
    pub fn beside(&self, name: &str) -> Result<String> {
        Ok(match &self.schema {
            Some(s) => format!("{}.{}", quote(s)?, quote(name)?),
            None => quote(name)?,
        })
    }

    pub fn sql(&self) -> Result<String> {
        self.beside(&self.name)
    }

    /// The columns, with the one that is an INTEGER PRIMARY KEY; an error when there is no such table.
    pub fn columns(&self, conn: &Connection) -> Result<(Vec<String>, Option<String>)> {
        // 1 is hidden: the columns SQLite adds to a search table for itself
        let mut st = conn.prepare("SELECT name, upper(type), pk FROM pragma_table_xinfo(?1, ?2) WHERE hidden <> 1")?;
        let all = st.query_map((&self.name, &self.schema), |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
        let all = all.collect::<rusqlite::Result<Vec<_>>>()?;
        if all.is_empty() {
            bail!("no table '{}'", self.name);
        }
        let mut keys = all.iter().filter(|c| c.2 > 0);
        let key = keys.next().filter(|c| c.1 == "INTEGER").map(|c| c.0.clone());
        let key = if keys.next().is_some() { None } else { key };
        Ok((all.into_iter().map(|c| c.0).collect(), key))
    }
}

/// The names of a list `name, price`.
pub(crate) fn names(list: &str, what: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for name in list.split(',').map(str::trim) {
        if name.is_empty() {
            bail!("{what} needs names with a comma between them, not '{list}'");
        }
        if out.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            bail!("the name '{name}' is two times in '{list}'");
        }
        out.push(name.to_string());
    }
    Ok(out)
}

fn quoted(names: &[String]) -> Result<String> {
    Ok(names.iter().map(|n| quote(n)).collect::<Result<Vec<_>>>()?.join(", "))
}

/// `name, price DESC` for ORDER BY and for an index.
pub(crate) fn order(list: &str) -> Result<String> {
    let mut out = Vec::new();
    for part in list.split(',').map(str::trim) {
        let (name, way) = match part.rsplit_once(char::is_whitespace) {
            Some((name, w)) if w.eq_ignore_ascii_case("desc") => (name, " DESC"),
            Some((name, w)) if w.eq_ignore_ascii_case("asc") => (name, ""),
            _ => (part, ""),
        };
        out.push(format!("{}{way}", quote(name)?));
    }
    Ok(out.join(", "))
}

/// `a` IS ? AND `b` IS ?: like =, but an empty value (SetNull) finds the empty ones.
fn same(keys: &[String]) -> Result<String> {
    Ok(keys.iter().map(|k| Ok(format!("{} IS ?", quote(k)?))).collect::<Result<Vec<_>>>()?.join(" AND "))
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(", ")
}

type Made = (String, Vec<(String, Option<Value>)>);

fn unset(names: Vec<String>) -> Vec<(String, Option<Value>)> {
    names.into_iter().map(|n| (n, None)).collect()
}

impl Store {
    /// Makes a statement and keeps it like [`Store::prepare`], for the variable at `owner` that had
    /// the query `old`. `kind` tells what `a` and `b` are.
    pub fn build(&mut self, db: i32, (old, owner): (i32, i64), kind: &str, table: &str, a: &str, b: &str) -> Result<i32> {
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        let (sql, values) = match kind {
            "insert" => insert(&t, a)?,
            "update" => update(&t, a, b)?,
            "upsert" => upsert(&t, a, b)?,
            "delete" => {
                let keys = names(a, "Delete")?;
                (format!("DELETE FROM {} WHERE {}", t.sql()?, same(&keys)?), unset(keys))
            }
            "find" => find(&t, a, b)?,
            "search" => search(conn, &t, a)?,
            "tables" => {
                let kinds = "SELECT name FROM pragma_table_list WHERE schema = ? COLLATE NOCASE AND type IN ('table', 'view', 'virtual')";
                let schema = if table.trim().is_empty() { "main" } else { table.trim() };
                (format!("{kinds} AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name"), vec![known("schema", schema)])
            }
            "columns" => {
                t.columns(conn)?;
                ("SELECT name FROM pragma_table_xinfo(?, ?) WHERE hidden <> 1 ORDER BY cid".to_string(), of_table(&t))
            }
            "indexes" => {
                t.columns(conn)?;
                // the others are SQLite's own, for UNIQUE and PRIMARY KEY
                ("SELECT name FROM pragma_index_list(?, ?) WHERE origin = 'c' ORDER BY name".to_string(), of_table(&t))
            }
            _ => bail!("unknown statement '{kind}'"),
        };
        self.prepare_named(db, old, owner, &sql, Some(values))
    }
}

fn known(name: &str, v: &str) -> (String, Option<Value>) {
    (name.to_string(), Some(Value::Text(v.to_string())))
}

fn of_table(t: &Table) -> Vec<(String, Option<Value>)> {
    vec![known("table", &t.name), ("schema".to_string(), Some(t.schema.clone().map_or(Value::Null, Value::Text)))]
}

fn insert(t: &Table, columns: &str) -> Result<Made> {
    let c = names(columns, "Insert")?;
    Ok((format!("INSERT INTO {} ({}) VALUES ({})", t.sql()?, quoted(&c)?, marks(c.len())), unset(c)))
}

fn update(t: &Table, columns: &str, keys: &str) -> Result<Made> {
    let (mut c, k) = (names(columns, "Update")?, names(keys, "Update")?);
    if let Some(both) = c.iter().find(|c| k.iter().any(|k| k.eq_ignore_ascii_case(c))) {
        bail!("Update cannot find the row by '{both}' and change it too: write that UPDATE with Prepare");
    }
    let sets = c.iter().map(|c| Ok(format!("{} = ?", quote(c)?))).collect::<Result<Vec<_>>>()?.join(", ");
    let sql = format!("UPDATE {} SET {sets} WHERE {}", t.sql()?, same(&k)?);
    c.extend(k);
    Ok((sql, unset(c)))
}

fn upsert(t: &Table, columns: &str, keys: &str) -> Result<Made> {
    let (c, k) = (names(columns, "Upsert")?, names(keys, "Upsert")?);
    let is_key = |c: &String| k.iter().any(|k| k.eq_ignore_ascii_case(c));
    if let Some(missing) = k.iter().find(|k| !c.iter().any(|c| c.eq_ignore_ascii_case(k))) {
        bail!("Upsert finds the row by '{missing}', so its columns must have it: '{columns}'");
    }
    let sets = c.iter().filter(|c| !is_key(c)).map(|c| quote(c).map(|q| format!("{q} = excluded.{q}")));
    let sets = sets.collect::<Result<Vec<_>>>()?.join(", ");
    let then = if sets.is_empty() { "NOTHING".to_string() } else { format!("UPDATE SET {sets}") };
    let sql = format!("INSERT INTO {} ({}) VALUES ({}) ON CONFLICT ({}) DO {then}", t.sql()?, quoted(&c)?, marks(c.len()), quoted(&k)?);
    Ok((sql, unset(c)))
}

fn find(t: &Table, keys: &str, by: &str) -> Result<Made> {
    let k = if keys.trim().is_empty() { Vec::new() } else { names(keys, "Find")? };
    let mut sql = format!("SELECT * FROM {}", t.sql()?);
    if !k.is_empty() {
        sql += &format!(" WHERE {}", same(&k)?);
    }
    if !by.trim().is_empty() {
        sql += &format!(" ORDER BY {}", order(by)?);
    }
    Ok((sql, unset(k)))
}

/// The rows that have every word, the best first. Words the index is too coarse for are looked
/// for in the rows themselves; without a word it is every row.
fn search(conn: &Connection, t: &Table, words: &str) -> Result<Made> {
    let (_, Some(key)) = t.columns(conn)? else { bail!("no search for '{}': use CreateSearch first", t.name) };
    let index = Table { schema: t.schema.clone(), name: search_name(&t.name) };
    let Ok((columns, _)) = index.columns(conn) else { bail!("no search for '{}': use CreateSearch first", t.name) };
    let (key, s) = (quote(&key)?, quote(&index.name)?);
    let words = words.split(|c: char| c.is_whitespace() || c == '\0').filter(|w| !w.is_empty());
    let (long, short): (Vec<&str>, Vec<&str>) = words.partition(|w| w.chars().count() >= TRIGRAM);
    let (mut tests, mut values) = (Vec::new(), Vec::new());
    if !long.is_empty() {
        tests.push(format!("s.{s} MATCH ?"));
        let all: Vec<String> = long.iter().map(|w| format!("\"{}\"", w.replace('"', "\"\""))).collect();
        values.push(known("words", &all.join(" ")));
    }
    for w in short {
        let any = columns.iter().map(|c| Ok(format!("p.{} LIKE ? ESCAPE '\\'", quote(c)?))).collect::<Result<Vec<_>>>()?;
        tests.push(format!("({})", any.join(" OR ")));
        let like = format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        values.extend(columns.iter().map(|_| known("word", &like)));
    }
    let mut sql = format!("SELECT p.* FROM {} p", t.sql()?);
    if !long.is_empty() {
        sql = format!("SELECT p.* FROM {} s JOIN {} p ON p.{key} = s.rowid", index.sql()?, t.sql()?);
    }
    if !tests.is_empty() {
        sql += &format!(" WHERE {}", tests.join(" AND "));
    }
    sql += &format!(" ORDER BY {}p.{key}", if long.is_empty() { "" } else { "s.rank, " });
    Ok((sql, values))
}

/// The name of the search table of a table.
pub(crate) fn search_name(table: &str) -> String {
    format!("{table}_search")
}
