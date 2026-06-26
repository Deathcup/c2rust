# C Semantics Guardrails

Use this file when the source C is pointer-heavy, macro-heavy, file-backed, embedded, or layout-sensitive.

## Integer Behavior

- Match widths with `u8`, `i8`, `u16`, `i16`, `u32`, `i32`, `u64`, `i64`, `usize`, `isize`.
- Use `wrapping_*` when C relies on unsigned overflow or observed signed overflow.
- Preserve signed vs unsigned comparisons.
- Check shift counts and cast order.

## Memory and Layout

- Convert owned buffers to `Vec<T>` or `Box<T>`.
- Convert pointer plus length to `&[T]` or `&mut [T]`.
- Keep raw pointers only when nullability or aliasing cannot be expressed safely.
- Use `#[repr(C)]` for externally visible or persisted layouts.
- Treat C strings as bytes unless tests require UTF-8.

## Macros and Configuration

- Turn constants into `const`.
- Turn function-like macros into functions only when argument evaluation order is not observable.
- Preserve feature flags with Rust features or `cfg`.
- Inspect original headers when C2Rust has erased macro intent through preprocessing.

## Files and Persistence

- Match file creation, truncation, append, sync, and recovery behavior.
- Tests usually care about durable observable state more than exact on-disk bytes.
- Start with a deterministic serialization if exact flash layout is not tested.
- Add exact byte layout only when tests inspect raw storage.

## Error Behavior

- Preserve return codes where tests expect codes.
- Use `Result` internally, but expose the expected API externally.
- Do not panic for normal C error paths.
- Match stdout, stderr, and exit status for CLI programs.
