use crate::model::Kind;
use crate::resolve::{ChunkItem, Item};

#[derive(Clone, Debug, PartialEq)]
pub enum IdSel {
    Single(u32),
    Range(u32, u32),
    Chunk(String),
    ChunkRange(u32, u32),
}

#[derive(Clone, Debug)]
pub struct Clause {
    /// `None` means the `c` pseudo-type (chunk bodies).
    pub kind: Option<Kind>,
    pub ids: Vec<IdSel>,
}

impl Clause {
    fn matches_id(&self, ordinal: usize, chunk: Option<&str>) -> bool {
        if self.ids.is_empty() {
            return true;
        }
        self.ids.iter().any(|id| match id {
            IdSel::Single(n) => *n as usize == ordinal,
            IdSel::Range(a, b) => {
                let o = ordinal as u32;
                o >= *a && o <= *b
            }
            IdSel::Chunk(c) => chunk.map(|s| s == c.as_str()).unwrap_or(false),
            IdSel::ChunkRange(_, _) => false,
        })
    }
}

pub fn parse(queries: &[String]) -> Result<Option<Vec<Clause>>, String> {
    if queries.is_empty() {
        return Ok(None);
    }
    let joined = queries.join(",");
    let mut clauses = Vec::new();
    for raw in joined.split(',') {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        clauses.push(parse_clause(part)?);
    }
    if clauses.is_empty() {
        return Ok(None);
    }
    Ok(Some(clauses))
}

fn parse_clause(part: &str) -> Result<Clause, String> {
    let (type_part, ids_part) = match part.split_once(':') {
        Some((t, i)) => (t.trim(), Some(i.trim())),
        None => (part, None),
    };

    let kind = match type_part.to_ascii_lowercase().as_str() {
        "q" | "question" => Some(Kind::Question),
        "i" | "instruction" => Some(Kind::Instruction),
        "cl" | "changelog" => Some(Kind::Changelog),
        "c" | "chunk" => None,
        other => {
            return Err(format!(
                "unknown query type {:?}; expected q, i, cl, or c",
                other
            ))
        }
    };

    let mut ids = Vec::new();
    if let Some(raw_ids) = ids_part {
        if raw_ids.is_empty() {
            return Err(format!("empty id list in clause {:?}", part));
        }
        for piece in raw_ids.split('+') {
            let piece = piece.trim();
            if piece.is_empty() {
                return Err(format!("empty id in clause {:?}", part));
            }
            if let Some((a, b)) = piece.split_once('-') {
                let a: u32 = a
                    .trim()
                    .parse()
                    .map_err(|_| format!("bad range start {:?}", piece))?;
                let b: u32 = b
                    .trim()
                    .parse()
                    .map_err(|_| format!("bad range end {:?}", piece))?;
                ids.push(IdSel::Range(a.min(b), a.max(b)));
            } else if let Ok(n) = piece.parse::<u32>() {
                ids.push(IdSel::Single(n));
            } else {
                ids.push(IdSel::Chunk(normalize_chunk(piece)?));
            }
        }
    }

    Ok(Clause {
        kind,
        ids: if kind.is_none() {
            chunks_only(ids)
        } else {
            ids
        },
    })
}

/// In a `c:` clause every numeric selector addresses chunk bodies, not ordinals.
fn chunks_only(ids: Vec<IdSel>) -> Vec<IdSel> {
    ids.into_iter()
        .map(|id| match id {
            IdSel::Single(n) => IdSel::Chunk(format!("c{}", n)),
            IdSel::Range(a, b) => IdSel::ChunkRange(a, b),
            other => other,
        })
        .collect()
}

fn normalize_chunk(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    let digits = s.strip_prefix('c').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("bad chunk id {:?}", raw));
    }
    Ok(format!("c{}", digits))
}

pub struct Selection<'a> {
    pub items: Vec<&'a Item>,
    pub chunks: Vec<&'a ChunkItem>,
}

pub fn apply<'a>(
    clauses: Option<&Vec<Clause>>,
    items: &'a [Item],
    chunks: &'a [ChunkItem],
) -> Selection<'a> {
    match clauses {
        None => Selection {
            items: items.iter().collect(),
            chunks: Vec::new(),
        },
        Some(clauses) => {
            let items = items
                .iter()
                .filter(|item| {
                    clauses.iter().any(|c| {
                        c.kind == Some(item.kind) && c.matches_id(item.ordinal, tag_chunk(item))
                    })
                })
                .collect();

            let want_chunks = clauses.iter().any(|c| c.kind.is_none());
            let chunks = if want_chunks {
                chunks
                    .iter()
                    .filter(|chunk| {
                        clauses.iter().any(|c| {
                            c.kind.is_none()
                                && c.ids.iter().any(|id| match id {
                                    IdSel::Chunk(s) => s == &chunk.id,
                                    IdSel::Single(n) => *n as usize == chunk.ordinal,
                                    IdSel::Range(a, b) => {
                                        let o = chunk.ordinal as u32;
                                        o >= *a && o <= *b
                                    }
                                    IdSel::ChunkRange(a, b) => {
                                        let n = chunk
                                            .id
                                            .strip_prefix('c')
                                            .and_then(|d| d.parse::<u32>().ok())
                                            .unwrap_or(0);
                                        n >= *a && n <= *b
                                    }
                                })
                                || (c.kind.is_none() && c.ids.is_empty())
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };

            Selection { items, chunks }
        }
    }
}

fn tag_chunk(item: &Item) -> Option<&str> {
    item.spans
        .iter()
        .find(|s| !s.label.starts_with("local:") && !s.label.starts_with("implicit:"))
        .map(|s| s.label.split(':').next().unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_only() {
        let c = parse(&["q,i".to_string()]).unwrap().unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].kind, Some(Kind::Question));
        assert_eq!(c[1].kind, Some(Kind::Instruction));
    }

    #[test]
    fn ids_and_ranges() {
        let c = parse(&["q:1+3-5".to_string()]).unwrap().unwrap();
        assert_eq!(c[0].ids, vec![IdSel::Single(1), IdSel::Range(3, 5)]);
    }

    #[test]
    fn chunks() {
        let c = parse(&["c:44".to_string()]).unwrap().unwrap();
        assert_eq!(c[0].kind, None);
        assert_eq!(c[0].ids, vec![IdSel::Chunk("c44".to_string())]);
    }

    #[test]
    fn rejects_unknown_type() {
        assert!(parse(&["zzz".to_string()]).is_err());
    }
}
