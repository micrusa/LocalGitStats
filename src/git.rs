use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use crate::filter::FileFilter;
use crate::identity::AuthorFilter;

#[derive(Debug, Clone)]
pub struct CommitRecord {
    pub sha: String,
    pub timestamp: i64,
    pub ext_loc: Vec<(String, u64)>,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub include_merges: bool,
    pub head_only: bool,
    pub since: Option<String>,
    pub until: Option<String>,
}

pub fn scan_repo(
    repo: &Path,
    author: &AuthorFilter,
    filter: &FileFilter,
    opts: &ScanOptions,
) -> Result<Vec<CommitRecord>> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).arg("log");

    if opts.head_only {
        cmd.arg("HEAD");
    } else {
        cmd.args(["--all", "--exclude=refs/stash"]);
    }

    if !opts.include_merges {
        cmd.arg("--no-merges");
    }

    cmd.args([
        "--root",
        "--numstat",
        "-z",
        "--find-renames=50%",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--regexp-ignore-case",
        "--fixed-strings",
    ]);

    for pat in author.git_prefilters() {
        cmd.arg(format!("--author={pat}"));
    }

    if let Some(since) = &opts.since {
        cmd.arg(format!("--since={since}"));
    }
    if let Some(until) = &opts.until {
        cmd.arg(format!("--until={until}"));
    }

    cmd.arg("--format=%x1e%H%x1f%aN%x1f%aE%x1f%at%x00");
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .with_context(|| format!("failed to spawn git log in {}", repo.display()))?;

    let stdout = child
        .stdout
        .take()
        .context("failed to capture git log stdout")?;
    let mut stderr = child
        .stderr
        .take()
        .context("failed to capture git log stderr")?;

    let records = parse_git_log_stream(BufReader::new(stdout), author, filter)?;

    let mut stderr_buf = String::new();
    let _ = stderr.read_to_string(&mut stderr_buf);

    let status = child.wait()?;
    if !status.success() {
        // Empty repositories (no commits yet) or repos with no matching refs exit 128.
        let lower = stderr_buf.to_lowercase();
        if lower.contains("does not have any commits yet")
            || lower.contains("ambiguous argument 'head'")
            || lower.contains("bad default revision")
        {
            return Ok(Vec::new());
        }
        anyhow::bail!(
            "git log failed in {} ({}): {}",
            repo.display(),
            status,
            stderr_buf.trim()
        );
    }

    Ok(records)
}

pub fn parse_git_log_stream<R: BufRead>(
    mut reader: R,
    author: &AuthorFilter,
    filter: &FileFilter,
) -> Result<Vec<CommitRecord>> {
    let mut records = Vec::new();
    let mut current: Option<(String, i64, HashMap<String, u64>, bool)> = None;
    let mut buf = Vec::with_capacity(512);

    while read_nul_token(&mut reader, &mut buf)? {
        let trimmed = trim_leading_newlines(&buf);
        if trimmed.is_empty() {
            continue;
        }

        if trimmed[0] == 0x1e {
            flush_commit(&mut current, &mut records);
            let header = &trimmed[1..];
            let mut fields = header.split(|&b| b == 0x1f);
            let sha = fields
                .next()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let name = fields
                .next()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let email = fields
                .next()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let ts = fields
                .next()
                .and_then(|b| std::str::from_utf8(b).ok())
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(0);

            let matched = !sha.is_empty() && author.matches(&name, &email);
            current = Some((sha, ts, HashMap::new(), matched));
            continue;
        }

        // Numstat entry: `<added>\t<deleted>\t<path>` or `<added>\t<deleted>\t` (followed by old_path\0new_path\0)
        let mut parts = trimmed.splitn(3, |&b| b == b'\t');
        let Some(added_bytes) = parts.next() else {
            continue;
        };
        let Some(_deleted_bytes) = parts.next() else {
            continue;
        };
        let Some(path_bytes) = parts.next() else {
            continue;
        };

        let is_rename = path_bytes.is_empty();
        let effective_path = if is_rename {
            let mut old_buf = Vec::new();
            let mut new_buf = Vec::new();
            if !read_nul_token(&mut reader, &mut old_buf)? {
                break;
            }
            if !read_nul_token(&mut reader, &mut new_buf)? {
                break;
            }
            String::from_utf8_lossy(&new_buf).into_owned()
        } else {
            String::from_utf8_lossy(path_bytes).into_owned()
        };

        let Some((_, _, ext_map, matched)) = current.as_mut() else {
            continue;
        };
        if !*matched || added_bytes == b"-" {
            continue;
        }
        let Ok(added_str) = std::str::from_utf8(added_bytes) else {
            continue;
        };
        let Ok(added) = added_str.parse::<u64>() else {
            continue;
        };
        if added == 0 {
            continue;
        }
        if let Some(ext) = filter.classify(&effective_path) {
            *ext_map.entry(ext).or_insert(0) += added;
        }
    }

    flush_commit(&mut current, &mut records);
    Ok(records)
}

fn flush_commit(
    current: &mut Option<(String, i64, HashMap<String, u64>, bool)>,
    records: &mut Vec<CommitRecord>,
) {
    if let Some((sha, timestamp, ext_map, matched)) = current.take() {
        if matched {
            records.push(CommitRecord {
                sha,
                timestamp,
                ext_loc: ext_map.into_iter().collect(),
            });
        }
    }
}

fn trim_leading_newlines(bytes: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == b'\n' || bytes[i] == b'\r') {
        i += 1;
    }
    &bytes[i..]
}

fn read_nul_token<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>) -> Result<bool> {
    buf.clear();
    let n = reader.read_until(0, buf)?;
    if n == 0 {
        return Ok(false);
    }
    if buf.last() == Some(&0) {
        buf.pop();
    }
    Ok(true)
}
