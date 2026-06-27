use flashdb_rust::{TimeSeriesDb, TslStatus};
use tempfile::tempdir;

fn open_ts(max_len: usize) -> TimeSeriesDb {
    let dir = tempdir().unwrap().keep();
    let mut db = TimeSeriesDb::new("test_ts", dir, max_len);
    db.set_sector_size(4096);
    db.set_max_size(4096 * 16);
    db.set_file_mode(true);
    db.init().unwrap();
    db
}

#[test]
fn test_fdb_tsdb_init_ex() {
    let db = open_ts(128);
    assert!(db.init_ok);
    assert_eq!(db.name(), "test_ts");
    assert!(db.max_blob_count() > 0);
}

#[test]
fn test_fdb_tsl_append() {
    let mut db = open_ts(128);
    for i in 1..=256 {
        let time = i * 2;
        db.append_with_ts(time, time.to_string().as_bytes())
            .unwrap();
    }
    assert_eq!(db.query_count(0, 512, TslStatus::Write), 256);
}

#[test]
fn test_fdb_tsl_append_by_time() {
    let mut db = open_ts(128);
    db.append_with_ts(10, b"a").unwrap();
    db.append_with_ts(20, b"b").unwrap();
    assert_eq!(db.last_time(), 20);
    assert_eq!(
        db.iter().map(|record| record.time).collect::<Vec<_>>(),
        vec![10, 20]
    );
}

#[test]
fn test_fdb_tsl_iter() {
    let dir = tempdir().unwrap().keep();
    {
        let mut db = TimeSeriesDb::new("test_ts", &dir, 128);
        db.init().unwrap();
        for i in 1..=64 {
            let time = i * 2;
            db.append_with_ts(time, time.to_string().as_bytes())
                .unwrap();
        }
    }
    let mut rebooted = TimeSeriesDb::new("test_ts", &dir, 128);
    rebooted.init().unwrap();
    for record in rebooted.iter() {
        assert_eq!(record.time.to_string().as_bytes(), record.data.as_slice());
    }
}

#[test]
fn test_fdb_tsl_iter_reverse() {
    let mut db = open_ts(128);
    for time in [2, 4, 6, 8] {
        db.append_with_ts(time, time.to_string().as_bytes())
            .unwrap();
    }
    assert_eq!(
        db.iter_reverse()
            .map(|record| record.time)
            .collect::<Vec<_>>(),
        vec![8, 6, 4, 2]
    );
}

#[test]
fn test_fdb_tsl_iter_by_time() {
    let mut db = open_ts(128);
    for time in [2, 4, 6, 8, 10] {
        db.append_with_ts(time, time.to_string().as_bytes())
            .unwrap();
    }
    assert_eq!(
        db.iter_by_time(4, 8)
            .map(|record| record.time)
            .collect::<Vec<_>>(),
        vec![4, 6, 8]
    );
    for cur in [2, 4, 6, 8, 10] {
        assert_eq!(db.iter_by_time(cur, cur).next().unwrap().time, cur);
    }
}

#[test]
fn test_fdb_tsl_query_count() {
    let mut db = open_ts(128);
    for time in [2, 4, 6, 8] {
        db.append_with_ts(time, b"log").unwrap();
    }
    assert_eq!(db.query_count(0, 8, TslStatus::Write), 4);
    assert_eq!(db.query_count(3, 7, TslStatus::Write), 2);
}

#[test]
fn test_fdb_tsl_set_status() {
    let mut db = open_ts(128);
    for time in [2, 4, 6, 8] {
        db.append_with_ts(time, b"log").unwrap();
    }
    for index in 0..2 {
        db.set_status_at_index(index, TslStatus::UserStatus1)
            .unwrap();
    }
    for index in 2..4 {
        db.set_status_at_index(index, TslStatus::Deleted).unwrap();
    }
    assert_eq!(db.query_count(0, 8, TslStatus::UserStatus1), 2);
    assert_eq!(db.query_count(0, 8, TslStatus::Deleted), 2);
    assert_eq!(db.query_count(0, 8, TslStatus::Write), 0);
}

#[test]
fn test_fdb_tsl_clean() {
    let dir = tempdir().unwrap().keep();
    {
        let mut db = TimeSeriesDb::new("test_ts", &dir, 128);
        db.init().unwrap();
        db.append_with_ts(2, b"a").unwrap();
        db.append_with_ts(4, b"b").unwrap();
        db.clean().unwrap();
    }
    let mut rebooted = TimeSeriesDb::new("test_ts", &dir, 128);
    rebooted.init().unwrap();
    assert_eq!(rebooted.len(), 0);
}

#[test]
fn test_fdb_tsl_iter_by_time_1() {
    let mut db = open_ts(4);
    for time in (2..=200).step_by(2) {
        db.append_with_ts(time, &(time as i32).to_le_bytes())
            .unwrap();
    }
    let all = db
        .iter_by_time(0, i32::MAX)
        .map(|r| r.time)
        .collect::<Vec<_>>();
    assert_eq!(all.first(), Some(&2));
    assert_eq!(all.last(), Some(&200));
    assert_eq!(db.iter_by_time(50, 60).count(), 6);
    assert_eq!(db.iter_by_time(60, 50).count(), 0);
}

#[test]
fn test_fdb_tsdb_control() {
    let mut db = open_ts(128);
    db.set_rollover(false);
    db.set_sector_size(2048);
    db.set_max_size(2048 * 4);
    assert!(!db.rollover);
    assert_eq!(db.sec_size, 2048);
    assert_eq!(db.max_size, 8192);
}

#[test]
fn test_fdb_tsdb_deinit() {
    let mut db = open_ts(128);
    assert!(db.deinit().is_ok());
    assert!(!db.init_ok);
}

#[test]
fn test_fdb_github_issue_249() {
    let dir = tempdir().unwrap().keep();
    {
        let mut db = TimeSeriesDb::new("storage_tsdb", &dir, 10 * 1024);
        db.set_sector_size(4096);
        db.set_max_size(4096 * 4);
        db.init().unwrap();
        db.clean().unwrap();
        db.append_with_ts(2, &vec![0x11; 4096]).unwrap();
        db.append_with_ts(4, &vec![0x22; 4096]).unwrap();
        db.append_with_ts(6, &vec![0x33; 2048]).unwrap();
    }
    for _ in 0..3 {
        let mut db = TimeSeriesDb::new("storage_tsdb", &dir, 10 * 1024);
        db.set_sector_size(4096);
        db.set_max_size(4096 * 4);
        db.init().unwrap();
        assert_eq!(db.query_count(2, 6, TslStatus::Write), 3);
        assert_eq!(db.query_count(0, i32::MAX, TslStatus::Write), 3);
    }
}
