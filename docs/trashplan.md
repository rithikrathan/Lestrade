
DO NOT GIVE A FUCK ABOUT THIS SHIT, THIS IS DUMB AND NOT THW THING I WANT



# Lestrade — Inline Review Tag Indexer (working plan)

Status: draft / trash plan. Not final. Project directory: `/mnt/sda4/projects/Lestrade`.

## What this is

An MCP server that turns inline review tags in a codebase into a queryable index, so an
agent can answer "what's left to review?" without reading files. Scanner in, tool calls out.

The tag convention is already in use in the user's environment:

- `// <i> or <instruction> ...` — explicit directive. Execute it, then delete the tagged comment.
- `// <question> ...` — a question to answer during review.
- `// <question:N> ...` — same, using the next N lines as context.
- `// <question:N:cID> ...` — next N lines plus every span marked by `<cID:M>` anywhere.
- `// <cID:N>` — a named context chunk (e.g. `<c69:15>`), N lines of evidence.
- `// <changelog> ...` — the note must be logged in `CHANGELOG.md`, then the comment removed.

Existing MCPs in this workspace (`voicy-tts-mcp`, `edge-tts-mcp`) are hand-rolled Rust
stdio servers with newline-delimited JSON-RPC, no SDK. This one should match that style.

**Working name: `tagscan-mcp`** (binary `tagscan`).

## 1. Data model

```rust
enum Kind { Instruction, Question, Changelog, Chunk, Unknown }

struct Tag {
    id:       String,          // stable, content-derived
    kind:     Kind,
    file:     PathBuf,         // relative to root
    line:     u32,             // 1-based
    body:     String,          // text after the tag on that line
    scope:    Option<u32>,     // N from :N
    chunk_id: Option<String>,  // cID from :cID
    context:  Vec<CtxLine>,    // resolved after the full scan
}

struct CtxLine { file: PathBuf, line: u32, text: String }
```

ID rule: `q_<first 6 hex of sha256(relative_path + body)>`. Line number is excluded, so
IDs survive code shifting above the tag. `file:line` is accepted as an alias anywhere an
ID is accepted.

## 2. Parsing

One compiled regex, applied only to lines containing `<` (kills ~99% of lines cheaply):

```
<(instruction|question|changelog|q|c[0-9]+)(?::([0-9]+))?(?::(c[0-9]+))?>
```

Decisions that matter:

- **Mask inline code spans before matching.** Anything inside backticks is skipped, so
  docs that *document* the tags don't match themselves. This is the single biggest trap
  in the whole design.
- `:N` takes the next N lines as context.
- `:N:cID` takes the next N lines **plus** every span defined by `<cID:M>` anywhere in
  the tree.
- `<cID:M>` is a pure context marker. It never appears in the question list; it only
  contributes text to `tags_get` output.
- `<changelog>` takes no scope; the body is the note.
- Unknown tag-shaped tokens (`<todo:3>`) land in an `unknown` bucket and surface in
  `tags_stats` — free typo detection.
- CRLF trimmed, `N` clamped to EOF, non-UTF8 files skipped and counted.

## 3. Scan pipeline

Two phases, because chunk resolution needs the whole tree first.

1. **Walk + collect.** `ignore::WalkBuilder` — honors `.gitignore`, `.git/info/exclude`,
   the global gitignore, hidden files, and binary detection; no symlink following. Plus
   `max_file_bytes` (default 1 MiB) and a `.tagscan.toml` with `ignore` / `extra_ignore`.
2. **Resolve in memory.** Context spans are stored as text during phase 1, so no re-read.
   Overlapping ranges are deduped, sorted by `(path, line)`, and capped at
   `max_context_lines` (default 200) with a `... truncated, N more` line.

No database. The index lives in a process-level `HashMap<PathBuf, Index>` keyed by root,
with `scanned_at`. Auto-rescan when older than `ttl_secs` (default 5s) or on explicit
`tags_index { refresh: true }`. Multiple roots work for free.

