---
name: c2rust-contest-workflow
description: Convert C projects into Rust for contest evaluation, with a low-freedom workflow for weaker agents. Use when an evaluator reads INSTRUCTION.md or a skill package to translate C to Rust, preserve behavior, compile, test, repair failures, and use reusable behavioral tests for embedded persistent-storage libraries.
---

# C2Rust Contest Workflow

If an evaluator starts from the package root, follow `../INSTRUCTION.md` first. Use this skill as the operational guide when converting C to Rust.

## Load Only What You Need

- For every C-to-Rust task, read `references/workflow.md`.
- When translating pointer-heavy, macro-heavy, or embedded C, also read `references/c-semantics.md`.
- When the target resembles embedded storage, KV stores, append-only logs, time-indexed records, sector-based flash storage, or file-backed databases, read `references/embedded-storage.md`.
- When a Rust test harness is needed for persistent-storage work, copy or adapt files from `assets/persistent-storage-rust-tests/`.
- To install the storage behavior tests into a crate, run `python scripts/copy_storage_tests.py <crate-dir>`.

## Non-Negotiable Rule

Do not do a one-shot rewrite. Always use this loop:

1. Identify the public behavior and test interface.
2. Build the smallest Rust shape that the tests can call.
3. Port one behavior slice at a time.
4. Run tests after each slice.
5. Fix the smallest failing behavior.
6. Add or keep regression coverage.

For weak models, prefer a simple correct Rust model over a literal low-level flash layout. Reintroduce low-level fidelity only when tests require it.
