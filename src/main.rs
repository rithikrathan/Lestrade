mod cli;
mod model;
mod parse;
mod paths;
mod query;
mod render;
mod resolve;
mod walk;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use model::{Index, SourceFile};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("lestrade: {msg}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match cli::parse_args(args)? {
        cli::Parse::Help(topic) => {
            if topic == cli::HelpTopic::All {
                for t in [
                    cli::HelpTopic::Overview,
                    cli::HelpTopic::Tags,
                    cli::HelpTopic::Query,
                    cli::HelpTopic::Output,
                    cli::HelpTopic::Gates,
                ] {
                    print!("{}\n", cli::help_text(t).trim_start().trim_end());
                }
            } else {
                print!("{}\n", cli::help_text(topic).trim_start().trim_end());
            }
            return Ok(ExitCode::SUCCESS);
        }
        cli::Parse::Version => {
            println!("lestrade {}", cli::VERSION);
            return Ok(ExitCode::SUCCESS);
        }
        cli::Parse::Describe => {
            println!("{}", cli::describe());
            return Ok(ExitCode::SUCCESS);
        }
        cli::Parse::Run(o) => o,
    };

    let target = opts.target.clone().unwrap_or_else(|| PathBuf::from("."));
    let root =
        paths::resolve(&target).map_err(|e| format!("cannot open target {:?}: {}", target, e))?;

    let mut skipped: BTreeMap<&'static str, usize> = BTreeMap::new();

    // Gates 1-7.
    let candidates = walk::collect(
        &root.dir,
        root.single.as_deref(),
        opts.no_ignore,
        opts.max_size,
        opts.git_global,
        opts.git_exclude,
        &mut skipped,
    );

    let mut files: Vec<SourceFile> = Vec::new();
    let mut tags = Vec::new();
    let mut chunks = Vec::new();
    let mut scanned = 0usize;

    // Gate 8 and 9, in deterministic path order.
    for cand in &candidates {
        let bytes = match parse::load(&cand.abs, &mut skipped) {
            Some(b) => b,
            None => continue,
        };
        scanned += 1;

        let parsed = parse::parse_file(files.len(), &bytes, cand.token);
        if parsed.tags.is_empty() && parsed.chunks.is_empty() {
            continue;
        }

        let slot = files.len();
        // Re-index anything that referenced this slot before it existed.
        let mut parsed_tags = parsed.tags;
        let mut parsed_chunks = parsed.chunks;
        for t in &mut parsed_tags {
            t.file = slot;
        }
        for c in &mut parsed_chunks {
            c.file = slot;
        }

        files.push(SourceFile {
            rel: cand.rel.clone(),
            lines: parsed.lines,
        });
        tags.extend(parsed_tags);
        chunks.extend(parsed_chunks);
    }

    tags.sort_by_key(|t| (t.file, t.start));

    let mut chunk_map: BTreeMap<String, Vec<model::ChunkDef>> = BTreeMap::new();
    for c in chunks {
        chunk_map.entry(c.id.clone()).or_default().push(c);
    }
    for defs in chunk_map.values_mut() {
        defs.sort_by_key(|d| (d.file, d.start));
    }

    let index = Index {
        files,
        tags,
        chunks: chunk_map,
        skipped,
        scanned,
    };

    let clauses = query::parse(&opts.queries)?;
    let (items, chunk_items) = resolve::build(&index, opts.ctx);
    let selection = query::apply(clauses.as_ref(), &items, &chunk_items);

    let output = if opts.json {
        render::json(&index, &selection, scanned)
    } else {
        render::text(
            &index,
            &selection,
            &render::RenderOpts {
                compact: opts.compact,
            },
        )
    };

    if opts.stats {
        print_stats(&index);
    }

    if !output.is_empty() {
        println!("{output}");
    }

    let found = !selection.items.is_empty() || !selection.chunks.is_empty();
    Ok(if found {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn print_stats(index: &Index) {
    eprintln!(
        "scanned {} file(s), {} with tags",
        index.scanned,
        index.files.len()
    );
    for kind in model::Kind::ALL {
        let n = index.tags.iter().filter(|t| t.kind == kind).count();
        if n > 0 {
            eprintln!("  {}: {}", kind.section().to_lowercase(), n);
        }
    }
    let defs: usize = index.chunks.values().map(|v| v.len()).sum();
    if defs > 0 {
        eprintln!("  chunk definitions: {}", defs);
    }
    if !index.skipped.is_empty() {
        eprintln!("skipped:");
        for (reason, n) in &index.skipped {
            eprintln!("  {}: {}", reason, n);
        }
    }
}
