These tags will be left in the codebase for the agent to look at and perform accordingly, 
These are instructions or tags of a type of interaction with the agent, where the scope of each
tag is well defined and the response for that tag is strictly be within that scope
these tags can have long or short versions,

a Tag is just a comment, meaning its range is defined by the continuous lines in which the tag starts 
to the non newline comment chunk, for example with instruction tag 

Types:
- `<i> or <instruction> ...` — explicit directive. Execute it, then mark the status as seen
    - prompts given to the agent to perform a task
    - can have context chunks attached
- `<q> or <question> ...` — a question to answer during review.
    - can have context chunks attached and the action is strictly read only
- `<question:N> ...` — same, using the next N lines as context.
- `<question:N:cID> ...` — next N lines plus every span marked by `<cID:M>` anywhere.
- `<cID:N>` — a named context chunk (e.g. `<c69:15>`), N lines of evidence.
- `<cl> or <changelog> ...` — the note must be logged in `CHANGELOG.md`, then the comment removed.
    - can have context chunks attached and the writing is restricted to strictly changelog file

``` 
# <instruction> a;lkdsjfa;sdklfjas;lfkjsad;flkjsadf ─┐
# a;lkfj;asdfkj;asdf                                 │
# ;lakdsjf;asdkljf                                   ├─► these are the valid part
# ;asdkjfa;                                          │
                                                    ─┘
# ;askjdfa;sdlfj => this comment or any other lines of comment are excluded
```


``` 
    this text is excluded as           valid pat and only the question start is included not the tag itself 
    its nor a comment
┌────────────────────┐                ┌─────────────────────────────────┬
▼                    │                │                                 │
fn findDihLength() {} # <instruction> a;lkdsjfa;sdklfjas;lfkjsad;flkjsadf ─┐
# a;lkfj;asdfkj;asdf                                                       │
# ;lakdsjf;asdkljf                                                         ├─► these are the valid part
# ;asdkjfa;                                                                │
                                                                          ─┘
# ;askjdfa;sdlfj => this comment or any other lines of comment are excluded
```


# Example useage:
**`main.py`**

```python
import time
from utils import fetch_user_profile, sanitize_payload, calculate_retry_backoff

# <cl> Added exponential backoff support to API gateway initialization
class APIGateway:
    def __init__(self, endpoint: str, max_retries: int = 3):
        self.endpoint = endpoint
        self.max_retries = max_retries
        self._session_active = False

    # <q> Does _session_active need a thread lock if multiple workers call connect() concurrently?
    def connect(self):
        if not self._session_active:
            self._session_active = True

    # <question:4> Why are we silently swallowing the ConnectionError here instead of raising a custom GatewayException?
    def dispatch(self, user_id: str, raw_data: dict):
        try:
            clean_data = sanitize_payload(raw_data)
            return self._send(user_id, clean_data)
        except ConnectionError:
            return None

    # <c12:4>
    def _send(self, user_id: str, payload: dict):
        profile = fetch_user_profile(user_id)
        if not profile.get("is_active"):
            raise PermissionError("Inactive user")
        return {"status": 200, "target": self.endpoint, "data": payload}

# <i> Implement a rate_limiter decorator that caps requests to 100 per minute per user_id,
# using a sliding window stored in memory, and apply it to APIGateway.dispatch.
def placeholder_rate_limiter():
    pass

# <i:c44> Refactor the retry loop below into a standalone helper method on APIGateway
# and wire it up to use calculate_retry_backoff from utils.py.
def sync_batch_records(gateway: APIGateway, records: list):
    # <c44:5>
    for rec in records:
        attempts = 0
        while attempts < gateway.max_retries:
            res = gateway.dispatch(rec["uid"], rec["body"])
            if res:
                break
            attempts += 1

    # <question:2:c12> Looking at this dispatch call and the _send implementation, will a PermissionError crash the entire batch?
    gateway.dispatch("admin_01", {"action": "flush"})

```

---

**`utils.py`**

