use crate::model::{ChunkDef, Kind, Tag};

pub struct ParsedFile {
    pub lines: Vec<String>,
    pub tags: Vec<Tag>,
    pub chunks: Vec<ChunkDef>,
}

/// Gate 8: binary and sentinel checks. Returns the raw bytes only if the file
/// could possibly contain a tag.
pub fn load(
    abs: &std::path::Path,
    skipped: &mut std::collections::BTreeMap<&'static str, usize>,
) -> Option<Vec<u8>> {
    let bytes = match std::fs::read(abs) {
        Ok(b) => b,
        Err(_) => {
            *skipped.entry("unreadable").or_insert(0) += 1;
            return None;
        }
    };
    let head = &bytes[..bytes.len().min(1024)];
    if head.contains(&0u8) {
        *skipped.entry("binary").or_insert(0) += 1;
        return None;
    }
    if memchr::memchr(b'<', &bytes).is_none() {
        *skipped.entry("sentinel").or_insert(0) += 1;
        return None;
    }
    Some(bytes)
}

enum Head<'a> {
    Item {
        kind: Kind,
        local: Option<u32>,
        chunk: Option<String>,
        body: &'a str,
    },
    Chunk {
        id: String,
        len: Option<u32>,
        body: &'a str,
    },
}

/// Parse a tag opener starting at `s[0] == '<'`.
///
/// Grammar: `<name>`, `<name:N>`, `<name:N:cID>`, `<name:cID>`, `<cID:N>`.
fn parse_tag(s: &str) -> Option<Head<'_>> {
    debug_assert!(s.starts_with('<'));
    let gt = s.find('>')?;
    let inner = &s[1..gt];
    if inner.is_empty() {
        return None;
    }
    let body = &s[gt + 1..];

    let mut parts = inner.split(':');
    let name = parts.next().unwrap_or("").trim();
    let p1 = parts.next().map(str::trim);
    let p2 = parts.next().map(str::trim);
    if parts.next().is_some() {
        return None;
    }

    if let Some(id) = as_chunk_id(name) {
        return Some(Head::Chunk {
            id,
            len: p1.and_then(parse_u32),
            body,
        });
    }

    let kind = match name {
        "q" | "question" => Kind::Question,
        "i" | "instruction" => Kind::Instruction,
        "cl" | "changelog" => Kind::Changelog,
        _ => return None,
    };

    let (local, chunk) = match (p1, p2) {
        (Some(a), Some(b)) => (parse_u32(a), Some(as_chunk_id_ref(b)?)),
        (Some(a), None) => match as_chunk_id_ref(a) {
            Some(c) => (None, Some(c)),
            None => (parse_u32(a), None),
        },
        (None, None) => (None, None),
        (None, Some(_)) => return None,
    };

    Some(Head::Item {
        kind,
        local,
        chunk,
        body,
    })
}

fn parse_u32(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn as_chunk_id(s: &str) -> Option<String> {
    let rest = s.strip_prefix('c')?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("c{}", rest))
}

fn as_chunk_id_ref(s: &str) -> Option<String> {
    as_chunk_id(s.trim())
}

/// Content of a line if it is a comment for this file's syntax.
fn comment_content<'a>(line: &'a str, token: Option<&str>) -> Option<&'a str> {
    let trimmed = line.trim_start();
    match token {
        Some(tok) => {
            let rest = trimmed.strip_prefix(tok)?;
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            Some(rest.trim_end())
        }
        None => {
            // Unknown extension: accept a tag only when everything before it is
            // punctuation, so string literals and generics cannot match.
            let at = trimmed.find('<')?;
            let prefix = &trimmed[..at];
            if prefix
                .trim()
                .chars()
                .all(|c| !c.is_alphanumeric() && c != '"' && c != '\'')
            {
                Some(trimmed[at..].trim_end())
            } else {
                None
            }
        }
    }
}

fn trim_terminator<'a>(body: &'a str, token: Option<&str>) -> &'a str {
    let mut s = body.trim_end();
    if matches!(token, Some("<!--") | Some("/*")) {
        for end in ["-->", "*/"] {
            if let Some(stripped) = s.strip_suffix(end) {
                s = stripped.trim_end();
            }
        }
    }
    s
}

