# Lestrade

A read-only, stateless scanner for inline review tags.

You leave tags in comments — a question here, an instruction there, a changelog note
above a class. Lestrade walks the tree, resolves whatever context you attached to each
tag, and prints the result as a compact list. The agent that reads it gets the exact
question, the exact lines it needs, and no reason to open anything else.

It never writes, never caches, and produces byte-identical output for an unchanged
tree.

```
1: Question [src/audio/chunker.rs : line 88]: Why does the valley slice start at the
envelope minimum instead of the crossfade centre?

  [local:12] (src/audio/chunker.rs : lines 89-100)
     89 |     let floor = env.iter().cloned().fold(f32::MAX, f32::min);
     ...

--------------------------------------------------------------------------------

1: Instruction [src/daemon.rs : line 41]: Replace the manual queue drain with a
bounded channel and delete the spin loop.
```

---

## Why

Agents burn their context window reading files to find the one thing you cared about.
A tag is cheaper than a description and more precise than a prompt: it sits on the line
it refers to, carries only the evidence you chose, and disappears the moment it is
handled.

## Install

```bash
cargo build --release
install -m 755 target/release/lestrade ~/.local/bin/lestrade
```

Requires Rust 2021. No runtime dependencies.

## Quick start

```bash
lestrade                      # everything under the current directory
lestrade src/                 # one subdirectory
lestrade src/daemon.rs        # one file, bypassing every filter
lestrade -q "q"               # questions only
lestrade -q "q:1+3"           # questions 1 and 3
lestrade --compact            # table of contents, no code blocks
lestrade --json               # machine-readable
```

Exit status: `0` items found, `1` scanned clean, `2` usage or IO error.

---

## Writing tags

A tag is a normal comment that begins with `<name>`. The comment marker is determined
by the file extension (`#`, `//`, `--`, `<!--`, `/*`); files with unknown extensions
are still scanned, but the text before `<` must be punctuation only, so `Vec<T>` and
`"<q>"` never match by accident.

### Kinds

| Tag | Alias | Meaning |
| --- | --- | --- |
| `<question>` | `<q>` | A question to answer. Read-only. |
| `<instruction>` | `<i>` | A directive to execute. |
| `<changelog>` | `<cl>` | A note that belongs in `CHANGELOG.md`. |

### Scope

| Form | What it attaches |
| --- | --- |
| `<q>` | An implicit window of `--ctx` lines above and below (default 15) |
| `<q:8>` | The next 8 lines after the comment block |
| `<q:c12>` | Chunk `c12`, plus the implicit window |
| `<q:8:c12>` | The next 8 lines, plus chunk `c12` |
| `<i:c12>` | Chunk `c12`, plus the implicit window |
| `<c12:5>` | Defines chunk `c12` as the next 5 lines |

Every item tag without `:N` gets the implicit window, including chunk-only
references. Windows are clamped at both ends of the file, so short files and tags on
line 1 cannot overflow.

### Folding

A tag body is the rest of its line plus every following line of the same comment
block, until a blank comment line or another tag appears.

```rust
// <instruction:4> Replace the manual drain with a bounded channel.
// Keep the existing error type; only the loop changes.
let mut drained = Vec::new();
```

The body becomes one sentence and `:4` starts on the line *after* the comment block,
not after the first tag line.

### Chunks

A chunk is a named span that any tag in the workspace can reference. Definitions are
global, so a chunk in one file can feed a question in another.

```rust
// <c12:5>
fn fetch_profile(user_id: &str) -> Profile {
    ...
}

// <question:2:c12> Will this panic for a user that was never written?
gateway.dispatch("admin_01", payload);
```

`<q:2:c12>` resolves to the two lines below the question plus the five lines of
`c12`, in `(path, line)` order.

### Rules of thumb

- Write the tag on the line the question is about, not at the top of the file.
- Prefer a chunk over a long `:N`; chunks survive edits above them.
- Do not add tags the agent is expected to write. Tags are authored by a human and
  deleted by the agent once handled.

---

## Query language

```
query   := clause (',' clause)*
clause  := type (':' ids)?
type    := q | question | i | instruction | cl | changelog | c | chunk
ids     := id_expr ('+' id_expr)*
id_expr := N | N-M | cID
```

