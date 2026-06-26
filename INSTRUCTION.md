# C to Rust Contest Instructions

You must convert the supplied C code into Rust and make the Rust implementation pass the evaluator's tests. Treat the original C behavior as the specification.

Read and follow these files in order. All paths are relative to the directory containing this `INSTRUCTION.md`:

1. `work/SKILL.md`
2. `work/references/workflow.md`
3. `work/references/c-semantics.md` if the C code uses pointers, macros, files, embedded storage, integer tricks, or custom memory layout
4. `work/references/embedded-storage.md` if the project resembles a key-value store, time-series log, embedded database, or flash/file-backed persistence library

If this package includes `work/assets/persistent-storage-rust-tests/`, use it as a ready-made Rust test harness for embedded persistent-storage conversions.
To copy the storage behavior tests into a target Cargo crate, run:

```text
python work/scripts/copy_storage_tests.py <crate-dir>
```

Priority order:

1. Correct observable behavior.
2. Buildable Rust.
3. Matching public API and file layout.
4. Provided tests.
5. Differential tests against the original C.
6. Idiomatic Rust.

Do not call the original C implementation from final Rust unless the contest explicitly allows FFI.
