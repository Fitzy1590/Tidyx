use crate::error::{AppError, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// `find` is a regex. Without it, `replace` is a template for the whole new name.
/// Tokens: `{name}` stem, `{ext}` extension without dot, `{n}` / `{n:3}` counter (1-based, zero padded).
pub struct Rule {
    pub find: Option<String>,
    pub replace: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Conflict {
    /// Another file in this batch gets the same new name.
    Duplicate,
    /// A file that is not part of the batch already has that name.
    Exists,
    InvalidName,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenamePlan {
    pub from: PathBuf,
    pub to: PathBuf,
    pub changed: bool,
    pub conflict: Option<Conflict>,
}

fn expand(tpl: &str, stem: &str, ext: &str, n: usize) -> String {
    let mut out = String::new();
    let mut rest = tpl;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let tok = &rest[i + 1..i + j];
        match tok {
            "name" => out.push_str(stem),
            "ext" => out.push_str(ext),
            "n" => out.push_str(&n.to_string()),
            t if t.starts_with("n:") => match t[2..].parse::<usize>() {
                Ok(w) => out.push_str(&format!("{n:0w$}")),
                Err(_) => out.push_str(&rest[i..i + j + 1]),
            },
            _ => out.push_str(&rest[i..i + j + 1]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

fn valid(name: &str) -> bool {
    let bad = name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0', ':', '*', '?', '"', '<', '>', '|']) || name.ends_with([' ', '.']);
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    !bad && !reserved
}

/// Previews renames. Names are compared case-insensitively (Windows).
pub fn plan(files: &[PathBuf], rule: &Rule) -> Result<Vec<RenamePlan>> {
    let rx = rule.find.as_deref().map(Regex::new).transpose().map_err(|e| AppError::new("bad_regex", e.to_string()))?;
    let mut n = 0;
    let mut names: Vec<String> = Vec::new();
    let mut out: Vec<RenamePlan> = files
        .iter()
        .map(|p| {
            let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (stem, ext) = match name.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() => (s.to_owned(), e.to_owned()),
                _ => (name.clone(), String::new()),
            };
            let new = match &rx {
                Some(rx) if !rx.is_match(&name) => name.clone(),
                Some(rx) => {
                    n += 1;
                    expand(&rx.replace(&name, rule.replace.as_str()), &stem, &ext, n)
                }
                None => {
                    n += 1;
                    expand(&rule.replace, &stem, &ext, n)
                }
            };
            let plan = RenamePlan { from: p.clone(), to: p.with_file_name(&new), changed: new != name, conflict: None };
            names.push(new);
            plan
        })
        .collect();
    let batch: HashSet<String> = out.iter().map(|p| p.from.to_string_lossy().to_lowercase()).collect();
    let mut seen = HashSet::new();
    for (p, new) in out.iter_mut().zip(&names).filter(|(p, _)| p.changed) {
        // validate the raw string: `with_file_name("../x")` would otherwise hide the separators
        let key = p.to.to_string_lossy().to_lowercase();
        p.conflict = if !valid(new) {
            Some(Conflict::InvalidName)
        } else if !seen.insert(key.clone()) {
            Some(Conflict::Duplicate)
        } else if p.to.symlink_metadata().is_ok() && !batch.contains(&key) {
            Some(Conflict::Exists)
        } else {
            None
        };
    }
    Ok(out)
}

/// Applies a plan. Refuses if any entry conflicts. Uses temporary names so swaps and chains work.
pub fn apply(plans: &[RenamePlan]) -> Result<usize> {
    if let Some(p) = plans.iter().find(|p| p.conflict.is_some()) {
        return Err(AppError::new("conflict", "plan has conflicts").at(&p.to));
    }
    let todo: Vec<&RenamePlan> = plans.iter().filter(|p| p.changed).collect();
    let tmp = |p: &Path, i: usize| p.with_file_name(format!(".tidyx-rename-{i}.tmp"));
    for (i, p) in todo.iter().enumerate() {
        fs::rename(&p.from, tmp(&p.from, i))?;
    }
    for (i, p) in todo.iter().enumerate() {
        fs::rename(tmp(&p.from, i), &p.to)?;
    }
    Ok(todo.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(d: &Path, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|n| { fs::write(d.join(n), n).unwrap(); d.join(n) }).collect()
    }
    fn news(p: &[RenamePlan]) -> Vec<String> {
        p.iter().map(|p| p.to.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn template_tokens() {
        let d = tempfile::tempdir().unwrap();
        let f = paths(d.path(), &["IMG_1.jpg", "IMG_2.jpg"]);
        let p = plan(&f, &Rule { find: None, replace: "trip-{n:3}-{name}.{ext}".into() }).unwrap();
        assert_eq!(news(&p), ["trip-001-IMG_1.jpg", "trip-002-IMG_2.jpg"]);
    }

    #[test]
    fn regex_with_groups_and_counter_only_on_matches() {
        let d = tempfile::tempdir().unwrap();
        let f = paths(d.path(), &["IMG_0412.jpg", "notes.txt", "IMG_0413.JPG"]);
        let p = plan(&f, &Rule { find: Some(r"(?i)^IMG_(\d+)\.(jpe?g)$".into()), replace: "ice-{n:2}.$2".into() }).unwrap();
        assert_eq!(news(&p), ["ice-01.jpg", "notes.txt", "ice-02.JPG"].map(String::from));
        assert!(!p[1].changed);
    }

    #[test]
    fn bad_regex_is_error() {
        assert_eq!(plan(&[], &Rule { find: Some("(".into()), replace: "".into() }).unwrap_err().code, "bad_regex");
    }

    #[test]
    fn detects_conflicts() {
        let d = tempfile::tempdir().unwrap();
        let f = paths(d.path(), &["a.txt", "b.txt", "taken.txt"]);
        let p = plan(&f[..2], &Rule { find: None, replace: "same.txt".into() }).unwrap();
        assert_eq!(p[0].conflict, None);
        assert_eq!(p[1].conflict, Some(Conflict::Duplicate));
        let p = plan(&f[..1], &Rule { find: None, replace: "taken.txt".into() }).unwrap();
        assert_eq!(p[0].conflict, Some(Conflict::Exists));
        let p = plan(&f[..1], &Rule { find: None, replace: "CON.txt".into() }).unwrap();
        assert_eq!(p[0].conflict, Some(Conflict::InvalidName));
        let p = plan(&f[..1], &Rule { find: None, replace: "../x".into() }).unwrap();
        assert_eq!(p[0].conflict, Some(Conflict::InvalidName));
        assert!(apply(&p).is_err());
    }

    #[test]
    fn apply_handles_swap() {
        let d = tempfile::tempdir().unwrap();
        let f = paths(d.path(), &["a.txt", "b.txt"]);
        let plans = vec![
            RenamePlan { from: f[0].clone(), to: f[1].clone(), changed: true, conflict: None },
            RenamePlan { from: f[1].clone(), to: f[0].clone(), changed: true, conflict: None },
        ];
        apply(&plans).unwrap();
        assert_eq!(fs::read_to_string(d.path().join("a.txt")).unwrap(), "b.txt");
        assert_eq!(fs::read_to_string(d.path().join("b.txt")).unwrap(), "a.txt");
    }
}
