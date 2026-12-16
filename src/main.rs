use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use rayon::prelude::*;

use localgitstats::cli::Cli;
use localgitstats::discover::discover_repos;
use localgitstats::filter::FileFilter;
use localgitstats::git::{ScanOptions, scan_repo};
use localgitstats::github::{aggregate_prs, fetch_merged_prs, resolve_github_users};
use localgitstats::identity::AuthorFilter;
use localgitstats::report::write_outputs;
use localgitstats::stats::aggregate;
use localgitstats::svg::format_commas;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let started = Instant::now();

    if let Some(jobs) = cli.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(jobs.max(1))
            .build_global()?;
    }

    let root = cli.resolve_root();
    let author = AuthorFilter::from_cli(&cli)?;
    let filter = FileFilter::new(&cli.exclude_exts);
    let opts = ScanOptions {
        include_merges: cli.include_merges,
        head_only: cli.head_only,
        since: cli.since.clone(),
        until: cli.until.clone(),
    };

    if cli.verbose {
        eprintln!("Root:   {}", root.display());
        eprintln!("Author: {}", author.describe());
    }

    let repos = discover_repos(&root, &cli.exclude_dirs)?;
    if cli.verbose {
        eprintln!("Discovered {} Git repositories", repos.len());
    }

    let verbose = cli.verbose;
    let repo_results: Vec<(String, Vec<_>)> = repos
        .par_iter()
        .map(|repo| {
            let label = repo
                .strip_prefix(&root)
                .unwrap_or(repo)
                .display()
                .to_string();
            match scan_repo(repo, &author, &filter, &opts) {
                Ok(records) => (label, records),
                Err(err) => {
                    if verbose {
                        eprintln!("warning: skipping {}: {err}", repo.display());
                    }
                    (label, Vec::new())
                }
            }
        })
        .collect();

    let author_label = if cli.redact_author {
        "local git profile".to_string()
    } else {
        author.describe()
    };

    let mut stats = aggregate(
        author_label,
        root.display().to_string(),
        repo_results,
        cli.top_ext,
    );

    if cli.merged_prs {
        let gh_users = resolve_github_users(&cli.github_users)?;
        let pr_records = fetch_merged_prs(
            &gh_users,
            cli.since.as_deref(),
            cli.until.as_deref(),
            cli.verbose,
        )?;
        let pr_author_label = if cli.redact_author {
            "GitHub profile".to_string()
        } else {
            gh_users
                .iter()
                .map(|u| format!("@{u}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        stats.merged_prs = Some(aggregate_prs(pr_author_label, pr_records));
    }

    write_outputs(&stats, &cli.out, cli.json, cli.report)?;

    println!(
        "Scanned {} repos ({} matched) in {:.2}s",
        stats.repos_discovered,
        stats.repos_with_commits,
        started.elapsed().as_secs_f64()
    );
    println!("Author:       {}", stats.author_description);
    println!(
        "Date range:   {} to {}",
        stats.first_commit_date.as_deref().unwrap_or("n/a"),
        stats.last_commit_date.as_deref().unwrap_or("n/a")
    );
    println!("Commits:      {}", format_commas(stats.total_commits));
    println!("Written LOC:  {}", format_commas(stats.total_loc));
    if let Some(prs) = &stats.merged_prs {
        println!(
            "Merged PRs:   {} ({} to {})",
            format_commas(prs.total_merged_prs),
            prs.first_merged_date.as_deref().unwrap_or("n/a"),
            prs.last_merged_date.as_deref().unwrap_or("n/a")
        );
    }
    println!("Output dir:   {}", cli.out.display());

    if !stats.extensions.is_empty() {
        println!("\nTop extensions:");
        for ext in stats.extensions.iter().take(cli.top_ext.max(1)) {
            println!(
                "  {:<12} {:>10} LOC ({:>5.1}%)",
                ext.extension,
                format_commas(ext.loc),
                ext.share_pct
            );
        }
    }

    Ok(())
}
