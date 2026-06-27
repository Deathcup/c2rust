use flashdb_rust::{KvDb, TimeSeriesDb};
use std::env;
use std::time::Instant;

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "smoke".to_string());
    match mode.as_str() {
        "bench" => run_bench(),
        _ => run_smoke(),
    }
}

fn run_smoke() {
    let root = env::temp_dir().join("flashdb_rust_smoke");
    let _ = std::fs::remove_dir_all(&root);
    let mut kv = KvDb::open(root.join("kv")).expect("open kv");
    kv.set_string("boot_count", "1").expect("set kv");
    let mut ts = TimeSeriesDb::open(root.join("ts"), 128).expect("open ts");
    ts.append_with_ts(1, b"boot").expect("append tsl");
    println!(
        "flashDB_rust smoke ok: kv={}, tsl={}",
        kv.get_string("boot_count").unwrap_or_default(),
        ts.query_count(0, i32::MAX, flashdb_rust::TslStatus::Write)
    );
}

fn run_bench() {
    let root = env::temp_dir().join("flashdb_rust_bench");
    let _ = std::fs::remove_dir_all(&root);
    let mut kv = KvDb::open(root.join("kv")).expect("open kv");
    kv.set_sector_size(4096);
    kv.set_max_size(4096 * 128);
    let start = Instant::now();
    for i in 0..1000 {
        kv.set_string(&format!("str_{i}"), &format!("val_{i}"))
            .expect("set");
    }
    println!("KVDB set string: {:.2?}", start.elapsed());

    let mut ts = TimeSeriesDb::open(root.join("ts"), 128).expect("open ts");
    ts.set_sector_size(4096);
    ts.set_max_size(4096 * 128);
    let start = Instant::now();
    for i in 0..2000 {
        ts.append_with_ts(i, &[0xCD; 64]).expect("append");
    }
    println!("TSDB append: {:.2?}", start.elapsed());
}
