use std::path::PathBuf;

pub const DEFAULT_CTX: u32 = 15;
pub const DEFAULT_MAX_SIZE: u64 = 512 * 1024;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Options {
    pub target: Option<PathBuf>,
    pub queries: Vec<String>,
    pub ctx: u32,
    pub compact: bool,
    pub json: bool,
    pub no_ignore: bool,
    pub max_size: u64,
    pub git_global: bool,
    pub git_exclude: bool,
    pub stats: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            target: None,
            queries: Vec::new(),
            ctx: DEFAULT_CTX,
            compact: false,
            json: false,
            no_ignore: false,
            max_size: DEFAULT_MAX_SIZE,
            git_global: false,
            git_exclude: false,
            stats: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic {
    Overview,
    Tags,
    Query,
    Output,
    Gates,
    All,
}

impl HelpTopic {
    fn from_name(name: &str) -> Option<HelpTopic> {
        Some(match name.to_ascii_lowercase().as_str() {
            "overview" | "usage" | "all" if name.eq_ignore_ascii_case("all") => HelpTopic::All,
            "overview" | "usage" => HelpTopic::Overview,
            "tags" | "tag" => HelpTopic::Tags,
            "query" | "queries" => HelpTopic::Query,
            "output" | "json" => HelpTopic::Output,
            "gates" | "scan" | "walk" => HelpTopic::Gates,
            _ => return None,
        })
    }
}

pub enum Parse {
    Run(Box<Options>),
    Help(HelpTopic),
    Version,
    Describe,
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Parse, String> {
    let mut opts = Options::default();
    let mut it = args.into_iter().peekable();
    let mut positional: Vec<String> = Vec::new();

    // `lestrade help <topic>` subcommand form, only in first position.
    if let Some(first) = it.peek() {
        if first == "help" {
            it.next();
            let topic = it
                .next()
                .as_deref()
                .and_then(HelpTopic::from_name)
                .unwrap_or(HelpTopic::Overview);
            return Ok(Parse::Help(topic));
        }
    }

    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                // An optional topic may follow: `--help query`.
                let topic = it
                    .peek()
                    .and_then(|p| HelpTopic::from_name(p))
                    .map(|t| {
                        it.next();
                        t
                    })
                    .unwrap_or(HelpTopic::Overview);
                return Ok(Parse::Help(topic));
            }
            "-V" | "--version" => return Ok(Parse::Version),
            "--describe" => return Ok(Parse::Describe),
            "-q" | "--query" => {
                let v = it
                    .next()
                    .ok_or_else(|| format!("{} requires a value", arg))?;
                opts.queries.push(v);
            }
            "--ctx" => {
                let v = it
                    .next()
                    .ok_or_else(|| "--ctx requires a value".to_string())?;
                opts.ctx = v
                    .parse::<u32>()
                    .map_err(|_| format!("--ctx expects a non-negative integer, got {:?}", v))?;
            }
            "--compact" => opts.compact = true,
            "--json" => opts.json = true,
            "--no-ignore" => opts.no_ignore = true,
            "--stats" => opts.stats = true,
            "--git-global" => opts.git_global = true,
            "--git-exclude" => opts.git_exclude = true,
            "--max-size" => {
                let v = it
                    .next()
                    .ok_or_else(|| "--max-size requires a value".to_string())?;
                opts.max_size = parse_size(&v)?;
            }
            "--" => {
                for rest in it.by_ref() {
                    positional.push(rest);
                }
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!(
                    "unknown option {:?}\n\nRun `lestrade --help`.",
                    other
                ));
            }
            other => positional.push(other.to_string()),
        }
    }

    if positional.len() > 1 {
        return Err(format!(
            "expected at most one TARGET, got {}: {:?}",
            positional.len(),
            positional
        ));
    }
    opts.target = positional.into_iter().next().map(PathBuf::from);

    Ok(Parse::Run(Box::new(opts)))
}

