#!/usr/bin/env python3
"""The full pre-merge port check. Standard library only; Windows and Linux.

Runs from any directory and never stops early: every failure is reported
at the end and the exit status is non-zero if any check failed.

It reuses dev_check.py (the same command runner, batched fmt and Bash
lookup) and adds what `dev_check.py full` lacks: nightly rustfmt
(rustfmt.toml has nightly-only options), clippy with all features, and
tests with all features.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))

import dev_check  # noqa: E402  (needs the path above)


def commands(metadata: dict, bash: str) -> list[tuple[str, ...]]:
    python = sys.executable
    return [
        (python, "-m", "unittest", "discover", "-s", "scripts", "-p", "test_*.py"),
        # Batched by package: one `cargo fmt --all` call passes the Windows
        # command-line limit.
        *(("cargo", "+nightly", *command[1:]) for command in dev_check.fmt_commands(metadata)),
        ("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"),
        ("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--all-features",
         "--", "-D", "warnings"),
        # Tests read the pinned upstream sources (upstream/). The script
        # skips checkouts that are already at their pinned ref.
        (bash, "scripts/fetch-upstream.sh"),
        ("cargo", "test", "--locked", "--workspace", "--all-features", "--no-fail-fast"),
        (python, "scripts/interpreter_check.py"),
        (bash, "scripts/sources.sh", "--check"),
        (bash, "scripts/parity-check.sh"),
        (python, "scripts/classes.py", "check"),
    ]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bash", help="Bash executable for source/parity checks (auto-detect Git Bash on Windows)")
    options = parser.parse_args()
    metadata = json.loads(dev_check.capture(
        "cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    return dev_check.run_checks(commands(metadata, dev_check.bash_executable(options.bash)))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode or 1)
    except OSError as error:
        sys.exit(str(error))
