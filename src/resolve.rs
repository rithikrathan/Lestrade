use crate::model::{Index, Kind, Span};

pub struct LabeledSpan {
    pub label: String,
    pub span: Span,
}

pub struct Item {
    pub kind: Kind,
    pub ordinal: usize,
    pub file: usize,
    pub line: u32,
    pub end_line: u32,
    pub body: String,
    pub spans: Vec<LabeledSpan>,
}

pub struct ChunkItem {
    pub id: String,
    pub ordinal: usize,
    pub span: Span,
}

fn clamp(idx: &Index, file: usize, start: u32, len: u32) -> Option<Span> {
    if len == 0 {
        return None;
    }
    let total = idx.line_count(file);
    if start == 0 || start > total {
        return None;
    }
    let end = (start.saturating_add(len - 1)).min(total);
    Some(Span { file, start, end })
}

pub fn build(idx: &Index, ctx: u32) -> (Vec<Item>, Vec<ChunkItem>) {
    let mut counters = [0usize; 3];
    let mut items: Vec<Item> = Vec::with_capacity(idx.tags.len());

    for tag in idx.tags.iter() {
        let slot = match tag.kind {
            Kind::Question => 0,
            Kind::Instruction => 1,
            Kind::Changelog => 2,
        };
        counters[slot] += 1;
        let ordinal = counters[slot];

        let mut spans: Vec<LabeledSpan> = Vec::new();

        if let Some(n) = tag.local {
            if let Some(span) = clamp(idx, tag.file, tag.end + 1, n) {
                spans.push(LabeledSpan {
                    label: format!("local:{}", n),
                    span,
                });
            }
        }

        if let Some(id) = &tag.chunk {
            if let Some(defs) = idx.chunks.get(id) {
                for def in defs {
                    if let Some(span) = clamp(idx, def.file, def.start, def.len) {
                        spans.push(LabeledSpan {
                            label: format!("{}:{}", id, def.len),
                            span,
                        });
                    }
                }
            }
        }

        // Any tag without a local `:N` gets implicit windows, even when it also
        // references chunks. `<i:c12>` reads as "this chunk, plus its surroundings".
        if tag.local.is_none() && ctx > 0 {
            let above_start = tag.start.saturating_sub(ctx).max(1);
            if above_start < tag.start {
                spans.push(LabeledSpan {
                    label: "implicit:above".to_string(),
                    span: Span {
                        file: tag.file,
                        start: above_start,
                        end: tag.start - 1,
                    },
                });
            }
            let total = idx.line_count(tag.file);
            let below_start = tag.end + 1;
            let below_end = below_start.saturating_add(ctx - 1).min(total);
            if below_start <= below_end {
                spans.push(LabeledSpan {
                    label: "implicit:below".to_string(),
                    span: Span {
                        file: tag.file,
                        start: below_start,
                        end: below_end,
                    },
                });
            }
        }

        // Deduplicate identical ranges while keeping insertion order stable.
        let mut seen: Vec<(usize, u32, u32)> = Vec::new();
        spans.retain(|s| {
            let key = (s.span.file, s.span.start, s.span.end);
            if seen.contains(&key) {
                false
            } else {
                seen.push(key);
                true
            }
        });

        items.push(Item {
            kind: tag.kind,
            ordinal,
            file: tag.file,
            line: tag.start,
            end_line: tag.end,
            body: tag.body.clone(),
            spans,
        });
    }

    // Chunk listing for `c:` queries, in (file, start) order.
    let mut chunks: Vec<ChunkItem> = Vec::new();
    let mut ordinal = 0usize;
    for (id, defs) in &idx.chunks {
        let mut ordered: Vec<_> = defs.iter().collect();
        ordered.sort_by_key(|d| (d.file, d.start));
        for def in ordered {
            if let Some(span) = clamp(idx, def.file, def.start, def.len) {
                ordinal += 1;
                chunks.push(ChunkItem {
                    id: id.clone(),
                    ordinal,
                    span,
                });
            }
        }
    }
    // Deterministic across ids: sort by (file, start), then id.
    chunks.sort_by(|a, b| {
        (a.span.file, a.span.start, a.id.as_str()).cmp(&(b.span.file, b.span.start, b.id.as_str()))
    });
    for (i, c) in chunks.iter_mut().enumerate() {
        c.ordinal = i + 1;
    }

    (items, chunks)
}
