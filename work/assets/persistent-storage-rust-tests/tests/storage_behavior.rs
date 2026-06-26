use storage_rust::{Error, KvDb, TsDb, TslStatus};
use tempfile::tempdir;

#[test]
fn kv_string_create_update_delete() {
    let dir = tempdir().unwrap();
    let mut db = KvDb::open(dir.path()).unwrap();

    assert_eq!(db.get_string("temp").unwrap(), None);
    db.set_string("temp", "36C").unwrap();
    assert_eq!(db.get_string("temp").unwrap(), Some("36C".to_string()));

    db.set_string("temp", "38C").unwrap();
    assert_eq!(db.get_string("temp").unwrap(), Some("38C".to_string()));

    db.delete("temp").unwrap();
    assert_eq!(db.get_string("temp").unwrap(), None);
}

#[test]
fn kv_blob_preserves_binary_bytes() {
    let dir = tempdir().unwrap();
    let mut db = KvDb::open(dir.path()).unwrap();
    let payload = [0, 1, 2, 255, 0, 10, 13];

    db.set_blob("blob", &payload).unwrap();
    assert_eq!(db.get_blob("blob").unwrap(), Some(payload.to_vec()));

    db.set_blob("blob", &[9, 8, 7]).unwrap();
    assert_eq!(db.get_blob("blob").unwrap(), Some(vec![9, 8, 7]));
}

#[test]
fn kv_rejects_too_long_key() {
    let dir = tempdir().unwrap();
    let mut db = KvDb::open(dir.path()).unwrap();
    let key = "x".repeat(64);

    assert_eq!(db.set_string(&key, "bad"), Err(Error::KeyName));
}

#[test]
fn kv_defaults_do_not_overwrite_existing_values() {
    let dir = tempdir().unwrap();
    let mut db = KvDb::open(dir.path()).unwrap();

    db.set_string("boot_count", "7").unwrap();
    db.set_defaults(&[("boot_count", b"0".as_slice()), ("mode", b"auto".as_slice())]).unwrap();

    assert_eq!(db.get_string("boot_count").unwrap(), Some("7".to_string()));
    assert_eq!(db.get_string("mode").unwrap(), Some("auto".to_string()));
}

#[test]
fn kv_iteration_has_one_entry_per_live_key() {
    let dir = tempdir().unwrap();
    let mut db = KvDb::open(dir.path()).unwrap();

    db.set_string("b", "2").unwrap();
    db.set_string("a", "1").unwrap();
    db.set_string("b", "3").unwrap();
    db.delete("a").unwrap();
    db.set_string("c", "4").unwrap();

    assert_eq!(db.iter_keys(), vec!["b".to_string(), "c".to_string()]);
}

#[test]
fn kv_persists_after_reopen() {
    let dir = tempdir().unwrap();
    {
        let mut db = KvDb::open(dir.path()).unwrap();
        db.set_string("name", "storage-core").unwrap();
        db.set_blob("bytes", &[1, 3, 3, 7]).unwrap();
    }

    let db = KvDb::open(dir.path()).unwrap();
    assert_eq!(db.get_string("name").unwrap(), Some("storage-core".to_string()));
    assert_eq!(db.get_blob("bytes").unwrap(), Some(vec![1, 3, 3, 7]));
}

#[test]
fn tsdb_append_and_iterate_forward_reverse() {
    let dir = tempdir().unwrap();
    let mut db = TsDb::open(dir.path(), 128).unwrap();

    db.append_with_ts(2, b"2").unwrap();
    db.append_with_ts(4, b"4").unwrap();
    db.append_with_ts(6, b"6").unwrap();

    assert_eq!(db.iter().map(|r| r.time).collect::<Vec<_>>(), vec![2, 4, 6]);
    assert_eq!(db.iter_reverse().map(|r| r.time).collect::<Vec<_>>(), vec![6, 4, 2]);
}

#[test]
fn tsdb_time_range_is_inclusive() {
    let dir = tempdir().unwrap();
    let mut db = TsDb::open(dir.path(), 128).unwrap();

    for time in [2, 4, 6, 8, 10] {
        db.append_with_ts(time, time.to_string().as_bytes()).unwrap();
    }

    let found = db.iter_by_time(4, 8).map(|r| r.time).collect::<Vec<_>>();
    assert_eq!(found, vec![4, 6, 8]);
    assert_eq!(db.iter_by_time(11, 12).count(), 0);
}

#[test]
fn tsdb_query_count_and_status_update() {
    let dir = tempdir().unwrap();
    let mut db = TsDb::open(dir.path(), 128).unwrap();

    for time in [2, 4, 6, 8] {
        db.append_with_ts(time, b"log").unwrap();
    }

    assert_eq!(db.query_count(0, 10, TslStatus::Write), 4);
    db.set_status_by_time(2, TslStatus::UserStatus1).unwrap();
    db.set_status_by_time(4, TslStatus::Deleted).unwrap();

    assert_eq!(db.query_count(0, 10, TslStatus::Write), 2);
    assert_eq!(db.query_count(0, 10, TslStatus::UserStatus1), 1);
    assert_eq!(db.query_count(0, 10, TslStatus::Deleted), 1);
}

#[test]
fn tsdb_clean_removes_all_records() {
    let dir = tempdir().unwrap();
    let mut db = TsDb::open(dir.path(), 128).unwrap();

    db.append_with_ts(1, b"a").unwrap();
    db.append_with_ts(2, b"b").unwrap();
    db.clean().unwrap();

    assert_eq!(db.iter().count(), 0);
}

#[test]
fn tsdb_persists_after_reopen() {
    let dir = tempdir().unwrap();
    {
        let mut db = TsDb::open(dir.path(), 128).unwrap();
        db.append_with_ts(10, b"ten").unwrap();
        db.append_with_ts(20, b"twenty").unwrap();
        db.set_status_by_time(20, TslStatus::UserStatus2).unwrap();
    }

    let db = TsDb::open(dir.path(), 128).unwrap();
    let records = db.iter().map(|r| (r.time, r.status, r.data.clone())).collect::<Vec<_>>();
    assert_eq!(records, vec![
        (10, TslStatus::Write, b"ten".to_vec()),
        (20, TslStatus::UserStatus2, b"twenty".to_vec()),
    ]);
}

#[test]
fn tsdb_rejects_blob_larger_than_max_len() {
    let dir = tempdir().unwrap();
    let mut db = TsDb::open(dir.path(), 4).unwrap();

    assert_eq!(db.append_with_ts(1, b"12345"), Err(Error::SavedFull));
}
