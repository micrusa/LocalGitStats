use std::collections::BTreeSet;
use std::process::Command;

use anyhow::{Result, bail};

use crate::cli::Cli;

#[derive(Debug, Clone)]
pub struct AuthorFilter {
    emails: BTreeSet<String>,
    names: BTreeSet<String>,
    github_handles: BTreeSet<String>,
}

impl AuthorFilter {
    pub fn from_cli(cli: &Cli) -> Result<Self> {
        let mut emails = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut github_handles = BTreeSet::new();

        for email in &cli.emails {
            let norm = normalize(email);
            if !norm.is_empty() {
                if let Some(handle) = extract_github_noreply_handle(&norm) {
                    github_handles.insert(handle);
                }
                emails.insert(norm);
            }
        }

        for name in &cli.names {
            let norm = normalize(name);
            if !norm.is_empty() {
                names.insert(norm);
            }
        }

        for handle in &cli.github_users {
            let norm = normalize(handle);
            if !norm.is_empty() {
                github_handles.insert(norm);
            }
        }

        if !cli.no_default_author {
            for email in git_config_get_all("user.email") {
                let norm = normalize(&email);
                if !norm.is_empty() {
                    if let Some(handle) = extract_github_noreply_handle(&norm) {
                        github_handles.insert(handle);
                    }
                    emails.insert(norm);
                }
            }
            if emails.is_empty() && names.is_empty() && github_handles.is_empty() {
                for name in git_config_get_all("user.name") {
                    let norm = normalize(&name);
                    if !norm.is_empty() {
                        names.insert(norm);
                    }
                }
            }
        }

        if emails.is_empty() && names.is_empty() && github_handles.is_empty() {
            bail!(
                "No author identity configured. Set `git config --global user.email` or pass --email / --name / --github-user."
            );
        }

        Ok(Self {
            emails,
            names,
            github_handles,
        })
    }

    pub fn from_explicit(emails: &[&str], names: &[&str], github_handles: &[&str]) -> Self {
        Self {
            emails: emails.iter().map(|s| normalize(s)).collect(),
            names: names.iter().map(|s| normalize(s)).collect(),
            github_handles: github_handles.iter().map(|s| normalize(s)).collect(),
        }
    }

    /// Patterns passed to `git log --regexp-ignore-case --fixed-strings --author=...`
    /// to skip diffing commits by other authors in large repositories.
    pub fn git_prefilters(&self) -> Vec<String> {
        let mut out = Vec::new();
        for email in &self.emails {
            out.push(email.clone());
        }
        for name in &self.names {
            out.push(name.clone());
        }
        for handle in &self.github_handles {
            out.push(format!("{handle}@users.noreply.github.com"));
        }
        out
    }

    pub fn matches(&self, author_name: &str, author_email: &str) -> bool {
        let email = normalize(author_email);
        if !email.is_empty() && self.emails.contains(&email) {
            return true;
        }
        if let Some(handle) = extract_github_noreply_handle(&email) {
            if self.github_handles.contains(&handle) {
                return true;
            }
        }
        let name = normalize(author_name);
        if !name.is_empty() && self.names.contains(&name) {
            return true;
        }
        false
    }

    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.emails.is_empty() {
            parts.push(self.emails.iter().cloned().collect::<Vec<_>>().join(", "));
        }
        if !self.github_handles.is_empty() {
            let gh = self
                .github_handles
                .iter()
                .map(|h| format!("@{h} (noreply)"))
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(gh);
        }
        if !self.names.is_empty() {
            let ns = self
                .names
                .iter()
                .map(|n| format!("name:{n}"))
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(ns);
        }
        parts.join(" | ")
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase()
}

fn extract_github_noreply_handle(email: &str) -> Option<String> {
    let local = email.strip_suffix("@users.noreply.github.com")?;
    let handle = match local.split_once('+') {
        Some((id, user)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => user,
        _ => local,
    };
    if handle.is_empty() {
        None
    } else {
        Some(handle.to_string())
    }
}

fn git_config_get_all(key: &str) -> Vec<String> {
    let output = Command::new("git")
        .args(["config", "--get-all", key])
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_email_case_insensitive_and_github_noreply() {
        let filter = AuthorFilter::from_explicit(&["Alice@Example.com"], &[], &["octocat"]);
        assert!(filter.matches("Someone", "alice@example.com"));
        assert!(filter.matches("Someone", "ALICE@EXAMPLE.COM"));
        assert!(filter.matches("Octo", "123456+octocat@users.noreply.github.com"));
        assert!(filter.matches("Octo", "octocat@users.noreply.github.com"));
        assert!(!filter.matches("Alice", "bob@example.com"));
        assert!(!filter.matches("Octo", "othercat@users.noreply.github.com"));
    }
}
