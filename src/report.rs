use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::stats::AggregatedStats;
use crate::svg::{format_commas, render_bar_chart, render_stacked_bar_chart};

pub fn write_outputs(
    stats: &AggregatedStats,
    out_dir: &Path,
    write_json: bool,
    write_report: bool,
) -> Result<()> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create output directory {}", out_dir.display()))?;

    let range = match (&stats.first_commit_date, &stats.last_commit_date) {
        (Some(a), Some(b)) => format!("{a} to {b}"),
        _ => "no commits".to_string(),
    };

    let loc_sub = format!(
        "{} • {} • {} total written LOC across {} repos",
        stats.author_description,
        range,
        format_commas(stats.total_loc),
        stats.repos_with_commits
    );
    let commits_sub = format!(
        "{} • {} • {} total commits across {} repos",
        stats.author_description,
        range,
        format_commas(stats.total_commits),
        stats.repos_with_commits
    );

    let mut files: Vec<(&str, String)> = vec![
        (
            "loc_weekly.svg",
            render_bar_chart(
                &stats.loc_weekly,
                "Written LOC per Week",
                &loc_sub,
                "Written LOC",
                "#2563eb",
            ),
        ),
        (
            "loc_monthly.svg",
            render_bar_chart(
                &stats.loc_monthly,
                "Written LOC per Month",
                &loc_sub,
                "Written LOC",
                "#2563eb",
            ),
        ),
        (
            "loc_yearly.svg",
            render_bar_chart(
                &stats.loc_yearly,
                "Written LOC per Year",
                &loc_sub,
                "Written LOC",
                "#2563eb",
            ),
        ),
        (
            "loc_by_ext_weekly.svg",
            render_stacked_bar_chart(
                &stats.loc_by_ext_weekly,
                "Written LOC by Extension per Week",
                &loc_sub,
                "Written LOC",
            ),
        ),
        (
            "loc_by_ext_monthly.svg",
            render_stacked_bar_chart(
                &stats.loc_by_ext_monthly,
                "Written LOC by Extension per Month",
                &loc_sub,
                "Written LOC",
            ),
        ),
        (
            "loc_by_ext_yearly.svg",
            render_stacked_bar_chart(
                &stats.loc_by_ext_yearly,
                "Written LOC by Extension per Year",
                &loc_sub,
                "Written LOC",
            ),
        ),
        (
            "commits_weekly.svg",
            render_bar_chart(
                &stats.commits_weekly,
                "Commits per Week",
                &commits_sub,
                "Commits",
                "#0d9488",
            ),
        ),
        (
            "commits_monthly.svg",
            render_bar_chart(
                &stats.commits_monthly,
                "Commits per Month",
                &commits_sub,
                "Commits",
                "#0d9488",
            ),
        ),
        (
            "commits_yearly.svg",
            render_bar_chart(
                &stats.commits_yearly,
                "Commits per Year",
                &commits_sub,
                "Commits",
                "#0d9488",
            ),
        ),
    ];

    if let Some(prs) = &stats.merged_prs {
        let pr_range = match (&prs.first_merged_date, &prs.last_merged_date) {
            (Some(a), Some(b)) => format!("{a} to {b}"),
            _ => "no merged PRs".to_string(),
        };
        let pr_sub = format!(
            "{} • {} • {} total merged PRs",
            prs.author_description,
            pr_range,
            format_commas(prs.total_merged_prs)
        );
        files.push((
            "prs_monthly.svg",
            render_bar_chart(
                &prs.prs_monthly,
                "Merged PRs per Month",
                &pr_sub,
                "Merged PRs",
                "#7c3aed",
            ),
        ));
        files.push((
            "prs_yearly.svg",
            render_bar_chart(
                &prs.prs_yearly,
                "Merged PRs per Year",
                &pr_sub,
                "Merged PRs",
                "#7c3aed",
            ),
        ));
    }

    for (name, content) in files {
        let path = out_dir.join(name);
        fs::write(&path, content)
            .with_context(|| format!("failed to write {}", path.display()))?;
    }

    if write_json {
        let json_path = out_dir.join("stats.json");
        let payload = serde_json::to_string_pretty(stats)?;
        fs::write(&json_path, payload)
            .with_context(|| format!("failed to write {}", json_path.display()))?;
    }

    if write_report {
        let report_path = out_dir.join("report.md");
        fs::write(&report_path, build_markdown_summary(stats))
            .with_context(|| format!("failed to write {}", report_path.display()))?;
    }

    Ok(())
}

fn build_markdown_summary(stats: &AggregatedStats) -> String {
    let mut md = String::new();
    let _ = writeln!(md, "# Git Stats Report\n");
    let _ = writeln!(md, "- **Profile:** `{}`", stats.author_description);
    let _ = writeln!(
        md,
        "- **Date range:** {} to {}",
        stats.first_commit_date.as_deref().unwrap_or("n/a"),
        stats.last_commit_date.as_deref().unwrap_or("n/a")
    );
    let _ = writeln!(
        md,
        "- **Repositories:** {} with matching commits ({} discovered)",
        stats.repos_with_commits, stats.repos_discovered
    );
    let _ = writeln!(
        md,
        "- **Total commits:** {}",
        format_commas(stats.total_commits)
    );
    let _ = writeln!(
        md,
        "- **Total written LOC:** {}\n",
        format_commas(stats.total_loc)
    );

    let _ = writeln!(md, "## Written LOC\n");
    let _ = writeln!(md, "![Written LOC per Year](./loc_yearly.svg)\n");
    let _ = writeln!(md, "![Written LOC per Month](./loc_monthly.svg)\n");
    let _ = writeln!(md, "![Written LOC per Week](./loc_weekly.svg)\n");

    let _ = writeln!(md, "## Written LOC by Extension\n");
    let _ = writeln!(
        md,
        "![Written LOC by Extension per Year](./loc_by_ext_yearly.svg)\n"
    );
    let _ = writeln!(
        md,
        "![Written LOC by Extension per Month](./loc_by_ext_monthly.svg)\n"
    );
    let _ = writeln!(
        md,
        "![Written LOC by Extension per Week](./loc_by_ext_weekly.svg)\n"
    );

    let _ = writeln!(md, "## Commits\n");
    let _ = writeln!(md, "![Commits per Year](./commits_yearly.svg)\n");
    let _ = writeln!(md, "![Commits per Month](./commits_monthly.svg)\n");
    let _ = writeln!(md, "![Commits per Week](./commits_weekly.svg)\n");

    if let Some(prs) = &stats.merged_prs {
        let _ = writeln!(md, "## Merged Pull Requests\n");
        let _ = writeln!(
            md,
            "- **Total merged PRs:** {}\n",
            format_commas(prs.total_merged_prs)
        );
        let _ = writeln!(md, "![Merged PRs per Year](./prs_yearly.svg)\n");
        let _ = writeln!(md, "![Merged PRs per Month](./prs_monthly.svg)\n");
    }

    if !stats.extensions.is_empty() {
        let _ = writeln!(md, "## Top Extensions\n");
        let _ = writeln!(md, "| Extension | Written LOC | Share |");
        let _ = writeln!(md, "| --- | ---: | ---: |");
        for ext in stats.extensions.iter().take(15) {
            let _ = writeln!(
                md,
                "| `{}` | {} | {:.1}% |",
                ext.extension,
                format_commas(ext.loc),
                ext.share_pct
            );
        }
        md.push('\n');
    }

    md
}
