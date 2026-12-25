//! The store without BASIC: what the programs in tests/cases cannot reach, two connections and
//! files that are not what they should be.

use std::path::{Path, PathBuf};

use qb_tuplewood::store::{Store, integer_of, is_network_mount, number, text_of};
use rusqlite::types::{Value, ValueRef};

fn file(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tuplewood-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn one(s: &Store, db: i32, sql: &str) -> i64 {
    integer_of((&s.one(db, sql).unwrap().unwrap()).into()).unwrap()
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
    assert_eq!(s.cell(q, "b").unwrap(), ValueRef::Integer(7));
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
    assert_eq!(text_of(ValueRef::Real(45.0)), b"45");
    assert_eq!(text_of(ValueRef::Real(1e300)), b"1e300");
    assert_eq!(integer_of(ValueRef::Integer(i64::MAX)).unwrap(), i64::MAX);
    assert!(integer_of(ValueRef::Real(1.5)).is_err());
}

#[test]
fn queries_left_behind_by_a_sub_go_when_there_are_many() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let kept = s.prepare(d, 0, 100, "SELECT 1").unwrap();
    let mut last = 0;
    for _ in 0..5000 {
        last = s.prepare(d, 0, 200, "SELECT 2").unwrap();
    }
    // the newest 1000 stay: one of them may be in use at another place
    assert_eq!(s.query_count(), 1002);
    // the same variable with another statement, then moved to another place
    assert_eq!(s.prepare(d, last, 200, "SELECT 3").unwrap(), last);
    assert_eq!(s.prepare(d, last, 300, "SELECT 4").unwrap(), last);
    let other = s.prepare(d, 0, 200, "SELECT 5").unwrap();
    assert_eq!(s.query_count(), 1003);
    assert!(s.fetch(kept).unwrap() && s.fetch(last).unwrap() && s.fetch(other).unwrap());
    assert_eq!(s.cell(last, "4").unwrap(), ValueRef::Integer(4));
}

#[test]
fn large_results_left_behind_do_not_pile_up() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    for _ in 0..20 {
        let q = s.prepare(d, 0, 200, "SELECT zeroblob(10000000)").unwrap();
        assert!(s.fetch(q).unwrap());
    }
    // the last one, and what fits in 64 MiB
    assert_eq!(s.query_count(), 7);
}

#[test]
fn a_query_whose_variable_moved_is_not_lost() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    // an array of queries grew: its first place is used by other variables from then on
    let moved = s.prepare(d, 0, 100, "SELECT 1 AS v UNION SELECT 2").unwrap();
    assert!(s.fetch(moved).unwrap());
    for i in 0..5000 {
        s.prepare(d, 0, 100, "SELECT 3").unwrap();
        if i % 500 == 0 {
            s.set(moved, "x", Value::Null).unwrap_err();
        }
    }
    assert!(s.fetch(moved).unwrap());
    assert_eq!(s.cell(moved, "v").unwrap(), ValueRef::Integer(2));
}

#[test]
fn a_query_that_is_only_read_is_not_lost() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let readers: [fn(&mut Store, i32) -> bool; 4] =
        [|s, q| s.cell(q, "v").is_ok(), |s, q| s.cell_at(q, 1, 1).is_ok(), |s, q| s.cols(q).is_ok(), |s, q| s.col_name(q, 1).is_ok()];
    for read in readers {
        // one row, fetched once, in an array that grew
        let moved = s.prepare(d, 0, 100, "SELECT 1 AS v").unwrap();
        assert!(s.fetch(moved).unwrap());
        for _ in 0..5000 {
            s.prepare(d, 0, 100, "SELECT 3").unwrap();
            assert!(read(&mut s, moved));
        }
    }
}

#[test]
fn swapped_queries_are_both_kept() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let (a, b) = (s.prepare(d, 0, 100, "SELECT 1 AS v").unwrap(), s.prepare(d, 0, 200, "SELECT 2 AS v").unwrap());
    // SWAP: b is at 100 now and gets another statement
    assert_eq!(s.prepare(d, b, 100, "SELECT 3 AS v").unwrap(), b);
    for _ in 0..3000 {
        s.prepare(d, 0, 300, "SELECT 4").unwrap();
    }
    assert!(s.fetch(a).unwrap() && s.fetch(b).unwrap());
    assert_eq!((s.cell(a, "v").unwrap(), s.cell(b, "v").unwrap()), (ValueRef::Integer(1), ValueRef::Integer(3)));
}

