# General C to Rust Workflow

Use this file for every C-to-Rust conversion.

## 1. Recon

Inspect:

- Build files: `Makefile`, `CMakeLists.txt`, `compile_commands.json`, scripts, test commands.
- Public surface: headers, exported functions, CLI flags, stdin/stdout, files, return codes.
- Tests: Rust tests, C tests, shell tests, fixtures, sample outputs.
- Hard C features: macros, global state, pointer aliasing, byte strings, custom allocators, integer overflow, packed structs.

Write down the smallest public Rust shape that tests can call before translating internals.

## 2. Build a Thin Rust Shell

Create the minimal Cargo project:

- Library task: `src/lib.rs` with the expected public types and functions.
- Binary task: `src/main.rs` with matching CLI behavior.
- Mixed task: expose a library and keep the binary thin.

Stub the public API with simple return values only long enough to compile tests. Then replace stubs slice by slice.

## 3. Translate in Slices

Port in this order:

1. Constants, enums, error codes.
2. Data structs with safe Rust ownership.
3. Pure utility functions.
4. Core create/read/update/delete behavior.
5. Iterators and callbacks.
6. Persistence, recovery, and edge cases.
7. Performance-sensitive details.

After every slice run:

```text
cargo fmt
cargo test
```

If tests fail, fix the smallest behavior. Do not refactor broadly while tests are red.

## 4. Use C2Rust Carefully

If `c2rust` and `compile_commands.json` are available:

1. Run C2Rust for a mechanical baseline.
2. Use generated Rust as a behavior map, not as the final architecture.
3. Keep useful constants, struct fields, state machines, and edge-case branches.
4. Replace pointer-heavy generated code with safe Rust only after tests cover the behavior.

If C2Rust fails, continue manually. Do not get stuck on the tool.

## 5. Differential Test

When the C program can run:

1. Build the C version.
2. Build the Rust version.
3. Run both on the same inputs.
4. Compare stdout, stderr, exit status, output files, and persisted state.

Generate edge cases: empty input, one item, duplicate keys, long names, binary data, invalid input, max/min integers, boundaries, and random small cases.

## 6. Finish

Before final response:

- Run `cargo fmt`.
- Run the strongest available test command.
- Report how many tests passed and what remains unsupported.
- Do not claim full conversion if only a behavioral subset was ported.
