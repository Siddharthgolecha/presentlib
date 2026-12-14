#!/usr/bin/env python3
"""Print the exact wasm-bindgen version pinned in Cargo.lock.

Usage: scripts/wasm-bindgen-version.py [path/to/Cargo.lock]

The wasm-bindgen CLI must be exactly the version of the wasm-bindgen crate that the
module was compiled against, otherwise the generated glue refuses to load. The
playground workflow installs the CLI at the version printed here. Exit status 1 when
the lock file has no (or more than one) wasm-bindgen package.
"""

import re
import sys
from pathlib import Path

PACKAGE = re.compile(
    r'\[\[package\]\]\nname = "wasm-bindgen"\nversion = "([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?)"'
)


def pinned_version(text):
    versions = sorted(set(PACKAGE.findall(text)))
    if len(versions) != 1:
        raise ValueError(f"expected exactly one wasm-bindgen package in Cargo.lock, found {versions}")
    return versions[0]


def main(argv):
    lock = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parents[1] / "Cargo.lock"
    try:
        print(pinned_version(lock.read_text(encoding="utf-8")))
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