/// Bytes by default, with an optional `K`, `M`, or `G` suffix (powers of 1024).
fn parse_size(raw: &str) -> Result<u64, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("--max-size expects a value".to_string());
    }
    let (digits, mult) = match s.chars().last() {
        Some('k') | Some('K') => (&s[..s.len() - 1], 1024u64),
        Some('m') | Some('M') => (&s[..s.len() - 1], 1024 * 1024),
        Some('g') | Some('G') => (&s[..s.len() - 1], 1024 * 1024 * 1024),
        _ => (s, 1),
    };
    let n: u64 = digits
        .trim()
        .parse()
        .map_err(|_| format!("--max-size expects a byte count, got {:?}", raw))?;
    Ok(n.saturating_mul(mult))
}

const OVERVIEW: &str = r#"
lestrade — read-only scanner for inline review tags

A tag is a comment that carries an instruction, question, or changelog note for an
agent. lestrade scans a tree, resolves attached context, and prints it. It never
writes, never caches, and its output is byte-identical for an unchanged tree.

USAGE
  lestrade [TARGET] [-q QUERY]... [OPTIONS]

TARGET
  Defaults to `.`. May be a file, a directory, or a project root.
  A file target bypasses every filter and is parsed directly.

OPTIONS
  -q, --query <QUERY>   filter results; repeatable
      --ctx <N>         implicit context lines above/below any tag without :N (default 15)
      --compact         headers and prompts only, no code blocks
      --json            emit the resolved index as JSON
      --no-ignore       ignore .gitignore rules
      --max-size <SIZE> per-file byte cap; K/M/G suffixes; 0 = unlimited (default 512K)
      --git-global      also honour the global git ignore file
      --git-exclude     also honour .git/info/exclude
      --stats           scan statistics to stderr
      --describe        machine-readable manifest as JSON
  -V, --version         print version
  -h, --help [TOPIC]    this text, or one topic

TOPICS
  lestrade help tags      tag grammar and folding rules
  lestrade help query     query grammar
  lestrade help output    sections, ordinals, exit codes, JSON shape
  lestrade help gates     what is scanned and what is skipped
  lestrade help all       everything

FOR AGENTS
  Output is deterministic: same tree, same bytes, same ordinals.
  Exit 0 = items found, 1 = scanned clean, 2 = usage or IO error.
  Use `lestrade --describe` for a JSON manifest of every flag and grammar rule.
"#;

const TAGS: &str = r#"
TAGS

A tag is a single comment that opens with `<name>`. Names and aliases:

  <q> <question>        a question to answer; read-only
  <i> <instruction>     a directive to execute
  <cl> <changelog>      a note to record in CHANGELOG.md

Scope modifiers, appended to the name:

  <q>                  implicit window of --ctx lines above and below
  <q:N>                the next N lines after the comment block
  <q:c12>              chunk c12, plus the implicit window
  <q:N:c12>            the next N lines, plus chunk c12
  <i:c12>              chunk c12, plus the implicit window
  <c12:N>              defines chunk c12 as the next N lines

RULES

1. The tag must be inside a comment. The comment token is chosen by extension
   (`#`, `//`, `--`, `<!--`, `/*`); unknown extensions require the text before `<`
   to be punctuation only, so `Vec<T>` and `"<q>"` can never match.

2. A tag body is the rest of its line, plus every following line of the same
   comment block, until a blank comment line or another tag.

3. `:N` and chunk spans start on the first line after the comment block, not on
   the line after the tag.

4. Chunk definitions are workspace-wide. `<c12:N>` in one file contributes to
   every `<q:...:c12>` anywhere in the tree, in (path, line) order.

5. Any item tag without `:N` (question, instruction, or changelog) receives the
   implicit window, even when it also references a chunk. Windows are clamped to
   the file, so short files and tags near the top or bottom cannot overflow.

EXAMPLE

  # <i:c44> Refactor this loop into a helper on the class.
  # <c44:5>
  for rec in records:
      ...

  # <q:2:c12> Will this raise for inactive users?
  gateway.dispatch("admin_01", {})
"#;

const QUERY: &str = r#"
QUERY GRAMMAR

  query   := clause (',' clause)*
  clause  := type (':' ids)?
  type    := q | question | i | instruction | cl | changelog | c | chunk
  ids     := id_expr ('+' id_expr)*
  id_expr := N | N-M | cID

A clause with no ids selects every item of that type. `c` selects chunk bodies
instead of items; `c:44` and `c:c44` are the same.

