use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Question,
    Instruction,
    Changelog,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Question, Kind::Instruction, Kind::Changelog];

    pub fn section(self) -> &'static str {
        match self {
            Kind::Question => "QUESTIONS",
            Kind::Instruction => "INSTRUCTIONS",
            Kind::Changelog => "CHANGELOGS",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Question => "question",
            Kind::Instruction => "instruction",
            Kind::Changelog => "changelog",
        }
    }
}

/// A single tag found in a comment block.
#[derive(Clone, Debug)]
pub struct Tag {
    pub kind: Kind,
    /// Index into `Index::files`.
    pub file: usize,
    /// 1-based line of the tag opener.
    pub start: u32,
    /// 1-based line of the last folded continuation line.
    pub end: u32,
    /// Prompt body, folded continuation lines joined with '\n'.
    pub body: String,
    /// `:N` local scope.
    pub local: Option<u32>,
    /// `:cID` chunk reference.
    pub chunk: Option<String>,
}

/// A `<cID:N>` definition, resolved after the whole tree is scanned.
#[derive(Clone, Debug)]
pub struct ChunkDef {
    pub id: String,
    pub file: usize,
    pub start: u32,
    pub len: u32,
}

/// An inclusive line range inside one file.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub file: usize,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub rel: PathBuf,
    pub lines: Vec<String>,
}

pub struct Index {
    /// Sorted by relative path bytes.
    pub files: Vec<SourceFile>,
    /// Sorted by (file, start).
    pub tags: Vec<Tag>,
    /// Keyed by chunk id, each list sorted by (file, start).
    pub chunks: BTreeMap<String, Vec<ChunkDef>>,
    pub skipped: BTreeMap<&'static str, usize>,
    pub scanned: usize,
}

impl Index {
    pub fn line_count(&self, file: usize) -> u32 {
        self.files[file].lines.len() as u32
    }

    pub fn path(&self, file: usize) -> String {
        self.files[file].rel.to_string_lossy().replace('\\', "/")
    }

    pub fn line(&self, file: usize, line: u32) -> &str {
        self.files[file]
            .lines
            .get((line as usize).saturating_sub(1))
            .map(|s| s.as_str())
            .unwrap_or("")
    }
}
