#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

python3 - <<'PY'
from __future__ import annotations

from pathlib import Path
import struct
import sys


def find_rust_comments(src: str) -> list[tuple[int, str]]:
    findings: list[tuple[int, str]] = []
    n = len(src)
    i = 0
    line = 1

    while i < n:
        ch = src[i]

        if ch == "\n":
            line += 1
            i += 1
            continue

        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            kind = src[i : i + 3] if i + 2 < n and src[i + 2] in ("/", "!") else "//"
            findings.append((line, kind))
            i += 2
            while i < n and src[i] != "\n":
                i += 1
            continue

        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            if i + 3 < n and src[i : i + 4] == "/**/":
                kind = "/*"
            elif i + 2 < n and src[i + 2] in ("*", "!"):
                kind = src[i : i + 3]
            else:
                kind = "/*"
            findings.append((line, kind))
            depth = 1
            i += 2
            while i < n and depth > 0:
                if src[i] == "\n":
                    line += 1
                    i += 1
                elif src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue

        if ch in ("r", "b", "c") and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            j = i
            if ch in ("b", "c") and j + 1 < n and src[j + 1] == "r":
                j += 2
            elif ch == "r":
                j += 1
            else:
                j = -1

            if j != -1:
                hashes = 0
                while j < n and src[j] == "#":
                    hashes += 1
                    j += 1
                if j < n and src[j] == '"':
                    i = j + 1
                    closing = '"' + "#" * hashes
                    while i < n:
                        if src[i] == "\n":
                            line += 1
                            i += 1
                        elif src.startswith(closing, i):
                            i += len(closing)
                            break
                        else:
                            i += 1
                    continue

        if ch == '"':
            i += 1
            while i < n:
                c = src[i]
                if c == "\\":
                    if i + 1 < n:
                        if src[i + 1] == "\n":
                            line += 1
                        i += 2
                    else:
                        i += 1
                elif c == '"':
                    i += 1
                    break
                else:
                    if c == "\n":
                        line += 1
                    i += 1
            continue

        if ch == "'":
            if i + 1 < n and src[i + 1] == "\\":
                i += 2
                if i < n:
                    if src[i] == "\n":
                        line += 1
                    i += 1
                while i < n and src[i] != "'" and src[i] != "\n":
                    i += 1
                if i < n and src[i] == "'":
                    i += 1
                continue
            if i + 2 < n and src[i + 1] not in ("\\", "'", "\n", "\r") and src[i + 2] == "'":
                i += 3
                continue
            i += 1
            continue

        i += 1

    return findings


errors: list[str] = []

rs_files: list[Path] = []
for root in (Path("crates"), Path("src")):
    if root.is_dir():
        rs_files.extend(p for p in root.rglob("*.rs") if "target" not in p.parts)

for path in sorted(rs_files):
    src = path.read_text(encoding="utf-8")
    for line, kind in find_rust_comments(src):
        errors.append(f"{path}:{line}: forbidden Rust comment ({kind})")

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
sprite_root = Path("assets/sprites")
png_files = sorted(sprite_root.rglob("*.png")) if sprite_root.is_dir() else []
for path in png_files:
    data = path.read_bytes()
    if len(data) < 24 or data[:8] != PNG_SIGNATURE:
        errors.append(f"{path}: invalid PNG signature or truncated header")
        continue
    ihdr_len = struct.unpack(">I", data[8:12])[0]
    if ihdr_len != 13 or data[12:16] != b"IHDR":
        errors.append(f"{path}: invalid PNG IHDR chunk")
        continue
    width, height = struct.unpack(">II", data[16:24])
    if width == 0 or height == 0:
        errors.append(f"{path}: empty PNG dimensions ({width}x{height})")

if errors:
    for err in errors:
        print(err, file=sys.stderr)
    sys.exit(1)

print(f"Checked {len(rs_files)} Rust file(s) and {len(png_files)} PNG sprite(s): 0 violations")
PY

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