## 4. Tool surface

Cheap and scoped. `tags_list` returns previews only; `tags_get` is the only call that
moves real text.

| Tool | Returns |
| --- | --- |
| `tags_index { root?, refresh? }` | root, files scanned, per-kind counts, elapsed ms |
| `tags_list { kind, file?, limit?, offset? }` | `id  path:line  preview(100)`, one line each |
| `tags_get { id }` | **line 1 = question verbatim**, then resolved context |
| `tags_chunks { cID? }` | aggregated chunk bodies; omit cID to get all |
| `tags_stats {}` | counts by kind and file, unknown tags listed |
| `tags_search { query, kind? }` | substring over bodies (escape hatch) |

`tags_get` output contract — first line is the question with nothing in front of it
(no header, no ID, no markdown), then the resolved context:

```
daemon.rs:41: fn main() {
daemon.rs:42:     let k = ...
src/audio/chunker.rs:88: pub fn slice(...) {
```

Context lines are `path:line: text` so the agent jumps straight there without opening
anything. An optional trailing `-- meta: id q_7f3a1c, scope 2 + chunk c69 (15 lines)`
appears only with `verbose: true`.

Agents are stateless, so **v1 has no state tracking**: the tag disappearing from disk
after the edit is the resolution signal. If resume-across-restarts is ever wanted, use a
small JSON sidecar in `$XDG_RUNTIME_DIR/tagscan/` keyed by root hash — the same pattern
voicy uses for target slots — not SQLite.

## 5. Agent etiquette lives in the tool descriptions

Same trick `edge-tts-mcp` uses: the `initialize` response carries an `instructions`
string, and tool descriptions state the workflow.

> Call `tags_list` first. Then `tags_get` with one ID. Do not open the file to read the
> question; the context is already resolved. Only read the file to fix it.

Without this a model will list tags and then go read the whole repo anyway, which
defeats the point.

## 6. Layout and stack

```
tagscan-mcp/
  Cargo.toml
  src/main.rs     stdio JSON-RPC + tools
  src/scan.rs     walk + parse (phase 1)
  src/index.rs    in-memory index, resolution, ids
  src/model.rs    Tag / Kind / CtxLine
  src/config.rs   .tagscan.toml
  src/render.rs   compact formatting + budgets
```

Deps: `serde`, `serde_json`, `regex`, `ignore`, `toml`, `once_cell`, `sha2`.
Deliberately no `tokio` — the existing voicy server is blocking stdio and that is
sufficient; async adds startup cost for nothing.

## 7. Things that will bite

- **Self-matching rules files** — mitigated by code-span masking, but `extra_ignore` must
  exist as a real escape hatch.
- **Fixtures and test data** containing tags — same bucket, same fix.
- **Duplicate `cID` across unrelated files** — that is the feature, but warn at index
  time if a `cID` is defined twice within one file.
- **Questions whose scope swallows another tag** — scope wins; the nested tag still
  appears in the list independently.
- **Minified one-line files** — `N` lines could be a megabyte. The char budget
  (`max_chars`, default 4000) truncates before it reaches the agent.

## 8. Milestones

1. Walker + parser + `tags_index` / `tags_list` / `tags_get` for questions only, over stdio.
2. Instructions, changelogs, chunk resolution, budgets.
3. `.tagscan.toml`, TTL refresh, stats/unknown, fixture-based tests.
4. Polish: tool descriptions, README, wire into MCP config.

## 9. Open decisions

1. **Name** — `tagscan` ok, or something closer to `review-tags`?
2. **Scope** — scan everything gitignore-aware, or tracked files only (`git ls-files`)?
   Tracked-only is safer in repos full of `node_modules`, but breaks outside git.
3. **TTL** — 5s, or fully manual refresh (no surprise rescans mid-review)?
4. **`<instruction>` output** — same as questions (verbatim line 1 + context), or a flat
   list since they self-execute?
