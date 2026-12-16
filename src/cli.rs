use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    name = "localgitstats",
    version,
    about = "Recursively scan local Git repositories and generate LOC & commit history SVG charts."
)]
pub struct Cli {
    /// Root folder to recursively search for Git repositories (default: ~/Documents)
    #[arg(value_name = "ROOT")]
    pub root: Option<PathBuf>,

    /// Output directory for generated SVG charts and summary files
    #[arg(short, long, default_value = "stats-output")]
    pub out: PathBuf,

    /// Author email to match (repeatable; defaults to local git config user.email)
    #[arg(long = "email")]
    pub emails: Vec<String>,

    /// Author name to match (repeatable; exact case-insensitive match)
    #[arg(long = "name")]
    pub names: Vec<String>,

    /// GitHub username to match noreply emails (<handle>@users.noreply.github.com)
    #[arg(long = "github-user")]
    pub github_users: Vec<String>,

    /// Do not load default user.email from local git config
    #[arg(long)]
    pub no_default_author: bool,

    /// Number of top file extensions to show individually in stacked charts
    #[arg(long, default_value_t = 8)]
    pub top_ext: usize,

    /// Additional file extensions to exclude (repeatable, e.g. --exclude-ext csv)
    #[arg(long = "exclude-ext")]
    pub exclude_exts: Vec<String>,

    /// Additional directory names to skip during repo discovery (repeatable)
    #[arg(long = "exclude-dir")]
    pub exclude_dirs: Vec<String>,

    /// Include merge commits (excluded by default to avoid double-counting)
    #[arg(long)]
    pub include_merges: bool,

    /// Only scan HEAD instead of all branches/tags
    #[arg(long)]
    pub head_only: bool,

    /// Only include commits on or after this date (YYYY-MM-DD)
    #[arg(long)]
    pub since: Option<String>,

    /// Only include commits on or before this date (YYYY-MM-DD)
    #[arg(long)]
    pub until: Option<String>,

    /// Number of parallel worker threads (defaults to available CPU cores)
    #[arg(short, long)]
    pub jobs: Option<usize>,

    /// Also export aggregated statistics as JSON (stats.json)
    #[arg(long)]
    pub json: bool,

    /// Also write a Markdown summary report (report.md) in the output directory
    #[arg(long)]
    pub report: bool,

    /// Also fetch merged GitHub PR counts (monthly & yearly) via `gh api`
    #[arg(long)]
    pub merged_prs: bool,

    /// Hide the matched author email/name from generated charts and reports
    #[arg(long)]
    pub redact_author: bool,

    /// Print verbose discovery and scanning details
    #[arg(short, long)]
    pub verbose: bool,
}

impl Cli {
    pub fn resolve_root(&self) -> PathBuf {
        if let Some(root) = &self.root {
            return expand_tilde(root);
        }
        if let Some(docs) = dirs::document_dir() {
            return docs;
        }
        if let Some(home) = dirs::home_dir() {
            return home.join("Documents");
        }
        PathBuf::from(".")
    }
}

fn expand_tilde(path: &PathBuf) -> PathBuf {
    let Some(s) = path.to_str() else {
        return path.clone();
    };
    if s == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    } else if let Some(rest) = s.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    path.clone()
}