```python
import re
import math

# <changelog> Deprecated legacy MD5 hashing in favor of SHA-256 for payload signatures
def sanitize_payload(data: dict) -> dict:
    # <c44:4>
    cleaned = {}
    for k, v in data.items():
        if isinstance(v, str):
            cleaned[k] = re.sub(r"[<>]", "", v).strip()
        else:
            cleaned[k] = v
    return cleaned

# <c12:5>
def fetch_user_profile(user_id: str) -> dict:
    # Simulated DB lookup
    if not user_id.startswith("usr_") and not user_id.startswith("admin_"):
        return {"id": user_id, "is_active": False}
    return {"id": user_id, "is_active": True, "tier": "pro"}

# <c44:3>
def calculate_retry_backoff(attempt: int, base_delay: float = 0.5) -> float:
    return min(base_delay * math.pow(2, attempt), 30.0)

# <c12:3>
def audit_log_event(event_type: str, user_id: str):
    # Stub for external telemetry
    print(f"[AUDIT] {event_type} -> {user_id}")

```
and the expected output on the stdout will be for this:
```
================================================================================
QUESTIONS
================================================================================

1. [main.py : line 11]
Does _session_active need a thread lock if multiple workers call connect() concurrently?

  [implicit:above] (main.py : lines 1-10)
     01 | import time
     02 | from utils import fetch_user_profile, sanitize_payload, calculate_retry_backoff
     03 | 
     04 | # <cl> Added exponential backoff support to API gateway initialization
     05 | class APIGateway:
     06 |     def __init__(self, endpoint: str, max_retries: int = 3):
     07 |         self.endpoint = endpoint
     08 |         self.max_retries = max_retries
     09 |         self._session_active = False
     10 | 

  [implicit:below] (main.py : lines 12-21)
     12 |     def connect(self):
     13 |         if not self._session_active:
     14 |             self._session_active = True
     15 | 
     16 |     # <question:4> Why are we silently swallowing the ConnectionError here instead of raising a custom GatewayException?
     17 |     def dispatch(self, user_id: str, raw_data: dict):
     18 |         try:
     19 |             clean_data = sanitize_payload(raw_data)
     20 |             return self._send(user_id, clean_data)
     21 |         except ConnectionError:

--------------------------------------------------------------------------------

2. [main.py : line 16]
Why are we silently swallowing the ConnectionError here instead of raising a custom GatewayException?

  [local:4] (main.py : lines 17-20)
     17 |     def dispatch(self, user_id: str, raw_data: dict):
     18 |         try:
     19 |             clean_data = sanitize_payload(raw_data)
     20 |             return self._send(user_id, clean_data)

--------------------------------------------------------------------------------

3. [main.py : line 48]
Looking at this dispatch call and the _send implementation, will a PermissionError crash the entire batch?

  [local:2] (main.py : lines 49-49)
     49 |     gateway.dispatch("admin_01", {"action": "flush"})

  [c12:4] (main.py : lines 25-28)
     25 |     def _send(self, user_id: str, payload: dict):
     26 |         profile = fetch_user_profile(user_id)
     27 |         if not profile.get("is_active"):
     28 |             raise PermissionError("Inactive user")

  [c12:5] (utils.py : lines 16-20)
     16 | def fetch_user_profile(user_id: str) -> dict:
     17 |     # Simulated DB lookup
     18 |     if not user_id.startswith("usr_") and not user_id.startswith("admin_"):
     19 |         return {"id": user_id, "is_active": False}
     20 |     return {"id": user_id, "is_active": True, "tier": "pro"}

  [c12:3] (utils.py : lines 27-29)
     27 | def audit_log_event(event_type: str, user_id: str):
     28 |     # Stub for external telemetry
     29 |     print(f"[AUDIT] {event_type} -> {user_id}")


================================================================================
INSTRUCTIONS
================================================================================

1. [main.py : line 29]
Implement a rate_limiter decorator that caps requests to 100 per minute per user_id,
using a sliding window stored in memory, and apply it to APIGateway.dispatch.

--------------------------------------------------------------------------------

2. [main.py : line 34]
Refactor the retry loop below into a standalone helper method on APIGateway
and wire it up to use calculate_retry_backoff from utils.py.

  [c44:5] (main.py : lines 38-42)
     38 |     for rec in records:
     39 |         attempts = 0
     40 |         while attempts < gateway.max_retries:
     41 |             res = gateway.dispatch(rec["uid"], rec["body"])
     42 |             if res:

  [c44:4] (utils.py : lines 7-10)
     07 |     cleaned = {}
     08 |     for k, v in data.items():
     09 |         if isinstance(v, str):
     10 |             cleaned[k] = re.sub(r"[<>]", "", v).strip()

  [c44:3] (utils.py : lines 23-25)
     23 | def calculate_retry_backoff(attempt: int, base_delay: float = 0.5) -> float:
     24 |     return min(base_delay * math.pow(2, attempt), 30.0)


================================================================================
CHANGELOGS
================================================================================

1. [main.py : line 4]
Added exponential backoff support to API gateway initialization

2. [utils.py : line 4]
Deprecated legacy MD5 hashing in favor of SHA-256 for payload signatures

```