Ordinals are 1-based, assigned per section, in (path, line) order.

EXAMPLES

  lestrade                                  everything
  lestrade src/                             one subdirectory
  lestrade main.py                          one file
  lestrade -q "q"                           questions only
  lestrade -q "i, cl"                       instructions and changelogs
  lestrade -q "q:1+3"                       questions 1 and 3
  lestrade -q "q:2-5"                       questions 2 through 5
  lestrade -q "c:c12"                       chunk c12 bodies
  lestrade src/ -q "q:1, c:12" --ctx 15     combined, wider implicit window
  lestrade --compact                        table of contents
  lestrade --json                           machine-readable
"#;

const OUTPUT: &str = r#"
OUTPUT

One entry per tag, one line, in (path, line) order:

  1: Question [main.py : line 16]: Why are we swallowing the ConnectionError here?
  1: Instruction [main.py : line 31]: Implement a rate_limiter decorator that caps requests to 100 per minute per user_id, using a sliding window stored in memory.
  2: Changelog [utils.py : line 4]: Deprecated legacy MD5 hashing in favor of SHA-256.

The entry line is `ID: Kind [path : line N]: body`. The id is the ordinal used by
the query grammar (`-q "q:1"`, `-q "i:1"`, `-q "cl:2"`), numbered per kind in
(path, line) order. Multi-line tag bodies are folded onto that same line, separated
by single spaces. There are no section banners.

Context blocks follow the entry, separated by a blank line:

    [local:4] (main.py : lines 17-20)
       17 |     def dispatch(...)

Each block is `[label] (path : lines A-B)` followed by zero-padded line-numbered
code. Labels: `local:N`, `implicit:above`, `implicit:below`, `<cID>:<len>`.

Chunk bodies selected with `c:` print as `Chunk [cID] (path : lines A-B)`.

Entries are separated by a blank line, an 80-column dashed rule, and a blank line. `--compact` prints the entry lines
only, with no context blocks.

`--json` shape:

  {
    "scanned": 12,
    "files": 3,
    "items": [
      { "ordinal": 1, "kind": "question", "file": "main.py",
        "line": 16, "end_line": 16, "body": "...",
        "spans": [ { "label": "local:4", "file": "main.py",
                      "start": 17, "end": 20 } ] }
    ],
    "chunks": [ { "ordinal": 1, "id": "c12", "file": "utils.py",
                   "start": 16, "end": 20 } ]
  }

EXIT CODES

  0  at least one item or chunk was selected
  1  scan succeeded, nothing matched
  2  usage error, unreadable target, or bad query
"#;

const GATES: &str = r#"
SCAN GATES (cheapest first, short-circuiting)

  1  explicit file target      bypasses gates 2-6 entirely
  2  CLI overrides             --no-ignore, --max-size
  3  directory prune           .git .hg .svn node_modules __pycache__ target dist
                               build .venv venv .next .cache vendor, plus hidden dirs
  4  .gitignore stack          nested rules and negations; global ignore is opt-in
  5  symlink guard             links are never followed
  6  size cap                  512K default, --max-size to change, 0 = unlimited
  7  binary check              NUL byte in the first 1024 bytes
  8  sentinel                  no '<' byte anywhere in the file
  9  parser                    comment prefix, tag grammar, block folding

There is no extension allowlist. Any text file that reaches gate 9 is parsed.
"#;

const ALL: &str = "";

pub fn help_text(topic: HelpTopic) -> &'static str {
    match topic {
        HelpTopic::Overview => OVERVIEW,
        HelpTopic::Tags => TAGS,
        HelpTopic::Query => QUERY,
        HelpTopic::Output => OUTPUT,
        HelpTopic::Gates => GATES,
        HelpTopic::All => ALL,
    }
}