#[test]
fn a_run_that_fails_leaves_no_rows_of_the_run_before() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    s.exec(d, "CREATE TABLE t (v); INSERT INTO t VALUES (1), (2)").unwrap();
    let q = s.prepare(d, 0, 0, "SELECT v FROM t").unwrap();
    assert!(s.fetch(q).unwrap());
    s.exec(d, "DROP TABLE t").unwrap();
    assert!(s.run(q).is_err());
    assert!(s.cell(q, "v").is_err() && s.fetch(q).is_err() && s.rows(q).is_err());
}

#[test]
fn values_whose_names_differ_only_in_case_are_told_apart() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let q = s.prepare(d, 0, 0, "SELECT :a AS x, :A AS y, :Name AS z").unwrap();
    for (name, v) in [("a", 1), ("A", 2), ("name", 3)] {
        s.set(q, name, Value::Integer(v)).unwrap();
    }
    assert!(s.fetch(q).unwrap());
    for (col, v) in [("x", 1), ("y", 2), ("z", 3)] {
        assert_eq!(s.cell(q, col).unwrap(), ValueRef::Integer(v));
    }
}

#[test]
fn an_empty_value_alone_on_a_csv_line_is_still_a_row() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    for (sql, want) in [
        ("SELECT 'a' AS v UNION ALL SELECT NULL UNION ALL SELECT '' UNION ALL SELECT 'b'", "v\na\n\"\"\n\"\"\nb\n"),
        ("SELECT NULL AS v, NULL AS w", "v,w\n,\n"),
    ] {
        let q = s.prepare(d, 0, 0, sql).unwrap();
        assert_eq!(String::from_utf8(s.csv(q).unwrap()).unwrap(), want);
    }
}

#[test]
fn the_fast_mode_goes_on_and_off_and_searching_works_read_only() {
    let p = file("fast.db");
    let mut s = Store::default();
    let d = s.open(&p, false).unwrap();
    s.exec(d, "CREATE TABLE t (v); INSERT INTO t VALUES (5)").unwrap();
    for (on, mode) in [(true, "wal"), (true, "wal"), (false, "delete")] {
        s.fast(d, on).unwrap();
        assert_eq!(text_of((&s.one(d, "PRAGMA journal_mode").unwrap().unwrap()).into()), mode.as_bytes());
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

#[test]
fn text_that_is_not_utf8_is_refused_and_kept_as_bytes() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let q = s.prepare(d, 0, 0, "SELECT :v AS v, CAST(x'41ff' AS TEXT) AS w").unwrap();
    s.set_text(q, "v", "ก".as_bytes()).unwrap();
    assert!(s.set_text(q, "v", &[0xff]).unwrap_err().0.contains("not UTF-8"));
    assert!(s.fetch(q).unwrap());
    // the value before stays, and what another program stored wrong can still be read
    assert_eq!(s.cell(q, "v").unwrap(), ValueRef::Text("ก".as_bytes()));
    assert_eq!(s.cell(q, "w").unwrap(), ValueRef::Blob(&[0x41, 0xff]));
}

#[test]
fn blocks_have_every_cell_whatever_fits_in_them() {
    let mut s = Store::default();
    let d = s.open(Path::new(":memory:"), false).unwrap();
    let q = s.prepare(d, 0, 0, "SELECT 1 AS a, 'ทะเล' AS b, NULL AS c UNION ALL SELECT 2.5, '', x'00ff' UNION ALL SELECT -3, 'end', 'x'").unwrap();
    assert_eq!(s.rows(q).unwrap(), 3);
    let every: [&[u8]; 9] = [b"1", "ทะเล".as_bytes(), b"", b"2.5", b"", b"\x00\xff", b"-3", b"end", b"x"];
    for col in 0..=3 {
        let want: Vec<&[u8]> = every.iter().enumerate().filter(|(i, _)| col == 0 || i % 3 == col - 1).map(|(_, c)| *c).collect();
        for size in 0..60 {
            let (mut got, mut out) = (Vec::new(), vec![0u8; size]);
            loop {
                let used = s.block(q, col, got.len(), &mut out).unwrap();
                if used == 0 {
                    break;
                }
                if used > out.len() {
                    out = vec![0; used];
                    continue;
                }
                let mut rest = &out[..used];
                while let Some((length, more)) = rest.split_first_chunk::<4>() {
                    let (text, more) = more.split_at(u32::from_le_bytes(*length) as usize);
                    got.push(text.to_vec());
                    rest = more;
                }
            }
            assert_eq!(got, want, "column {col}, {size} bytes");
        }
    }
    assert!(s.block(q, 4, 0, &mut []).is_err());
    assert_eq!(s.block(q, 3, usize::MAX, &mut []).unwrap(), 0);
}