Here is the stripped-down, stateless CLI specification. Every invocation scans the target live, builds the index in memory, resolves the query, and prints to stdout—zero state files, zero `seen` tracking, zero mutations.

### 1. Command Structure

```text
lestrade [TARGET] [-q "<QUERY>"] [--ctx <N>] [--compact] [--json]

```

* **`[TARGET]`** *(optional, defaults to `.`)*: File path (`main.py`), directory (`src/`), or project root.
* **`-q "<QUERY>"`** *(optional, omit to dump everything)*: Runs a live scan and filters the in-memory index by the query string.
* **`--ctx <N>`** *(optional, default `10`)*: Sets the above/below line count for implicit `<q>` tags.
* **`--compact`**: Prints headers and prompts only, omitting code chunks.
* **`--json`**: Outputs the in-memory index as raw JSON instead of formatted text.

---

### 2. Query Language (EBNF)

```ebnf
query    ::= clause ( "," clause )*
clause   ::= type ( ":" ids )?
type     ::= "q" | "question"
           | "i" | "instruction"
           | "cl" | "changelog"
           | "c" | "chunk"
ids      ::= id_expr ( "+" id_expr )*
id_expr  ::= range
           | id
range    ::= NUMBER "-" NUMBER        
id       ::= NUMBER                   
           | CHUNK_ID                 
```

---

### 3. Usage Examples

```bash
# Dump everything across the current directory 
lestrade

# Dump everything in a single file or subdir
lestrade main.py
lestrade src/api/

# Filter by type only
lestrade -q "q"
lestrade -q "i, cl"

# Filter by specific 1-based IDs from the scan
lestrade main.py -q "q:1+3, i:2"

# Pull all chunks matching a specific chunk ID across the codebase
lestrade -q "c:44"

# Combine types, IDs, and chunks with a custom implicit context window
lestrade src/ -q "q:1, c:12" --ctx 15

# Fast table-of-contents scan (no code chunks printed)
lestrade --compact

```



The 9-gate pipeline is designed around a simple systems principle: **order checks from cheapest (zero I/O, pure string/memory operations) to most expensive (syscalls, file reads, regex parsing)**. By short-circuiting early, the crawler avoids wasting CPU cycles or disk reads on files that cannot contain valid `dihh` tags.

---

### 1. Explicit Target Override (CLI Argument)

* **Mechanism:** Before starting a directory walk, check if `TARGET` resolves to an existing single file (`os.path.isfile(target)` or `Path.is_file()`).
* **Behavior:** If `TARGET` is a single file (e.g., `dihh debug.log -q "q"` or `dihh data.json`), the crawler skips Gates 2 through 7 completely and feeds that file directly into Gate 8 (the binary and byte-level scan).
* **Why:** Automated filters exist to keep recursive scans fast and clean. When a human explicitly points the tool at a specific file, user intent overrides heuristics—even if the file is 2 MB, gitignored, or has a `.log` extension.