pub fn describe() -> String {
    let manifest = serde_json::json!({
        "name": "lestrade",
        "version": VERSION,
        "description": "Read-only, stateless scanner and query tool for inline review tags.",
        "usage": "lestrade [TARGET] [-q QUERY]... [OPTIONS]",
        "read_only": true,
        "deterministic": true,
        "target": {
            "default": ".",
            "accepts": ["file", "directory"],
            "file_target_bypasses_filters": true
        },
        "options": [
            {"flag": "-q", "aliases": ["--query"], "argument": "QUERY", "repeatable": true,
             "description": "filter results", "grammar": "q|question|i|instruction|cl|changelog|c|chunk, optional ':ids' where ids := N | N-M | cID joined by '+' and clauses by ','"},
            {"flag": "--ctx", "argument": "N", "default": DEFAULT_CTX,
             "description": "implicit context lines above and below any item tag without :N"},
            {"flag": "--compact", "description": "headers and prompts only"},
            {"flag": "--json", "description": "machine-readable output"},
            {"flag": "--no-ignore", "description": "ignore .gitignore rules"},
            {"flag": "--max-size", "argument": "SIZE", "default": DEFAULT_MAX_SIZE,
             "description": "per-file byte cap; K/M/G suffixes; 0 means unlimited"},
            {"flag": "--git-global", "description": "also honour the global git ignore file"},
            {"flag": "--git-exclude", "description": "also honour .git/info/exclude"},
            {"flag": "--stats", "description": "scan statistics on stderr"},
            {"flag": "--describe", "description": "this manifest"},
            {"flag": "-V", "aliases": ["--version"], "description": "print version"},
            {"flag": "-h", "aliases": ["--help"], "argument": "TOPIC",
             "description": "overview, or one of: tags, query, output, gates, all"}
        ],
        "tags": {
            "aliases": {"question": ["q"], "instruction": ["i"], "changelog": ["cl"]},
            "forms": ["<q>", "<q:N>", "<q:cID>", "<q:N:cID>", "<i>", "<i:N>", "<i:cID>", "<cl>", "<cID:N>"],
            "must_be_in_comment": true,
            "body_folds_until": "blank comment line or the next tag",
            "scope_starts_after": "the folded comment block",
            "implicit_window_applies_to": "any item tag without :N, including chunk-only references; clamped to file bounds"
        },
        "output": {
            "entry_format": "ID: Kind [path : line N]: body (body folded onto one line; ID is the per-kind query ordinal)",
            "ordinals": "1-based, per section, in (path, line) order",
            "span_labels": ["local:N", "implicit:above", "implicit:below", "cID:len"]
        },
        "exit_codes": {"0": "items found", "1": "nothing matched", "2": "usage or IO error"}
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Parse, String> {
        parse_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults() {
        match run(&[]).unwrap() {
            Parse::Run(o) => {
                assert_eq!(o.ctx, DEFAULT_CTX);
                assert_eq!(o.max_size, DEFAULT_MAX_SIZE);
                assert!(o.target.is_none());
            }
            _ => panic!("unexpected"),
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("0").unwrap(), 0);
        assert_eq!(parse_size("5M").unwrap(), 5 * 1024 * 1024);
        assert_eq!(parse_size("512k").unwrap(), 512 * 1024);
        assert!(parse_size("abc").is_err());
    }

    #[test]
    fn rejects_two_targets() {
        assert!(run(&["a", "b"]).is_err());
    }

    #[test]
    fn query_repeats() {
        match run(&["-q", "q", "-q", "i"]).unwrap() {
            Parse::Run(o) => assert_eq!(o.queries, vec!["q", "i"]),
            _ => panic!(),
        }
    }

    #[test]
    fn help_topics() {
        assert!(matches!(
            run(&["help"]).unwrap(),
            Parse::Help(HelpTopic::Overview)
        ));
        assert!(matches!(
            run(&["help", "query"]).unwrap(),
            Parse::Help(HelpTopic::Query)
        ));
        assert!(matches!(
            run(&["--help"]).unwrap(),
            Parse::Help(HelpTopic::Overview)
        ));
        assert!(matches!(
            run(&["-h", "tags"]).unwrap(),
            Parse::Help(HelpTopic::Tags)
        ));
    }

    #[test]
    fn version_and_describe() {
        assert!(matches!(run(&["--version"]).unwrap(), Parse::Version));
        assert!(matches!(run(&["--describe"]).unwrap(), Parse::Describe));
    }

    #[test]
    fn describe_is_valid_json() {
        let v: serde_json::Value = serde_json::from_str(&describe()).unwrap();
        assert_eq!(v["name"], "lestrade");
    }
}