- A clause with no ids selects every item of that type.
- Ordinals are 1-based, assigned per kind, in `(path, line)` order, and depend only on
  the tree contents. Every entry prints its ordinal, which is the id you pass back to
  `-q`.
- `c` selects chunk bodies instead of items. `c:44` and `c:c44` are the same.
- `-q` may be repeated; the clauses union.

```bash
lestrade -q "i, cl"                 # instructions and changelogs
lestrade -q "q:2-5"                 # questions 2 through 5
lestrade -q "q:1, c:12" --ctx 30    # one question plus a chunk, wider window
lestrade -q "c:44"                  # every definition of chunk c44
```

Unknown query types exit with status 2 and list the accepted ones.

---

## Output

One entry per tag, in `(path, line)` order, separated by a blank line, a dashed rule,
and a blank line:

```
1: Question [src/daemon.rs : line 41]: Why is the queue drained here?

  [local:4] (src/daemon.rs : lines 42-45)
     42 |     while let Some(item) = queue.pop() {
     ...
```

Format:

- `ID: Kind [path : line N]: body` — `ID` is the per-kind query ordinal, so the line
  tells you exactly how to fetch it again (`-q "q:1"`, `-q "i:2"`, `-q "cl:1"`).
  The body is folded onto one line.
- `[label] (path : lines A-B)` — `local:N`, `implicit:above`, `implicit:below`, or
  `<cID>:<len>`.
- Line numbers are zero-padded to the width of the block, minimum two digits.
- `--compact` prints the entry lines only.

---

## Options

| Flag | Meaning |
| --- | --- |
| `-q, --query <QUERY>` | Filter results; repeatable |
| `--ctx <N>` | Implicit context lines above and below a tag without `:N` (default 15) |
| `--compact` | Entry lines only, no code blocks |
| `--json` | Emit the resolved index as JSON |
| `--no-ignore` | Ignore `.gitignore` rules |
| `--max-size <SIZE>` | Per-file byte cap, `K`/`M`/`G` suffixes, `0` for unlimited (default `512K`) |
| `--git-global` | Also honour the global git ignore file |
| `--git-exclude` | Also honour `.git/info/exclude` |
| `--stats` | Scan statistics on stderr |
| `--describe` | Machine-readable manifest as JSON |
| `-V, --version` | Print version |
| `-h, --help [TOPIC]` | Overview, or one topic |

Help topics: `lestrade help tags`, `help query`, `help output`, `help gates`, `help all`.

---

## What gets scanned

Cheapest checks first, short-circuiting:

1. An explicit file target bypasses everything after this step.
2. CLI overrides (`--no-ignore`, `--max-size`).
3. Directory prune: `.git .hg .svn node_modules __pycache__ target dist build .venv
   venv .next .cache vendor`, plus hidden directories.
4. `.gitignore` stack, including nested rules and negations. Global git ignore and
   `.git/info/exclude` are opt-in because they differ per machine.
5. Symlinks are never followed.
6. Size cap, 512K by default.
7. Binary check: a NUL byte in the first 1024 bytes.
8. Sentinel: a file with no `<` byte anywhere is dropped without parsing.
9. Parser: comment prefix, tag grammar, block folding.

There is no extension allowlist. Any text file that survives the gates is parsed; the
extension only chooses the comment token.

---

## Determinism

The reason this is a CLI and not a daemon:

- Results are ordered by raw path bytes, then line. No `readdir` order leaks through.
- Ordinals are assigned after sorting, per kind.
- No timestamps, durations, absolute paths, or hostnames on stdout.
- No locale-dependent sorting or case folding.
- `CRLF` is normalized; invalid UTF-8 decodes to `U+FFFD` instead of skipping the file.

Two runs over the same tree produce identical bytes, on any machine.

---

## Notes

- Lestrade is read-only. It has no `--fix`, no state file, and no background watcher.
- Removing a tag is the acknowledgement. The agent deletes the comment with its own
  edit tools; the next scan simply does not see it.
- `docs/requirement.md` holds the original specification, including the nine-gate
  design and the worked example this implementation is tested against.
- `docs/trashplan.md` is an early design scratchpad and is out of date.

## License

GPL-3.0-only. See `LICENSE`.