---

### 2. CLI Escape Flags (`--no-ignore`, `--max-size`)

* **Mechanism:** Runtime boolean and integer overrides parsed from the CLI arguments before traversal starts.
* **Behavior:**
* `--no-ignore`: Disables Gate 4 (`.gitignore` matching) and Gate 6 (the extension allowlist), allowing recursive scans across ignored directories or non-standard file extensions.
* `--max-size <BYTES>`: Replaces the default `512 KB` threshold in Gate 7 (e.g., `--max-size 5M` or `--max-size 0` for unlimited).


* **Why:** Prevents the tool from becoming a black box when debugging unusual repositories (such as monorepos where generated source files are gitignored).

---

### 3. Hardcoded Directory Prune Set

* **Mechanism:** A constant hash set (`frozenset` in Python, `HashSet` in Rust) checked against every directory entry name (`entry.name`) during `scandir` iteration, **before** descending into that directory.
* **Target Directories:** `.git`, `.hg`, `.svn`, `node_modules`, `__pycache__`, `target`, `dist`, `build`, `.venv`, `venv`, `.next`, `.cache`, `vendor`, plus any directory name starting with `.` (unless that hidden directory was explicitly passed as `TARGET`).
* **Why:**
* `node_modules` or `.git` can easily contain 50,000+ files. Pruning at the directory entry level means the OS never executes `readdir` on those subtrees.
* Checking a hardcoded hash set takes $O(1)$ time (~50 nanoseconds) and avoids running glob/regex matching against `.gitignore` rules for directories that are almost never valid scan targets.



---

### 4. Nested `.gitignore` Evaluation

* **Mechanism:** As the crawler descends into a directory, it checks for a `.gitignore` file in that directory. If found, it compiles those rules and pushes them onto a **scoped rule stack** that applies to the current directory and all its descendants, popping the rules when exiting that subtree.
* **Behavior:**
* Evaluates both directory paths (trailing `/`, e.g., `coverage/`) and file paths (`*.generated.ts`).
* Supports negation patterns (`!important.py`) within the same `.gitignore` scope, matching standard Git resolution semantics.
* Also checks for a global git ignore (`~/.config/git/ignore`) if configured in the environment.


* **Why:** In real codebases, build outputs, virtual environments, fixture dumps, and vendored code are already documented in `.gitignore`. Reusing `.gitignore` eliminates configuration overhead while keeping scans aligned with what the developer considers actual source code.

---

### 5. Symlink Guard

* **Mechanism:** Checks `entry.is_symlink()` during directory iteration with `follow_symlinks=False`.
* **Behavior:** Directory symlinks are skipped immediately without calling `stat()` on the link target. File symlinks can either be skipped or resolved with a visited-inode `(st_dev, st_ino)` set.
* **Why:** Prevents infinite directory recursion cycles (e.g., `ln -s .. loop`) and stops the crawler from accidentally traversing outside the repository boundary into system folders or shared network mounts.

---

### 6. File Extension Gate (Comment-Capable Allowlist)

* **Mechanism:** Extracts the lowercase suffix from `entry.name` in memory (`rsplit('.', 1)`) and looks it up in a static dictionary mapping file extensions to their line-comment syntax:
```text
.py, .sh, .rb, .yaml, .toml, .r  ──► "#"
.rs, .go, .js, .ts, .tsx, .jsx,
.c, .cpp, .h, .java, .kt, .swift ──► "//"
.sql, .lua, .hs                  ──► "--"
.html, .xml, .md                 ──► "<!--"
.css, .scss                      ──► "/*"

```


