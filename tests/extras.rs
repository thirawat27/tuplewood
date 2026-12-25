//! The parts that work with names, files and copies, where the programs in tests/cases do not
//! reach: two connections, damaged files, and texts made to go wrong.

use std::path::{Path, PathBuf};

use qb_tuplewood::ffi::qb_db_error_copy;
use qb_tuplewood::store::{Store, integer_of, text_of};
use rusqlite::types::Value;

fn file(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tuplewood-extras-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn part(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn memory() -> (Store, i32) {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    (s, d)
}

fn one(s: &Store, db: i32, sql: &str) -> i64 {
    integer_of((&s.one(db, sql).unwrap().unwrap()).into()).unwrap()
}

#[test]
fn the_module_can_ask_how_new_the_library_is() {
    // SAFETY: nothing is copied for -1 and 0.
    unsafe {
        assert!(qb_db_error_copy(std::ptr::null_mut(), -1) >= 3);
        assert_eq!(qb_db_error_copy(std::ptr::null_mut(), 0), 0);
    }
}

#[test]
fn csv_written_is_the_same_when_it_is_read() {
    let (mut s, d) = memory();
    let texts = ["a", "a,b", "\"", "\"\"", "x\"y", "two\nlines", "two\r\nlines", " space ", "ก,ข", "0", "-0", "007", "1e5", "\t"];
    s.exec(d, "CREATE TABLE a (n INTEGER, v TEXT)").unwrap();
    let q = s.prepare(d, 0, 0, "INSERT INTO a VALUES (:n, :v)").unwrap();
    for (i, t) in texts.iter().enumerate() {
        s.set(q, "n", Value::Integer(i as i64)).unwrap();
        s.set(q, "v", Value::Text(t.to_string())).unwrap();
        s.run(q).unwrap();
    }
    let q = s.prepare(d, 0, 0, "SELECT n, v FROM a ORDER BY n").unwrap();
    let csv = s.csv(q).unwrap();
    assert_eq!(s.import_csv(d, "b", &csv, ",", None).unwrap(), texts.len() as i64);
    assert_eq!(one(&s, d, "SELECT count(*) FROM a JOIN b USING (n) WHERE a.v IS b.v AND typeof(b.v) = 'text'"), texts.len() as i64);
    // broken in every place: an answer or an error, and never a part of the lines
    for end in 0..csv.len() {
        let before = one(&s, d, "SELECT count(*) FROM b");
        let done = s.import_csv(d, "b", &csv[..end], ",", None);
        assert_eq!(one(&s, d, "SELECT count(*) FROM b") - before, done.unwrap_or(0));
    }
}

#[test]
fn the_types_of_a_new_table_fit_the_values() {
    let (s, d) = memory();
    let csv = "int,real,mixed,code,big,none,version\n1,1.5,1,01,9223372036854775808,,1.2.3\n-2,2,0.25,2,1,,1\n";
    s.import_csv(d, "t", csv.as_bytes(), ",", None).unwrap();
    let want = [("int", "INTEGER"), ("real", "REAL"), ("mixed", "REAL"), ("code", "TEXT"), ("big", "TEXT"), ("none", "TEXT"), ("version", "TEXT")];
    for (c, kind) in want {
        assert_eq!(s.column_type(d, "t", c).unwrap().as_deref(), Some(kind), "{c}");
    }
    assert_eq!(s.lookup(d, "t", "code", "int", "1").unwrap(), b"01");
}

#[test]
fn a_backup_in_steps_sees_the_changes_made_meanwhile() {
    let (p, to) = (file("steps.db"), file("steps-copy.db"));
    let mut s = Store::default();
    let (a, b) = (s.open(&p, false).unwrap(), s.open(&p, false).unwrap());
    s.exec(a, "CREATE TABLE t (v); INSERT INTO t WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300) SELECT zeroblob(3000) FROM n")
        .unwrap();
    std::fs::write(&to, "an older copy").unwrap();
    s.backup_start(a, &to).unwrap();
    assert!(s.backup_step(a, 20).unwrap());
    s.exec(a, "INSERT INTO t VALUES (1)").unwrap();
    assert!(s.backup_step(a, 20).unwrap());
    s.exec(b, "INSERT INTO t VALUES (2)").unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"an older copy");
    while s.backup_step(a, 50).unwrap() {}
    let c = s.open(&to, true).unwrap();
    assert_eq!(one(&s, c, "SELECT count(*) FROM t"), 302);
    s.close(c).unwrap();
    // closing drops a copy that is not finished, and keeps the older one
    s.backup_start(a, &to).unwrap();
    assert!(s.backup_step(a, 1).unwrap() && part(&to).exists());
    s.close(a).unwrap();
    assert!(!part(&to).exists() && to.exists());
    s.close(b).unwrap();
    std::fs::remove_file(p).unwrap();
    std::fs::remove_file(to).unwrap();
}

#[test]
fn a_damaged_file_is_found_and_not_restored() {
    let (p, good) = (file("damaged.db"), file("good.db"));
    let mut s = Store::default();
    let fill = "CREATE TABLE t (v TEXT); CREATE INDEX i ON t (v); INSERT INTO t WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) SELECT 'row ' || i FROM n";
    for f in [&p, &good] {
        let d = s.open(f, false).unwrap();
        s.exec(d, fill).unwrap();
        assert_eq!(s.check(d).unwrap(), "");
        s.close(d).unwrap();
    }
    let mut bytes = std::fs::read(&p).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle..middle + 4096].fill(0x55);
    std::fs::write(&p, bytes).unwrap();
    let d = s.open(&p, false).unwrap();
    assert_ne!(s.check(d).unwrap(), "");
    s.close(d).unwrap();
    let d = s.open(&good, false).unwrap();
    assert!(s.restore(d, &p).is_err());
    assert_eq!(one(&s, d, "SELECT count(*) FROM t"), 2000);
    // a transaction of somebody else: nothing changes, and the message says why
    let other = s.open(&good, false).unwrap();
    let copy = file("good-copy.db");
    s.backup(d, &copy).unwrap();
    s.busy_wait(d, 0.05).unwrap();
    s.begin(other).unwrap();
    assert_eq!(s.restore(d, &copy).unwrap_err().1 & 0xff, 5);
    s.exec(other, "ROLLBACK").unwrap();
    s.restore(d, &copy).unwrap();
    s.close(d).unwrap();
    s.close(other).unwrap();
    for f in [p, good, copy] {
        std::fs::remove_file(f).unwrap();
    }
}

