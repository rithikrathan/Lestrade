use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The resolved scan root, plus the single file if the target was a file.
pub struct Root {
    pub dir: PathBuf,
    pub single: Option<PathBuf>,
}

pub fn resolve(target: &Path) -> io::Result<Root> {
    let canonical = fs::canonicalize(target)?;
    let meta = fs::metadata(&canonical)?;
    if meta.is_file() {
        let dir = canonical
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/"));
        Ok(Root {
            dir,
            single: Some(canonical),
        })
    } else {
        Ok(Root {
            dir: canonical,
            single: None,
        })
    }
}

/// Path relative to `root`, normalized to forward slashes and no leading `./`.
pub fn relative(root: &Path, path: &Path) -> PathBuf {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let mut out = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => out.push(".."),
            Component::Normal(p) => out.push(p),
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

/// Deterministic ordering: raw bytes of the relative path.
pub fn cmp_path(a: &Path, b: &Path) -> std::cmp::Ordering {
    a.as_os_str()
        .as_encoded_bytes()
        .cmp(b.as_os_str().as_encoded_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_cur_dir() {
        let r = Path::new("/a");
        assert_eq!(
            relative(r, Path::new("/a/./b/c.rs")),
            PathBuf::from("b/c.rs")
        );
    }

    #[test]
    fn orders_by_bytes() {
        let mut v = vec![
            PathBuf::from("b.rs"),
            PathBuf::from("A.rs"),
            PathBuf::from("a.rs"),
        ];
        v.sort_by(|a, b| cmp_path(a, b));
        assert_eq!(
            v,
            vec![
                PathBuf::from("A.rs"),
                PathBuf::from("a.rs"),
                PathBuf::from("b.rs")
            ]
        );
    }
}