pub fn parse_file(file_idx: usize, bytes: &[u8], token: Option<&'static str>) -> ParsedFile {
    let text = String::from_utf8_lossy(bytes);
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        lines.push(raw.strip_suffix('\r').unwrap_or(raw).to_string());
    }
    if lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }

    let mut tags = Vec::new();
    let mut chunks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let content = match comment_content(&lines[i], token) {
            Some(c) => c,
            None => {
                i += 1;
                continue;
            }
        };
        if !content.starts_with('<') {
            i += 1;
            continue;
        }
        let head = match parse_tag(content) {
            Some(h) => h,
            None => {
                i += 1;
                continue;
            }
        };

        let start = (i + 1) as u32;
        let mut end = start;
        let mut body_lines: Vec<String> = Vec::new();

        let first = match &head {
            Head::Item { body, .. } | Head::Chunk { body, .. } => {
                trim_terminator(body.trim_start(), token)
            }
        };
        if !first.is_empty() {
            body_lines.push(first.to_string());
        }

        // Fold the rest of the comment block. A blank comment line or a new tag
        // ends it, which is why `:N` slices start below the block.
        let mut j = i + 1;
        while j < lines.len() {
            let next = match comment_content(&lines[j], token) {
                Some(c) => c,
                None => break,
            };
            if next.starts_with('<') && parse_tag(next).is_some() {
                break;
            }
            if next.is_empty() {
                break;
            }
            body_lines.push(trim_terminator(next, token).to_string());
            end = (j + 1) as u32;
            j += 1;
        }

        let body = body_lines.join("\n");

        match head {
            Head::Chunk { id, len, .. } => chunks.push(ChunkDef {
                id,
                file: file_idx,
                start: end + 1,
                len: len.unwrap_or(0),
            }),
            Head::Item {
                kind, local, chunk, ..
            } => tags.push(Tag {
                kind,
                file: file_idx,
                start,
                end,
                body,
                local,
                chunk,
            }),
        }

        i = j.max(i + 1);
    }

    ParsedFile {
        lines,
        tags,
        chunks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> ParsedFile {
        parse_file(0, src.as_bytes(), Some("#"))
    }

    #[test]
    fn aliases() {
        let f = parse("# <q> question body\n# <i> instruction body\n# <cl> changelog body\n");
        assert_eq!(f.tags.len(), 3);
        assert_eq!(f.tags[0].kind, Kind::Question);
        assert_eq!(f.tags[1].kind, Kind::Instruction);
        assert_eq!(f.tags[2].kind, Kind::Changelog);
        assert_eq!(f.tags[0].body, "question body");
    }

    #[test]
    fn folded_block() {
        let f = parse("# <i> first line\n# second line\n#\n# excluded\ncode()\n");
        assert_eq!(f.tags.len(), 1);
        assert_eq!(f.tags[0].body, "first line\nsecond line");
        assert_eq!(f.tags[0].start, 1);
        assert_eq!(f.tags[0].end, 2);
    }

    #[test]
    fn local_scope() {
        let f = parse("# <question:4> why\nx()\n");
        assert_eq!(f.tags[0].local, Some(4));
    }

    #[test]
    fn chunk_reference_forms() {
        let f = parse("# <i:c44> do it\n# <question:2:c12> why\n");
        assert_eq!(f.tags[0].chunk.as_deref(), Some("c44"));
        assert_eq!(f.tags[0].local, None);
        assert_eq!(f.tags[1].local, Some(2));
        assert_eq!(f.tags[1].chunk.as_deref(), Some("c12"));
    }

    #[test]
    fn chunk_definition_is_not_an_item() {
        let f = parse("# <c12:4>\ndef _send():\n    pass\n    return 1\n");
        assert!(f.tags.is_empty());
        assert_eq!(f.chunks.len(), 1);
        assert_eq!(f.chunks[0].id, "c12");
        assert_eq!(f.chunks[0].len, 4);
        assert_eq!(f.chunks[0].start, 2);
    }

    #[test]
    fn generic_and_comparison_are_ignored() {
        let f = parse("let v: Vec<Question> = x < y;\n");
        assert!(f.tags.is_empty());
    }

    #[test]
    fn tag_must_follow_comment_marker() {
        let f = parse("s = \"<q> not a tag\"\n");
        assert!(f.tags.is_empty());
    }

    #[test]
    fn crlf_and_invalid_utf8() {
        let bytes = b"# <q> why\r\n\xff\n";
        let f = parse_file(0, bytes, Some("#"));
        assert_eq!(f.tags.len(), 1);
        assert_eq!(f.tags[0].body, "why");
    }

    #[test]
    fn unknown_extension_requires_punctuation_prefix() {
        let f = parse_file(0, b"# <q> why\nlet x = \"<q> nope\";\n", None);
        assert_eq!(f.tags.len(), 1);
    }
}