#[test]
fn a_backup_with_other_pages_is_refused_where_sqlite_cannot_take_it() {
    let p = file("pages.db");
    let mut s = Store::default();
    let d = s.open(&p, false).unwrap();
    s.exec(d, "PRAGMA page_size = 8192; CREATE TABLE t (v)").unwrap();
    s.close(d).unwrap();
    let m = s.open(Path::new(":memory:"), false).unwrap();
    s.exec(m, "CREATE TABLE mine (v)").unwrap();
    assert!(s.restore(m, &p).unwrap_err().0.contains("page size"));
    assert!(s.has_table(m, "mine").unwrap());
    std::fs::remove_file(p).unwrap();
}

#[test]
fn a_stopped_change_leaves_nothing_behind() {
    let (mut s, d) = memory();
    s.exec(d, "CREATE TABLE t (v)").unwrap();
    s.time_limit(d, 0.05).unwrap();
    let endless = "INSERT INTO t WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n";
    let e = s.exec(d, endless).unwrap_err();
    assert_eq!((e.1, qb_tuplewood::DbError::kind(e.1)), (9, "timeout"));
    assert!(s.migrate(d, "1", endless).is_err());
    assert!(!s.in_transaction(d).unwrap());
    // SQLite drops the whole transaction when it stops a change in it
    s.exec(d, "BEGIN; INSERT INTO t VALUES (1)").unwrap();
    assert!(s.exec(d, endless).is_err());
    assert!(!s.in_transaction(d).unwrap());
    s.time_limit(d, 0.0).unwrap();
    assert_eq!((one(&s, d, "SELECT count(*) FROM t"), s.version(d).unwrap()), (0, 0));
}

#[test]
fn strange_names_are_names_and_not_sql() {
    let (mut s, d) = memory();
    for name in ["a`b", "a\"b", "a'b", "a]b", "select", "ตาราง สินค้า", "x; DROP TABLE y", "a.b", "--"] {
        let column = format!("{name} c");
        let quoted = format!("`{}`", column.replace('`', "``"));
        s.create_table(d, name, &format!("id INTEGER PRIMARY KEY, {quoted} TEXT")).unwrap();
        s.create_index(d, name, &column, false).unwrap();
        s.create_search(d, name, &column).unwrap();
        let q = s.build(d, (0, 0), "insert", name, &column, "").unwrap();
        s.set(q, &column, Value::Text("some words".into())).unwrap();
        s.run(q).unwrap();
        assert_eq!(s.lookup(d, name, "id", &column, "some words").unwrap(), b"1", "{name}");
        let q = s.build(d, (0, 0), "search", name, "words so", "").unwrap();
        assert_eq!(s.rows(q).unwrap(), 1, "{name}");
        let q = s.build(d, (0, 0), "update", name, &column, "id").unwrap();
        s.set(q, "id", Value::Integer(1)).unwrap();
        s.set(q, &column, Value::Null).unwrap();
        s.run(q).unwrap();
        assert_eq!(s.changes(d).unwrap(), 1);
    }
    assert_eq!(s.check(d).unwrap(), "");
}