* **Behavior:** Any file whose extension is not in this map (`.json`, `.log`, `.lock`, `.csv`, `.png`, `.wasm`, `.pdf`) is rejected immediately before calling `stat()` or `open()`.
* **Why:**
* `dihh` tags only exist inside comments. Data formats like JSON have no comment syntax, and binary formats cannot hold text comments.
* Doing a pure string lookup before `stat()` avoids thousands of kernel metadata syscalls on Windows/macOS/Linux filesystems.
* Mapping the extension to its exact comment token here also primes Gate 9 so the parser knows which comment prefix to look for.



---

### 7. File Size Cap (`stat().st_size > 512 KB`)

* **Mechanism:** Calls `entry.stat()` (which on Linux/macOS is often cached or lightweight, and on Windows is already populated inside `FindNextFile` / `scandir` results) and compares `st_size` against `524,288` bytes (`512 KB`).
* **Behavior:** Files larger than `512 KB` are skipped without opening a file descriptor.
* **Why:** Hand-written source code files rarely exceed 512 KB (~10,000–15,000 lines). Files above this size with valid source extensions (like a bundled `bundle.js`, a massive SQL dump `backup.sql`, or auto-generated parser tables) are almost always machine-generated artifacts that would stall regex scanning.

---

### 8. Binary & `<` Byte-Level Fast-Bail

* **Mechanism:** Opens the surviving file in raw binary mode (`rb`) and reads the file into a byte buffer (or reads the first `1024` bytes first, then the remainder).
* **Two-Step Bailout:**
1. **Null-byte check (`\x00`):** Scans the first `1,024` bytes for a null byte (`0x00`). If present, the file is binary (e.g., an extensionless compiled executable or corrupted text file) and is dropped immediately.
2. **Character sentinel check (`<`):** Uses a SIMD-accelerated byte search (`b'<' in buf` in Python, `memchr::memchr(b'<', &buf)` in Rust) across the raw byte buffer.


* **Why:** Every valid `dihh` tag (`<q>`, `<i>`, `<cl>`, `<c12:4>`) begins with `<`. In a typical codebase, roughly 80–90% of source files contain zero `dihh` tags—and many contain no `<` character at all. A raw `memchr` scan runs at memory-bandwidth speeds (~10+ GB/s), letting `dihh` discard the file without UTF-8 decoding, splitting lines, allocating string objects, or invoking regex engines.

---

### 9. Comment-Prefix & Tag Parser

* **Mechanism:** Executes only on the small subset of files that passed all 8 previous gates. Decodes the buffer as UTF-8 (`errors="replace"` so a stray non-UTF8 byte in a comment never crashes the CLI) and iterates line-by-line with a 1-based line counter.
* **Execution Flow:**
1. **Strip leading whitespace** on each line (`line.lstrip()`).
2. **Check comment prefix:** Verify the trimmed line starts with the comment token resolved in Gate 6 (e.g., `#` for `.py`, `//` for `.rs`). If not, skip the line immediately. This guarantees code expressions like `if a < b:` or TypeScript generics `Vec<T>` are never misparsed as tags.
3. **Strip comment marker** and match against the `dihh` tag grammar (`<q>`, `<question:N>`, `<question:N:cID>`, `<i>`, `<i:cID>`, `<cl>`, `<changelog>`, `<cID:N>`).
4. **Fold continuation lines:** If a tag opens a multi-line comment block, consume consecutive lines sharing the same comment prefix (and no new `<tag>`) into the prompt body, recording the exact line index where the comment block ends so `:N` line slices start on the first code line immediately below it.
5. **Resolve chunks in memory:** Once all files are scanned, link every `<question:N:cID>` and `<i:cID>` to all `<cID:M>` spans collected across the workspace in `(file_path, start_line)` order, and attach `±--ctx` implicit windows to bare `<q>` items.

this is the precedence order for this, where 1 bypases all,other gates
the extentions i gave here aer for example *include every possible coding language file extentions so i dont have to edit the binary of this project to include new languages*

use grep and rg and other to search for the patterns for the tag instead of manually reading files or is it effecient to just read our own?
