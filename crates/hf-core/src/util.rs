use std::cmp::Ordering;
use std::path::Path;

/// Parses "8.3.14" / "v22.1.0" into numeric components.
pub fn version_parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(|c: char| c == '.' || c == '-')
        .map_while(|p| p.parse::<u64>().ok())
        .collect()
}

pub fn version_cmp(a: &str, b: &str) -> Ordering {
    version_parts(a).cmp(&version_parts(b))
}

/// "8.3.14" -> "8.3"
pub fn minor_of(v: &str) -> String {
    let p = version_parts(v);
    match p.as_slice() {
        [a, b, ..] => format!("{a}.{b}"),
        [a] => format!("{a}"),
        _ => v.to_string(),
    }
}

/// "22.1.0" -> "22"
pub fn major_of(v: &str) -> String {
    version_parts(v).first().map(|m| m.to_string()).unwrap_or_else(|| v.to_string())
}

/// Does `version` satisfy the loose spec (`"8"`, `"8.3"`, `"8.3.14"`, `"v20"`)?
pub fn matches_spec(version: &str, spec: &str) -> bool {
    let s = version_parts(spec);
    let v = version_parts(version);
    !s.is_empty() && v.len() >= s.len() && v[..s.len()] == s[..]
}

/// Highest version in `list` satisfying `spec`.
pub fn best_match(list: &[String], spec: &str) -> Option<String> {
    let mut m: Vec<&String> = list.iter().filter(|v| matches_spec(v, spec)).collect();
    m.sort_by(|a, b| version_cmp(a, b));
    m.last().map(|s| s.to_string())
}

/// Sorted (descending) list of subdirectory names in `dir`.
pub fn list_version_dirs(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !n.starts_with('.') && !n.ends_with(".partial"))
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| version_cmp(b, a));
    out
}

/// Path with forward slashes (nginx & ini files are happier with these).
pub fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

pub fn path_eq_prefix(child: &Path, parent: &Path) -> bool {
    let c = child.to_string_lossy().replace('\\', "/").to_lowercase();
    let p = parent.to_string_lossy().replace('\\', "/").to_lowercase();
    let p = p.trim_end_matches('/');
    c == p || c.starts_with(&format!("{p}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(minor_of("8.3.14"), "8.3");
        assert_eq!(major_of("v22.1.0"), "22");
        assert!(matches_spec("8.3.14", "8.3"));
        assert!(!matches_spec("8.30.1", "8.3"));
        assert!(matches_spec("22.1.0", "v22"));
        let l = vec!["8.3.1".to_string(), "8.3.14".into(), "8.2.9".into()];
        assert_eq!(best_match(&l, "8.3").as_deref(), Some("8.3.14"));
        assert!(path_eq_prefix(Path::new("C:\\a\\b\\c"), Path::new("c:/A/b")));
        assert!(!path_eq_prefix(Path::new("C:\\a\\bc"), Path::new("c:/a/b")));
    }
}
