use ignore::WalkBuilder;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::paths;

/// Gate 3: directories that are never worth descending into.
const PRUNE: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    ".next",
    ".cache",
    "vendor",
];

pub struct Candidate {
    pub rel: PathBuf,
    pub abs: PathBuf,
    /// `None` means the extension is unknown, which only happens under `--no-ignore`.
    pub token: Option<&'static str>,
}

/// Gate 6: extension -> line comment token.
pub fn token_for_ext(ext: &str) -> Option<&'static str> {
    Some(match ext {
        // `#`
        "py" | "pyi" | "pyx" | "rb" | "sh" | "bash" | "zsh" | "fish" | "ksh" | "yaml" | "yml"
        | "toml" | "r" | "pl" | "pm" | "ex" | "exs" | "nim" | "cr" | "jl" | "tcl" | "awk"
        | "ps1" | "psm1" | "coffee" | "gf" | "make" | "mk" | "cmake" | "dockerfile" | "nix"
        | "graphql" | "gql" | "tf" | "hcl" | "properties" | "ini" | "cfg" | "conf"
        | "gitignore" | "gitattributes" | "editorconfig" => "#",
        // `//`
        "rs" | "go" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "c" | "cc" | "cpp" | "cxx"
        | "h" | "hpp" | "hh" | "hxx" | "m" | "mm" | "java" | "kt" | "kts" | "scala" | "sc"
        | "swift" | "cs" | "dart" | "groovy" | "proto" | "zig" | "v" | "sv" | "glsl" | "vert"
        | "frag" | "comp" | "sol" | "jsonc" | "json5" | "ld" | "ll" => "//",
        // `--`
        "sql" | "lua" | "hs" | "lhs" | "ada" | "adb" | "ads" | "vhdl" | "vhd" | "elm" => "--",
        // `<!--`
        "html" | "htm" | "xml" | "xhtml" | "md" | "markdown" | "mdx" | "svg" | "vue" | "svelte"
        | "astro" => "<!--",
        // `/*`
        "css" | "scss" | "sass" | "less" | "styl" => "/*",
        _ => return None,
    })
}

/// Gates 2-7. Returns candidates in deterministic path order.
pub fn collect(
    root: &Path,
    single: Option<&Path>,
    no_ignore: bool,
    max_size: u64,
    git_global: bool,
    git_exclude: bool,
    skipped: &mut BTreeMap<&'static str, usize>,
) -> Vec<Candidate> {
    // Gate 1: an explicit file target bypasses gates 2-7 entirely.
    if let Some(file) = single {
        let rel = paths::relative(root, file);
        let token = token_for(file);
        return vec![Candidate {
            rel,
            abs: file.to_path_buf(),
            token,
        }];
    }

    let mut builder = WalkBuilder::new(root);
    builder
        .follow_links(false) // Gate 5
        .hidden(true)
        .parents(true)
        .require_git(false)
        .ignore(!no_ignore) // Gate 4
        .git_ignore(!no_ignore)
        .git_global(!no_ignore && git_global)
        .git_exclude(!no_ignore && git_exclude);

    let prune: HashSet<&'static str> = PRUNE.iter().copied().collect();
    builder.filter_entry(move |entry| {
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            let name = entry.file_name().to_string_lossy();
            return !prune.contains(name.as_ref());
        }
        true
    });

    let mut out: Vec<Candidate> = Vec::new();

    for result in builder.build() {
        let entry = match result {
            Ok(e) => e,
            Err(_) => {
                *skipped.entry("unreadable-dir").or_insert(0) += 1;
                continue;
            }
        };

        let ft = match entry.file_type() {
            Some(ft) if ft.is_file() => ft,
            _ => continue,
        };
        let _ = ft;

        let abs = entry.path();
        let rel = paths::relative(root, abs);

        // Comment syntax is a hint, not a gate: unknown extensions fall through to
        // the punctuation-prefix rule in the parser.
        let token = token_for(abs);

        // Gate 6: size cap.
        if max_size > 0 {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size > max_size {
                *skipped.entry("oversize").or_insert(0) += 1;
                continue;
            }
        }

        out.push(Candidate {
            rel,
            abs: abs.to_path_buf(),
            token,
        });
    }

    // readdir order is not deterministic; sort before anything else sees it.
    out.sort_by(|a, b| paths::cmp_path(&a.rel, &b.rel));
    out.dedup_by(|a, b| a.rel == b.rel);
    out
}

/// Comment token for a path, or `None` when the extension is unknown.
pub fn token_for(path: &Path) -> Option<&'static str> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    token_for_ext(&ext)
}
