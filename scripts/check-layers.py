#!/usr/bin/env python3
# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
"""Checks the portal API's module boundaries (crates/api/src).

    python scripts/check-layers.py            check; exits 1 on a broken rule
    python scripts/check-layers.py --report   also list the files and functions near the limits

The layers, lowest first:

- `platform`: tools that know no feature, no user and no route. Imports only `platform`.
- `identity`: who is asking (sessions, launcher tokens, licences, release tokens). Imports
  `platform`, `state` and itself.
- `state`: `AppState`. May name feature types (caches, clients); never `app`.
- `features::X`: one feature each. Imports `platform`, `identity`, `state`, itself, and another
  feature only along an edge of `EDGES`, and only through that feature's facade (its `mod.rs`):
  a path into another feature's submodules (`routes`, `store`, `model`, ...) is refused.
- `app`: the only place that knows every feature (router, serve, CLI, jobs, middleware).
  Imports anything; nothing imports it.

SQL (`sqlx::query*`) is allowed only in `store.rs` files (or a `store/` folder), `identity/`,
`platform/signing.rs` and `app/`.

Size limits: a source file at most 600 lines without its tests (400 is the target), a function at
most 60 lines outside store files; the exceptions are listed below.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates" / "api" / "src"

# Which feature may use which other feature (through its facade).
EDGES: dict[str, set[str]] = {
    "accounts": {"chat", "telemetry", "profile_sharing", "assets", "guard"},
    "admin": {"accounts", "listing"},
    "assets": {"quotas"},
    "bench": set(),
    "chat": {"friends"},
    "docs": set(),
    "friends": {"listing"},
    "guard": set(),
    "hosted_assets": {"hosting"},
    "hosting": {"reachability", "listing", "servers", "whitelist"},
    "punches": {"hosting", "reachability"},
    "launcher": {"oauth", "support", "profile_sharing", "reachability", "guard"},
    "listing": {"reachability"},
    "mod_blocks": set(),
    "oauth": set(),
    "panel": set(),
    "profile_sharing": {"hosting"},
    "profiles": {"reachability", "friends", "listing"},
    "quotas": set(),
    "reachability": {"listing"},
    "releases": set(),
    "reports": set(),
    "servers": {"quotas", "listing"},
    "support": {"chat"},
    "telemetry": set(),
    "whitelist": {"panel"},
}

# Top-level modules the rules do not check yet: none since the move.
LEGACY: set[str] = set()

# File and function sizes are checked; test files (`tests.rs`, `tests/`) are not.
CHECK_FILE_SIZES = True
CHECK_FUNCTION_SIZES = True
FILE_TARGET = 400
FILE_LIMIT = 600
FUNCTION_LIMIT = 60
# Files allowed past FILE_LIMIT: generated-format parsers that read best in one piece.
FILE_EXCEPTIONS = {
    "features/telemetry/wire.rs",
    "features/reachability/quic.rs",
}
# Functions allowed past FUNCTION_LIMIT (path, function name): one arm per record kind of the
# telemetry format, which read best side by side.
FUNCTION_EXCEPTIONS: set[tuple[str, str]] = {
    ("features/telemetry/wire.rs", "read_record"),
    ("features/telemetry/wire.rs", "check"),
    ("features/telemetry/wire.rs", "record"),
    ("features/telemetry/file.rs", "row"),
}

SQL = re.compile(r"\bsqlx::query(?:_as|_scalar)?(?:_with)?\b|\bquery(?:_as|_scalar)\s*::\s*<")
SQL_ALLOWED = re.compile(r"(^|/)store(\.rs|/)|^identity/|^platform/signing\.rs$|^app/")


def module_of(path: Path) -> list[str]:
    rel = path.relative_to(SRC).with_suffix("")
    parts = list(rel.parts)
    if parts[-1] in ("mod", "lib", "main"):
        parts = parts[:-1]
    return parts


def strip(text: str) -> str:
    """The code without comments, string literals and char literals (kept as blanks, so line
    numbers stay)."""
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        if text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            out.append("\n" * text.count("\n", i, j))
            i = j
            continue
        raw = re.match(r'b?r(#*)"', text[i:])
        if raw and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            end = '"' + raw.group(1)
            j = text.find(end, i + raw.end())
            j = n if j < 0 else j + len(end)
            out.append('""' + "\n" * text.count("\n", i, j))
            i = j
            continue
        if c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append('""' + "\n" * text.count("\n", i, j))
            i = j + 1
            continue
        if c == "'":
            char = re.match(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'", text[i:])
            if char:
                out.append("' '")
                i += char.end()
                continue
        out.append(c)
        i += 1
    return "".join(out)


def expand_use(tree: str) -> list[str]:
    """`a::{b, c::{d, e}}` -> [`a::b`, `a::c::d`, `a::c::e`]."""
    tree = re.sub(r"\s+", "", tree)
    brace = tree.find("{")
    if brace < 0:
        return [re.sub(r"\bas\w+$", "", tree)]
    prefix, inner = tree[:brace], tree[brace + 1 : tree.rfind("}")]
    items, depth, start = [], 0, 0
    for k, ch in enumerate(inner):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        elif ch == "," and depth == 0:
            items.append(inner[start:k])
            start = k + 1
    items.append(inner[start:])
    out = []
    for item in filter(None, items):
        for sub in expand_use(item):
            out.append(prefix + sub if sub != "self" else prefix.rstrip(":"))
    return out


def inline_modules(code: str) -> list[tuple[int, int, str]]:
    """(start, end, name) of every `mod name { ... }` written inside the file."""
    out = []
    for m in re.finditer(r"\bmod\s+(\w+)\s*\{", code):
        depth, j = 0, m.end() - 1
        while j < len(code):
            if code[j] == "{":
                depth += 1
            elif code[j] == "}":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        out.append((m.start(), j, m.group(1)))
    return out


def paths_in(code: str, here: list[str]) -> list[tuple[int, list[str]]]:
    """Every crate path the code names, made absolute, with its line."""
    found: list[tuple[int, list[str]]] = []
    inline = inline_modules(code)

    def module_at(pos: int) -> list[str]:
        return here + [name for start, end, name in inline if start < pos < end]

    def absolute(path: str, pos: int) -> list[str] | None:
        segs = [s for s in path.split("::") if s]
        if not segs:
            return None
        if segs[0] == "crate":
            return segs[1:]
        if segs[0] in ("super", "self"):
            base = module_at(pos)
            while segs and segs[0] in ("super", "self"):
                if segs.pop(0) == "super":
                    base = base[:-1]
            return base + segs
        return None

    for m in re.finditer(r"\buse\s+((?:crate|super|self)::[^;]*);", code):
        line = code.count("\n", 0, m.start()) + 1
        for p in expand_use(m.group(1)):
            a = absolute(p, m.start())
            if a:
                found.append((line, a))
    # Blanked rather than removed, so that positions stay those of `code`.
    without_uses = re.sub(r"\buse\s+[^;]*;", lambda m: re.sub(r"[^\n]", " ", m.group(0)), code)
    for m in re.finditer(r"\b(crate|super)((?:::[A-Za-z_][A-Za-z0-9_]*)+)", without_uses):
        line = without_uses.count("\n", 0, m.start()) + 1
        a = absolute(m.group(1) + m.group(2), m.start())
        if a:
            found.append((line, a))
    return found


def layer(mod: list[str]) -> str:
    if not mod:
        return "root"
    if not ((SRC / f"{mod[0]}.rs").exists() or (SRC / mod[0]).is_dir()):
        return "root"  # an item of lib.rs, such as MIGRATOR
    if mod[0] == "features" and len(mod) > 1:
        return "features"
    return mod[0]


def is_submodule(feature: str, seg: str) -> bool:
    base = SRC / "features" / feature
    return (base / f"{seg}.rs").exists() or (base / seg).is_dir()


def check_edge(src: list[str], dst: list[str]) -> str | None:
    s, d = layer(src), layer(dst)
    if s in LEGACY or (s == "root" and not src):
        return None
    if d == "app" and s != "app":
        return "nothing imports app"
    if s == "app":
        return None
    if d in LEGACY:
        # Allowed while the module waits to be moved; LEGACY is empty once the move is done.
        return None
    if s == "platform":
        return None if d == "platform" else "platform imports only platform"
    if s == "identity":
        return None if d in ("platform", "identity", "state") else "identity imports platform and state only"
    if s == "state":
        allowed = ("platform", "identity", "features", "state", "root")
        return None if d in allowed else "state imports no app"
    if s == "features":
        if d in ("platform", "identity", "state"):
            return None
        if d == "root":
            return None
        if d != "features":
            return f"a feature may not use {dst[0]}"
        if len(src) < 2 or len(dst) < 2:
            return None
        mine, theirs = src[1], dst[1]
        if mine == theirs:
            return None
        if theirs not in EDGES.get(mine, set()):
            return f"no edge {mine} -> {theirs} in the table"
        if len(dst) > 2 and is_submodule(theirs, dst[2]):
            return f"{mine} reaches into {theirs}::{dst[2]}; use the facade (features::{theirs})"
        return None
    return None


FN = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)", re.M)


def functions(code: str) -> list[tuple[str, int, int]]:
    """(name, first line, line count) of every function with a body."""
    out = []
    for m in FN.finditer(code):
        start = m.end()
        open_at = code.find("{", start)
        semi = code.find(";", start)
        if open_at < 0 or (0 <= semi < open_at):
            continue
        depth, j = 0, open_at
        while j < len(code):
            if code[j] == "{":
                depth += 1
            elif code[j] == "}":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        first = code.count("\n", 0, m.start()) + 1
        last = code.count("\n", 0, j) + 1
        out.append((m.group(2), first, last - first + 1))
    return out


def body_lines(code: str) -> tuple[int, int | None]:
    """Lines of the file, and the line its `#[cfg(test)] mod tests` starts (if any)."""
    lines = code.count("\n") + 1
    m = re.search(r"^#\[cfg\(test\)\]\s*\n\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+", code, re.M)
    return lines, (code.count("\n", 0, m.start()) + 1 if m else None)


def main() -> int:
    report = "--report" in sys.argv
    errors: list[str] = []
    notes: list[str] = []
    for path in sorted(SRC.rglob("*.rs")):
        rel = path.relative_to(SRC).as_posix()
        here = module_of(path)
        code = strip(path.read_text(encoding="utf-8"))
        src_layer = layer(here)
        for line, dst in paths_in(code, here):
            why = check_edge(here, dst)
            if why:
                errors.append(f"{rel}:{line}: crate::{'::'.join(dst)}: {why}")
        if src_layer not in LEGACY and not SQL_ALLOWED.search(rel):
            for m in SQL.finditer(code):
                line = code.count("\n", 0, m.start()) + 1
                errors.append(f"{rel}:{line}: SQL outside a store file")
        if src_layer in LEGACY:
            continue
        if rel.endswith("/tests.rs") or "/tests/" in rel:
            continue
        lines, tests_at = body_lines(code)
        size = (tests_at - 1) if tests_at else lines
        if CHECK_FILE_SIZES and size > FILE_LIMIT and rel not in FILE_EXCEPTIONS:
            errors.append(f"{rel}: {size} lines without its tests (limit {FILE_LIMIT})")
        elif size > FILE_TARGET and report:
            notes.append(f"{rel}: {size} lines (target {FILE_TARGET})")
        store = bool(re.search(r"(^|/)store(\.rs|/)", rel))
        for name, first, count in functions(code):
            if tests_at and first >= tests_at:
                continue
            if (
                CHECK_FUNCTION_SIZES
                and count > FUNCTION_LIMIT
                and not store
                and (rel, name) not in FUNCTION_EXCEPTIONS
            ):
                errors.append(f"{rel}:{first}: fn {name} is {count} lines (limit {FUNCTION_LIMIT})")
            elif count > FUNCTION_LIMIT and report:
                notes.append(f"{rel}:{first}: fn {name} is {count} lines (allowed)")
    for note in notes:
        print(f"note: {note}")
    for error in errors:
        print(error)
    if errors:
        print(f"{len(errors)} layer rule(s) broken")
        return 1
    print("layers OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