#[test]
fn a_page_keeps_the_order_and_the_names() {
    let (mut s, d) = memory();
    s.exec(d, "CREATE TABLE a (id INTEGER PRIMARY KEY, v); CREATE TABLE b (id INTEGER PRIMARY KEY, w)").unwrap();
    for i in 1..=100 {
        s.exec(d, &format!("INSERT INTO a VALUES ({i}, {}); INSERT INTO b VALUES ({i}, {i})", (i * 37) % 101)).unwrap();
    }
    for sql in [
        "SELECT a.id, b.id, v FROM a JOIN b USING (id) ORDER BY v DESC",
        "SELECT a.id, b.id, v FROM a JOIN b USING (id) WHERE w > 0 GROUP BY v ORDER BY v DESC -- a comment",
        "WITH x AS (SELECT * FROM a) SELECT x.id, b.id, v FROM x, b WHERE b.id = x.id ORDER BY v DESC;",
        "SELECT id, id, v FROM a WHERE v > 50 UNION ALL SELECT id, id, v FROM a WHERE v <= 50 ORDER BY v DESC LIMIT 95",
    ] {
        let q = s.prepare(d, 0, 0, sql).unwrap();
        let all: Vec<Vec<u8>> = (1..=95).map(|r| s.rows(q).and_then(|_| s.cell_at(q, r, 3)).map(text_of).unwrap()).collect();
        let names: Vec<String> = (1..=3).map(|i| s.col_name(q, i).unwrap()).collect();
        let mut paged = Vec::new();
        for n in 1..=5 {
            s.page(q, n, 19).unwrap();
            for r in 1..=s.rows(q).unwrap().min(19) {
                paged.push(text_of(s.cell_at(q, r as i32, 3).unwrap()));
            }
            assert_eq!((1..=3).map(|i| s.col_name(q, i).unwrap()).collect::<Vec<_>>(), names);
        }
        assert_eq!(paged, all, "{sql}");
    }
}

#[test]
fn create_search_keeps_a_table_of_the_program() {
    let (s, db) = memory();
    s.exec(db, "CREATE TABLE book (id INTEGER PRIMARY KEY, title TEXT); CREATE TABLE book_search (id INTEGER, asked TEXT); INSERT INTO book_search VALUES (1, 'mine')")
        .unwrap();
    let e = s.create_search(db, "book", "title").unwrap_err();
    assert!(e.0.contains("book_search"), "{}", e.0);
    assert_eq!(s.count(db, "book_search", "", "").unwrap(), 1);
    // the search table of an earlier CreateSearch is changed as before
    s.exec(db, "CREATE TABLE film (id INTEGER PRIMARY KEY, title TEXT, note TEXT)").unwrap();
    s.create_search(db, "film", "title").unwrap();
    s.create_search(db, "film", "title, note").unwrap();
}

#[test]
fn a_value_that_sqlite_cannot_store_is_refused() {
    let (mut s, d) = memory();
    let q = s.prepare(d, 0, 0, "SELECT length(:v) AS n").unwrap();
    let large = vec![0u8; 1_000_000_001];
    assert!(s.set_bytes(q, "v", &large).unwrap_err().0.contains("too large"));
    s.set_bytes(q, "v", &large[..10]).unwrap();
    assert!(s.fetch(q).unwrap());
    assert_eq!(integer_of(s.cell(q, "n").unwrap()).unwrap(), 10);
}

#[test]
fn a_full_disk_keeps_what_was_saved() {
    let p = file("full.db");
    let mut s = Store::default();
    let d = s.open(&p, false).unwrap();
    s.exec(d, "CREATE TABLE t (v); INSERT INTO t VALUES (1)").unwrap();
    // SQLite gives the same error when the file may not grow as when the disk is full
    s.set_pragma(d, "max_page_count", "20").unwrap();
    let kind = |e: qb_tuplewood::DbError| qb_tuplewood::DbError::kind(e.1);
    assert_eq!(kind(s.exec(d, "INSERT INTO t VALUES (zeroblob(1000000))").unwrap_err()), "full");
    let lines = format!("v\n{}", "a line of some length\n".repeat(10_000));
    assert_eq!(kind(s.import_csv(d, "t", lines.as_bytes(), ",", None).unwrap_err()), "full");
    assert_eq!(kind(s.import_csv(d, "other", lines.as_bytes(), ",", None).unwrap_err()), "full");
    assert!(!s.in_transaction(d).unwrap() && !s.has_table(d, "other").unwrap());
    s.begin(d).unwrap();
    s.exec(d, "INSERT INTO t VALUES (2)").unwrap();
    s.exec(d, "INSERT INTO t VALUES (zeroblob(1000000))").unwrap_err();
    // SQLite may have dropped the transaction: what is asked is what is true
    let open = s.in_transaction(d).unwrap();
    if open {
        s.exec(d, "COMMIT").unwrap();
    }
    assert_eq!(one(&s, d, "SELECT count(*) FROM t"), if open { 2 } else { 1 });
    assert_eq!(s.check(d).unwrap(), "");
    s.close(d).unwrap();
    std::fs::remove_file(p).unwrap();
}
