use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use rayon::prelude::*;
use walkdir::{DirEntry, WalkDir};

const DEFAULT_PRUNED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".cargo",
    ".rustup",
    ".gradle",
    ".cache",
    "dist",
    "build",
    "vendor",
    ".Trash",
    ".idea",
    ".dart_tool",
    ".pub-cache",
    "Pods",
    ".next",
    ".nuxt",
];

pub fn discover_repos(root: &Path, extra_exclude_dirs: &[String]) -> Result<Vec<PathBuf>> {
    if !root.exists() {
        anyhow::bail!("Root directory does not exist: {}", root.display());
    }

    let mut pruned: HashSet<String> = DEFAULT_PRUNED_DIRS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for dir in extra_exclude_dirs {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            pruned.insert(trimmed.to_string());
        }
    }

    let mut candidates = Vec::new();
    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| should_descend(entry, root, &pruned));

    for entry in walker.flatten() {
        if !entry.file_type().is_dir() {
            continue;
        }
        let path = entry.path();
        if path.join(".git").exists() {
            candidates.push(path.to_path_buf());
        }
    }

    // Resolve canonical git-common-dir in parallel to deduplicate linked worktrees.
    let resolved: Vec<(PathBuf, PathBuf)> = candidates
        .into_par_iter()
        .filter_map(|repo_path| {
            let common = resolve_git_common_dir(&repo_path).unwrap_or_else(|| repo_path.clone());
            Some((common, repo_path))
        })
        .collect();

    let mut by_common: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for (common, repo_path) in resolved {
        by_common
            .entry(common)
            .and_modify(|existing| {
                if repo_path.as_os_str().len() < existing.as_os_str().len() {
                    *existing = repo_path.clone();
                }
            })
            .or_insert(repo_path);
    }

    let mut repos: Vec<PathBuf> = by_common.into_values().collect();
    repos.sort();
    Ok(repos)
}

fn should_descend(entry: &DirEntry, root: &Path, pruned: &HashSet<String>) -> bool {
    if entry.path() == root {
        return true;
    }
    if !entry.file_type().is_dir() {
        return true;
    }
    let Some(name) = entry.file_name().to_str() else {
        return true;
    };
    !pruned.contains(name)
}

fn resolve_git_common_dir(repo: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .with_context(|| format!("failed to run git rev-parse in {}", repo.display()))
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    Some(std::fs::canonicalize(&path).unwrap_or(path))
}
