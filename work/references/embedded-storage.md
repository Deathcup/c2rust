# Embedded Persistent Storage Conversion Plan

Use this file for embedded C storage libraries that combine key-value records, blob values, append-only logs, time-indexed records, sector-based allocation, garbage collection, or file/flash persistence.

## Understand the C Target

Many embedded storage libraries provide:

- A key-value database: string/blob values, delete, overwrite, default records, iteration, garbage collection, file/flash backends.
- A time-indexed log database: append-only records, forward/reverse iteration, inclusive time-range query, status update, clean, rollover.
- Public APIs in headers under `inc/`, `include/`, or project-specific API directories.
- Core implementation split across key-value, time-log, file backend, low-level flash, and utility modules.
- C tests that exercise create/read/update/delete, persistence, iteration, GC, status changes, and reboot recovery.

## Rust Model for First Passing Version

For a weaker model, do not start by recreating the physical flash sector format. Start with a correct behavioral model:

- `KvDb`: `BTreeMap<String, Vec<u8>>` plus optional deterministic file persistence.
- `TsDb`: `Vec<TslRecord>` plus optional deterministic file persistence.
- `TslRecord`: timestamp, status, payload bytes.
- Error enum: name too long, full, not found, I/O, invalid data.
- Iterators return snapshots or borrowed records with stable ordering.

Only implement sector headers, dirty status, GC addresses, and exact flash layout if tests inspect them.

The intended first milestone is a Rust behavioral core that passes tests for KV strings, blobs, defaults, deletion, iteration, persistence, time-log append, range query, status update, clean, persistence, and max blob length. Do not attempt byte-for-byte sector compatibility until behavior tests pass.

## Required Behavior Slices

Port and test in this order:

1. KV string set/get/delete.
2. KV blob set/get/delete with binary bytes.
3. Overwrite existing keys without duplicates in iteration.
4. Default KV insertion that does not overwrite existing keys unless C behavior requires update.
5. Reopen persistence for the key-value store.
6. KV iteration in deterministic key order or insertion order; choose the order required by tests.
7. Time-log append with increasing timestamps.
8. Time-log append with explicit timestamps.
9. Time-log iterate forward and reverse.
10. Time-log query by inclusive time range.
11. Time-log query by status.
12. Time-log set status.
13. Time-log clean.
14. Reopen persistence for the time-log store.

## Storage Edge Cases

Test:

- Empty key, too-long key, missing key.
- Empty blob and binary blob containing `0`.
- Repeated overwrite of the same key.
- Delete then recreate.
- Reopen after each mutation.
- Duplicate timestamps.
- Time range with no records.
- Status transitions from write to user status and deleted.
- Max blob count estimate.

## Adapting the Supplied Rust Tests

The reusable tests in `assets/persistent-storage-rust-tests/tests/storage_behavior.rs` expect a crate named `storage_rust` with these public items:

```rust
KvDb, TsDb, TslStatus, Error
```

If the converted crate uses different names, either add compatibility wrappers or adapt the imports in the tests. Prefer wrappers, because they make hidden tests easier to satisfy.

Minimum compatibility API expected by the tests:

- `KvDb::open(path) -> Result<KvDb, Error>`
- `KvDb::set_string`, `get_string`, `set_blob`, `get_blob`, `delete`, `set_defaults`, `iter_keys`
- `TsDb::open(path, max_len) -> Result<TsDb, Error>`
- `TsDb::append_with_ts`, `iter`, `iter_reverse`, `iter_by_time`, `query_count`, `set_status_by_time`, `clean`
- `TslRecord` items yielded by TSDB iterators with public `time`, `status`, and `data`
- `TslStatus::{Write, UserStatus1, Deleted, UserStatus2}`
- `Error::{KeyName, SavedFull}` at minimum

If a weak model struggles, implement exactly this API first. Add lower-level C-compatible APIs after these tests pass.

## Trial Lessons to Preserve

- Use `BTreeMap` for deterministic live KV iteration unless tests require insertion order.
- Reject keys with length `>= 64` when the C headers define a maximum name length of 64 and describe valid keys as shorter than the maximum.
- Store string values as bytes; decode with lossless or explicit UTF-8 only at string API boundaries.
- Persist after each mutating operation. It is slower but easier to reason about and matches power-loss-oriented expectations better than delayed flushing.
- Use a simple magic-tagged binary file for the first Rust version. Exact flash-sector bytes are a later milestone.
- Make time ranges inclusive at both ends when the C iterator includes endpoints.
- Treat status updates as record mutations and flush immediately.
- Keep deleted time-log records queryable by `Deleted` status unless tests require physical removal.
- For translated benchmarks and stress tests, set sector size, sector count, maximum database size, blob size, and rollover policy to match the C benchmark before running. A correct implementation can otherwise fail with `SavedFull` simply because the Rust harness kept a smaller default capacity.
- When the scoring guide counts C test-case consistency, keep Rust test names close to the C scenario names and cover initialization/deinitialization, control settings, GC-like compaction behavior, scale-up, reboot persistence, sector-boundary time queries, and issue-regression cases even if the Rust implementation uses a simpler storage model.

## Final Honesty Check

If the Rust version passes the supplied behavioral tests but does not reproduce exact flash-sector bytes, say so. That is still a useful first conversion, but it is not a full low-level port.
