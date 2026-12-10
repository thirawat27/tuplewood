//! The store without BASIC: what the programs in tests/cases cannot reach, two connections and
//! files that are not what they should be.

use std::path::{Path, PathBuf};

use qb_tuplewood::store::{Store, integer_of, is_network_mount, number, string, text_of};
use rusqlite::types::Value;

fn file(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tuplewood-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn one(s: &Store, db: i32, sql: &str) -> i64 {
    integer_of(&s.one(db, sql).unwrap().unwrap()).unwrap()
}

#[test]
fn a_loop_over_rows_does_not_lock_the_file() {
    let p = file("two.db");
    let mut s = Store::default();
    let (a, b) = (s.open(&p, false).unwrap(), s.open(&p, false).unwrap());
    s.exec(a, "CREATE TABLE t (v); INSERT INTO t VALUES (1), (2), (3)").unwrap();
    let q = s.prepare(a, 0, 0, "SELECT v FROM t").unwrap();
    assert!(s.fetch(q).unwrap());
    s.exec(b, "DELETE FROM t").unwrap();
    assert!(s.fetch(q).unwrap() && s.fetch(q).unwrap() && !s.fetch(q).unwrap());
    assert_eq!(one(&s, a, "SELECT count(*) FROM t"), 0);
    s.close(a).unwrap();
    s.close(b).unwrap();
    std::fs::remove_file(p).unwrap();
}

#[test]
fn an_unfinished_transaction_is_not_dropped_by_close() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    s.exec(d, "CREATE TABLE t (v); BEGIN; INSERT INTO t VALUES (1)").unwrap();
    assert!(s.close(d).unwrap_err().0.contains("Commit"));
    s.exec(d, "COMMIT").unwrap();
    assert_eq!(one(&s, d, "SELECT count(*) FROM t"), 1);
    s.close(d).unwrap();
}

#[test]
fn a_file_that_is_not_a_database_is_refused_and_kept() {
    let p = file("text.db");
    let text = "a text file that is long enough to be read as a header of a database, or so it seems\n".repeat(20);
    std::fs::write(&p, &text).unwrap();
    assert!(Store::default().open(&p, false).unwrap_err().0.contains("not a database"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    std::fs::remove_file(p).unwrap();
}

#[test]
fn a_query_sees_a_column_added_after_prepare() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    s.exec(d, "CREATE TABLE t (a); INSERT INTO t VALUES (1)").unwrap();
    let q = s.prepare(d, 0, 0, "SELECT * FROM t").unwrap();
    s.exec(d, "ALTER TABLE t ADD COLUMN b DEFAULT 7").unwrap();
    assert!(s.fetch(q).unwrap());
    assert_eq!(s.cell(q, "b").unwrap(), &Value::Integer(7));
}

#[test]
fn closing_ends_only_the_queries_of_that_database() {
    let mut s = Store::default();
    let (a, b) = (s.open(Path::new(":memory:"), false).unwrap(), s.open(Path::new(":memory:"), false).unwrap());
    let (qa, qb) = (s.prepare(a, 0, 0, "SELECT 1").unwrap(), s.prepare(b, 0, 0, "SELECT 2").unwrap());
    s.close(a).unwrap();
    assert!(s.fetch(qa).is_err());
    assert!(s.fetch(qb).unwrap());
}

#[test]
fn values_keep_their_meaning() {
    assert_eq!(number(20.0).unwrap(), Value::Integer(20));
    assert_eq!(number(0.5).unwrap(), Value::Real(0.5));
    assert!(number(f64::NAN).is_err());
    assert!(string(&[0xff]).is_err());
    assert_eq!(text_of(&Value::Real(45.0)), b"45");
    assert_eq!(text_of(&Value::Real(1e300)), b"1e300");
    assert_eq!(integer_of(&Value::Integer(i64::MAX)).unwrap(), i64::MAX);
    assert!(integer_of(&Value::Real(1.5)).is_err());
}

#[test]
fn a_query_left_behind_by_a_sub_goes_with_the_next_call() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let kept = s.prepare(d, 0, 100, "SELECT 1").unwrap();
    let mut last = 0;
    for _ in 0..1000 {
        last = s.prepare(d, 0, 200, "SELECT 2").unwrap();
    }
    assert_eq!(s.query_count(), 2);
    // the same variable with another statement, then moved to another place
    assert_eq!(s.prepare(d, last, 200, "SELECT 3").unwrap(), last);
    assert_eq!(s.prepare(d, last, 300, "SELECT 4").unwrap(), last);
    let other = s.prepare(d, 0, 200, "SELECT 5").unwrap();
    assert_eq!(s.query_count(), 3);
    assert!(s.fetch(kept).unwrap() && s.fetch(last).unwrap() && s.fetch(other).unwrap());
    assert_eq!(s.cell(last, "4").unwrap(), &Value::Integer(4));
}

#[test]
fn the_fast_mode_goes_on_and_off_and_searching_works_read_only() {
    let p = file("fast.db");
    let mut s = Store::default();
    let d = s.open(&p, false).unwrap();
    s.exec(d, "CREATE TABLE t (v); INSERT INTO t VALUES (5)").unwrap();
    for (on, mode) in [(true, "wal"), (true, "wal"), (false, "delete")] {
        s.fast(d, on).unwrap();
        assert_eq!(text_of(&s.one(d, "PRAGMA journal_mode").unwrap().unwrap()), mode.as_bytes());
    }
    s.close(d).unwrap();
    let d = s.open(&p, true).unwrap();
    s.begin(d).unwrap();
    assert_eq!(one(&s, d, "SELECT v FROM t"), 5);
    s.exec(d, "COMMIT").unwrap();
    s.close(d).unwrap();
    std::fs::remove_file(p).unwrap();
}

#[test]
fn network_drives_are_told_from_disks() {
    let linux = "/dev/sda1 / ext4 rw 0 0\n//nas/shop /mnt/my\\040shop cifs rw 0 0\nnas:/x /srv nfs4 rw 0 0\n/dev/sdb1 /srv/disk ext4 rw 0 0\n";
    let mac = "/dev/disk3s1 on / (apfs, local, journaled)\n//me@nas/shop on /Volumes/my shop (smbfs, nodev, nosuid)\n";
    for (mounts, f, want) in [
        (linux, "/home/me/a.db", false),
        (linux, "/mnt/my shop/a.db", true),
        (linux, "/srv/a.db", true),
        (linux, "/srv/disk/a.db", false),
        (mac, "/Users/me/a.db", false),
        (mac, "/Volumes/my shop/a.db", true),
        ("", "/a.db", false),
    ] {
        assert_eq!(is_network_mount(mounts, Path::new(f)), want, "{f}");
    }
}
