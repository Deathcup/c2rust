use flashdb_rust::{Error, KvDb, KV_NAME_MAX};
use tempfile::tempdir;

fn open_kv(sectors: u32) -> KvDb {
    let dir = tempdir().unwrap().keep();
    let mut db = KvDb::new("test_kv", dir);
    db.set_sector_size(4096);
    db.set_max_size(4096 * sectors);
    db.set_file_mode(true);
    db.init(None).unwrap();
    db
}

#[test]
fn test_fdb_kvdb_init() {
    let db = open_kv(4);
    assert!(db.init_ok);
    assert_eq!(db.name(), "test_kv");
}

#[test]
fn test_fdb_kvdb_init_check() {
    let db = open_kv(4);
    assert_eq!(db.oldest_addr, 0);
    assert_eq!(db.oldest_addr % db.sec_size, 0);
}

#[test]
fn test_fdb_create_kv_blob() {
    let mut db = open_kv(4);
    let tick = 0x1234_5678u32.to_le_bytes();
    db.set_blob("kv_blob_test", &tick).unwrap();
    assert_eq!(db.get_blob("kv_blob_test").unwrap(), tick);
    let obj = db.get_obj("kv_blob_test").unwrap();
    assert_eq!(obj.name, "kv_blob_test");
    assert_eq!(obj.saved_data_size, tick.len());
}

#[test]
fn test_fdb_change_kv_blob() {
    let mut db = open_kv(4);
    db.set_blob("kv_blob_test", &1u32.to_le_bytes()).unwrap();
    db.set_blob("kv_blob_test", &2u32.to_le_bytes()).unwrap();
    assert_eq!(db.get_blob("kv_blob_test").unwrap(), 2u32.to_le_bytes());
    assert_eq!(db.iter().filter(|kv| kv.name == "kv_blob_test").count(), 1);
}

#[test]
fn test_fdb_del_kv_blob() {
    let mut db = open_kv(4);
    db.set_blob("kv_blob_test", &1u32.to_le_bytes()).unwrap();
    db.set_blob("kv_blob_test", &[]).unwrap();
    assert_eq!(db.get_blob("kv_blob_test"), Some(Vec::new()));
    db.delete("kv_blob_test").unwrap();
    assert_eq!(db.get_blob("kv_blob_test"), None);
}

#[test]
fn test_fdb_create_kv() {
    let mut db = open_kv(4);
    db.set_string("kv_test", "create").unwrap();
    assert_eq!(db.get_string("kv_test").unwrap(), "create");
}

#[test]
fn test_fdb_change_kv() {
    let mut db = open_kv(4);
    db.set_string("kv_test", "old").unwrap();
    db.set_string("kv_test", "new").unwrap();
    assert_eq!(db.get_string("kv_test").unwrap(), "new");
    assert_eq!(db.iter_keys(), vec!["kv_test".to_string()]);
}

#[test]
fn test_fdb_del_kv() {
    let dir = tempdir().unwrap().keep();
    {
        let mut db = KvDb::new("test_kv", &dir);
        db.init(None).unwrap();
        db.set_string("kv_test", "value").unwrap();
        db.delete("kv_test").unwrap();
        assert_eq!(db.get_string("kv_test"), None);
    }
    let mut rebooted = KvDb::new("test_kv", &dir);
    rebooted.init(None).unwrap();
    assert_eq!(rebooted.get_string("kv_test"), None);
}

#[test]
fn test_fdb_gc() {
    let dir = tempdir().unwrap().keep();
    let mut db = KvDb::new("test_kv", &dir);
    db.set_max_size(4096 * 4);
    db.init(None).unwrap();
    for round in 0..12 {
        for i in 0..8 {
            let value = vec![round as u8; 128 + i * 3];
            db.set_blob(&format!("kv{i}"), &value).unwrap();
        }
        for i in [1, 3, 5] {
            db.delete(&format!("kv{i}")).unwrap();
        }
    }
    db.deinit().unwrap();
    let mut rebooted = KvDb::new("test_kv", &dir);
    rebooted.set_max_size(4096 * 4);
    rebooted.init(None).unwrap();
    assert_eq!(rebooted.len(), 5);
    assert!(rebooted.get_blob("kv0").is_some());
    assert!(rebooted.get_blob("kv1").is_none());
}

#[test]
fn test_fdb_gc2() {
    let dir = tempdir().unwrap().keep();
    let mut db = KvDb::new("test_kv", &dir);
    db.set_max_size(4096 * 4);
    db.init(None).unwrap();
    db.set_blob("kv_large", &vec![0xAB; 4096]).unwrap();
    for i in 0..12 {
        db.set_blob(&format!("kv{i}"), &vec![i as u8; 96]).unwrap();
    }
    db.delete("kv_large").unwrap();
    db.set_blob("kv_after_gc", b"alive").unwrap();
    db.deinit().unwrap();
    let mut rebooted = KvDb::new("test_kv", &dir);
    rebooted.set_max_size(4096 * 4);
    rebooted.init(None).unwrap();
    assert_eq!(rebooted.get_blob("kv_large"), None);
    assert_eq!(rebooted.get_blob("kv_after_gc"), Some(b"alive".to_vec()));
}

#[test]
fn test_fdb_scale_up() {
    let dir = tempdir().unwrap().keep();
    let mut db = KvDb::new("test_kv", &dir);
    db.set_max_size(4096 * 4);
    db.init(None).unwrap();
    for i in 0..20 {
        db.set_blob(&format!("old{i}"), &vec![i as u8; 128])
            .unwrap();
    }
    db.deinit().unwrap();

    let mut expanded = KvDb::new("test_kv", &dir);
    expanded.set_max_size(4096 * 8);
    expanded.init(None).unwrap();
    for i in 0..20 {
        assert_eq!(
            expanded.get_blob(&format!("old{i}")).unwrap(),
            vec![i as u8; 128]
        );
    }
    for i in 0..40 {
        expanded
            .set_blob(&format!("new{i}"), &vec![0x55; 96])
            .unwrap();
    }
    assert_eq!(expanded.len(), 60);
}

#[test]
fn test_fdb_kvdb_set_default() {
    let mut db = open_kv(4);
    db.set_string("mode", "manual").unwrap();
    db.clear_to_defaults(&[("mode", b"auto"), ("boot_count", b"0")])
        .unwrap();
    assert_eq!(db.get_string("mode").unwrap(), "auto");
    assert_eq!(db.get_string("boot_count").unwrap(), "0");
    assert_eq!(db.len(), 2);
}

#[test]
fn test_fdb_kvdb_deinit() {
    let mut db = open_kv(4);
    assert!(db.deinit().is_ok());
    assert!(!db.init_ok);
}

#[test]
fn test_kv_name_limit_matches_c_header() {
    let mut db = open_kv(4);
    let too_long = "x".repeat(KV_NAME_MAX);
    assert_eq!(db.set_string(&too_long, "bad"), Err(Error::KeyName));
}
