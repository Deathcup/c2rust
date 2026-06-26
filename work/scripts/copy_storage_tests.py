#!/usr/bin/env python3
"""Copy the bundled embedded-storage Rust behavior tests into a target Cargo crate."""

from __future__ import annotations

import shutil
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: copy_storage_tests.py <crate-dir>", file=sys.stderr)
        return 2

    root = Path(__file__).resolve().parents[1]
    target = Path(sys.argv[1]).resolve()
    source_test = root / "assets" / "persistent-storage-rust-tests" / "tests" / "storage_behavior.rs"

    if not (target / "Cargo.toml").exists():
        print(f"target is not a Cargo crate: {target}", file=sys.stderr)
        return 1

    tests_dir = target / "tests"
    tests_dir.mkdir(exist_ok=True)
    shutil.copy2(source_test, tests_dir / "storage_behavior.rs")
    print(f"copied {source_test} -> {tests_dir / 'storage_behavior.rs'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
