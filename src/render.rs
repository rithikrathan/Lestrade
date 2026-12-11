use serde::Serialize;

use crate::model::{Index, Kind, Span};
use crate::query::Selection;

pub struct RenderOpts {
    pub compact: bool,
}

const SEP: &str =
    "--------------------------------------------------------------------------------";

fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Question => "Question",
        Kind::Instruction => "Instruction",
        Kind::Changelog => "Changelog",
    }
}

/// Body lines are folded into a single line so an entry reads as one sentence.
fn fold_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut pending_space = false;
    for part in body.split('\n') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if pending_space {
            out.push(' ');
        }
        out.push_str(part);
        pending_space = true;
    }
    out
}

pub fn text(idx: &Index, sel: &Selection<'_>, opts: &RenderOpts) -> String {
    let mut out = String::new();
    let mut first = true;

    for item in &sel.items {
        if !first {
            out.push('\n');
            out.push_str(SEP);
            out.push_str("\n\n");
        }
        first = false;

        out.push_str(&format!(
            "{}: {} [{} : line {}]: {}\n",
            item.ordinal,
            label(item.kind),
            idx.path(item.file),
            item.line,
            fold_body(&item.body)
        ));

        if !opts.compact {
            for ls in &item.spans {
                out.push('\n');
                out.push_str(&format!(
                    "  [{}] ({} : lines {}-{})\n",
                    ls.label,
                    idx.path(ls.span.file),
                    ls.span.start,
                    ls.span.end
                ));
                render_span(idx, &ls.span, &mut out);
            }
        }
    }

    for chunk in &sel.chunks {
        if !first {
            out.push('\n');
            out.push_str(SEP);
            out.push_str("\n\n");
        }
        first = false;

        out.push_str(&format!(
            "Chunk [{}] ({} : lines {}-{})\n",
            chunk.id,
            idx.path(chunk.span.file),
            chunk.span.start,
            chunk.span.end
        ));
        if !opts.compact {
            render_span(idx, &chunk.span, &mut out);
        }
    }

    while out.ends_with('\n') {
        out.pop();
    }
    out
}

fn render_span(idx: &Index, span: &Span, out: &mut String) {
    let width = span.end.to_string().len().max(2);
    for line in span.start..=span.end {
        out.push_str(&format!(
            "     {:0width$} | {}\n",
            line,
            idx.line(span.file, line),
            width = width
        ));
    }
}

#[derive(Serialize)]
struct JSpan {
    label: String,
    file: String,
    start: u32,
    end: u32,
}

#[derive(Serialize)]
struct JItem {
    ordinal: usize,
    kind: &'static str,
    file: String,
    line: u32,
    end_line: u32,
    body: String,
    spans: Vec<JSpan>,
}

#[derive(Serialize)]
struct JChunk {
    ordinal: usize,
    id: String,
    file: String,
    start: u32,
    end: u32,
}

pub fn json(idx: &Index, sel: &Selection<'_>, scanned: usize) -> String {
    let items: Vec<JItem> = sel
        .items
        .iter()
        .map(|i| JItem {
            ordinal: i.ordinal,
            kind: i.kind.name(),
            file: idx.path(i.file),
            line: i.line,
            end_line: i.end_line,
            body: i.body.clone(),
            spans: i
                .spans
                .iter()
                .map(|s| JSpan {
                    label: s.label.clone(),
                    file: idx.path(s.span.file),
                    start: s.span.start,
                    end: s.span.end,
                })
                .collect(),
        })
        .collect();

    let chunks: Vec<JChunk> = sel
        .chunks
        .iter()
        .map(|c| JChunk {
            ordinal: c.ordinal,
            id: c.id.clone(),
            file: idx.path(c.span.file),
            start: c.span.start,
            end: c.span.end,
        })
        .collect();

    let payload = serde_json::json!({
        "scanned": scanned,
        "files": idx.files.len(),
        "items": items,
        "chunks": chunks,
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}
