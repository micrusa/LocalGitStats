use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::process::Command;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::stats::TimeSeries;

const SEARCH_MAX_RESULTS: u64 = 1000;
const PER_PAGE: u64 = 100;

#[derive(Debug, Clone)]
pub struct MergedPrRecord {
    pub id: u64,
    pub merged_date: NaiveDate,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrStats {
    pub author_description: String,
    pub total_merged_prs: u64,
    pub first_merged_date: Option<String>,
    pub last_merged_date: Option<String>,
    pub prs_monthly: TimeSeries,
    pub prs_yearly: TimeSeries,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    total_count: u64,
    #[serde(default)]
    incomplete_results: bool,
    #[serde(default)]
    items: Vec<SearchItem>,
}

#[derive(Debug, Deserialize)]
struct SearchItem {
    id: u64,
    pull_request: Option<PullRequestRef>,
    created_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PullRequestRef {
    merged_at: Option<String>,
}

pub fn resolve_github_users(cli_users: &[String]) -> Result<Vec<String>> {
    let mut users = BTreeSet::new();
    for u in cli_users {
        let trimmed = u.trim().trim_start_matches('@');
        if !trimmed.is_empty() {
            users.insert(trimmed.to_string());
        }
    }

    if !users.is_empty() {
        return Ok(users.into_iter().collect());
    }

    let output = Command::new("gh")
        .args(["api", "user", "--jq", ".login"])
        .output()
        .context("failed to run `gh api user` (is GitHub CLI `gh` installed?)")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "failed to resolve GitHub username via `gh api user` (run `gh auth login` or pass --github-user): {}",
            stderr.trim()
        );
    }

    let login = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if login.is_empty() {
        bail!("`gh api user` returned an empty login; pass --github-user explicitly");
    }

    Ok(vec![login])
}

pub fn fetch_merged_prs(
    users: &[String],
    since: Option<&str>,
    until: Option<&str>,
    verbose: bool,
) -> Result<Vec<MergedPrRecord>> {
    let since_date = match since {
        Some(s) => Some(
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .with_context(|| format!("invalid --since date '{s}' (expected YYYY-MM-DD)"))?,
        ),
        None => None,
    };
    let until_date = match until {
        Some(s) => Some(
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .with_context(|| format!("invalid --until date '{s}' (expected YYYY-MM-DD)"))?,
        ),
        None => None,
    };

    let mut seen_ids = HashSet::new();
    let mut records = Vec::new();

    for user in users {
        let base_query = format!("is:pr is:merged author:{user}");
        fetch_range(
            &base_query,
            since_date,
            until_date,
            &mut seen_ids,
            &mut records,
            verbose,
        )?;
    }

    Ok(records)
}

fn fetch_range(
    base_query: &str,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    seen_ids: &mut HashSet<u64>,
    records: &mut Vec<MergedPrRecord>,
    verbose: bool,
) -> Result<()> {
    let query = build_query(base_query, start, end);
    let first_page = run_search_issues(&query, PER_PAGE, 1, None, None)?;

    if verbose {
        eprintln!(
            "gh search/issues ({query}): {} total{}",
            first_page.total_count,
            if first_page.incomplete_results {
                " [incomplete]"
            } else {
                ""
            }
        );
    }

    if first_page.total_count == 0 {
        return Ok(());
    }

    if first_page.total_count > SEARCH_MAX_RESULTS {
        let resolved_start = match start {
            Some(d) => d,
            None => find_earliest_date(base_query)?.unwrap_or_else(|| {
                NaiveDate::from_ymd_opt(2008, 1, 1).expect("valid constant date")
            }),
        };
        let resolved_end = end.unwrap_or_else(|| Utc::now().date_naive());

        if resolved_start < resolved_end {
            let span_days = (resolved_end - resolved_start).num_days();
            let mid = resolved_start + Duration::days(span_days / 2);
            fetch_range(
                base_query,
                Some(resolved_start),
                Some(mid),
                seen_ids,
                records,
                verbose,
            )?;
            let next_start = mid + Duration::days(1);
            if next_start <= resolved_end {
                fetch_range(
                    base_query,
                    Some(next_start),
                    Some(resolved_end),
                    seen_ids,
                    records,
                    verbose,
                )?;
            }
            return Ok(());
        }
    }

    collect_items(first_page.items, seen_ids, records);

    let total_pages = first_page
        .total_count
        .div_ceil(PER_PAGE)
        .min(SEARCH_MAX_RESULTS / PER_PAGE);
    for page in 2..=total_pages {
        let resp = run_search_issues(&query, PER_PAGE, page, None, None)?;
        if resp.items.is_empty() {
            break;
        }
        collect_items(resp.items, seen_ids, records);
    }

    Ok(())
}

fn find_earliest_date(base_query: &str) -> Result<Option<NaiveDate>> {
    let resp = run_search_issues(base_query, 1, 1, Some("created"), Some("asc"))?;
    let Some(item) = resp.items.first() else {
        return Ok(None);
    };
    let ts = item
        .pull_request
        .as_ref()
        .and_then(|pr| pr.merged_at.as_deref())
        .or(item.created_at.as_deref());
    Ok(ts.and_then(parse_rfc3339_date))
}

fn build_query(base_query: &str, start: Option<NaiveDate>, end: Option<NaiveDate>) -> String {
    match (start, end) {
        (Some(s), Some(e)) => format!(
            "{base_query} merged:{}..{}",
            s.format("%Y-%m-%d"),
            e.format("%Y-%m-%d")
        ),
        (Some(s), None) => format!("{base_query} merged:>={}", s.format("%Y-%m-%d")),
        (None, Some(e)) => format!("{base_query} merged:<={}", e.format("%Y-%m-%d")),
        (None, None) => base_query.to_string(),
    }
}

fn run_search_issues(
    query: &str,
    per_page: u64,
    page: u64,
    sort: Option<&str>,
    order: Option<&str>,
) -> Result<SearchResponse> {
    let mut cmd = Command::new("gh");
    cmd.args([
        "api",
        "-X",
        "GET",
        "search/issues",
        "-f",
        &format!("q={query}"),
        "-f",
        &format!("per_page={per_page}"),
        "-f",
        &format!("page={page}"),
    ]);
    if let Some(s) = sort {
        cmd.args(["-f", &format!("sort={s}")]);
    }
    if let Some(o) = order {
        cmd.args(["-f", &format!("order={o}")]);
    }

    let output = cmd
        .output()
        .context("failed to execute `gh api search/issues`")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("`gh api search/issues` failed: {}", stderr.trim());
    }

    serde_json::from_slice(&output.stdout)
        .context("failed to parse JSON response from `gh api search/issues`")
}

fn collect_items(
    items: Vec<SearchItem>,
    seen_ids: &mut HashSet<u64>,
    records: &mut Vec<MergedPrRecord>,
) {
    for item in items {
        if !seen_ids.insert(item.id) {
            continue;
        }
        let Some(merged_at) = item.pull_request.and_then(|pr| pr.merged_at) else {
            continue;
        };
        let Some(merged_date) = parse_rfc3339_date(&merged_at) else {
            continue;
        };
        records.push(MergedPrRecord {
            id: item.id,
            merged_date,
        });
    }
}

fn parse_rfc3339_date(ts: &str) -> Option<NaiveDate> {
    DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|dt| dt.with_timezone(&Utc).date_naive())
}

pub fn aggregate_prs(author_description: String, records: Vec<MergedPrRecord>) -> PrStats {
    let mut seen_ids = HashSet::new();
    let mut monthly: BTreeMap<(i32, u32), u64> = BTreeMap::new();
    let mut yearly: BTreeMap<i32, u64> = BTreeMap::new();

    let mut total_merged_prs: u64 = 0;
    let mut min_date: Option<NaiveDate> = None;
    let mut max_date: Option<NaiveDate> = None;

    for rec in records {
        if !seen_ids.insert(rec.id) {
            continue;
        }
        let date = rec.merged_date;
        min_date = Some(match min_date {
            Some(d) => d.min(date),
            None => date,
        });
        max_date = Some(match max_date {
            Some(d) => d.max(date),
            None => date,
        });
        total_merged_prs += 1;
        *monthly.entry((date.year(), date.month())).or_insert(0) += 1;
        *yearly.entry(date.year()).or_insert(0) += 1;
    }

    let (prs_monthly, prs_yearly) = match (min_date, max_date) {
        (Some(start), Some(end)) => {
            let mut m_labels = Vec::new();
            let mut m_values = Vec::new();
            let mut y = start.year();
            let mut m = start.month();
            let end_key = (end.year(), end.month());
            loop {
                m_labels.push(format!("{y:04}-{m:02}"));
                m_values.push(*monthly.get(&(y, m)).unwrap_or(&0));
                if (y, m) >= end_key {
                    break;
                }
                if m == 12 {
                    y += 1;
                    m = 1;
                } else {
                    m += 1;
                }
            }

            let y_keys: Vec<i32> = (start.year()..=end.year()).collect();
            let y_labels = y_keys.iter().map(|yr| format!("{yr:04}")).collect();
            let y_values = y_keys
                .iter()
                .map(|yr| *yearly.get(yr).unwrap_or(&0))
                .collect();

            (
                TimeSeries {
                    labels: m_labels,
                    values: m_values,
                },
                TimeSeries {
                    labels: y_labels,
                    values: y_values,
                },
            )
        }
        _ => (
            TimeSeries {
                labels: Vec::new(),
                values: Vec::new(),
            },
            TimeSeries {
                labels: Vec::new(),
                values: Vec::new(),
            },
        ),
    };

    PrStats {
        author_description,
        total_merged_prs,
        first_merged_date: min_date.map(|d| d.format("%Y-%m-%d").to_string()),
        last_merged_date: max_date.map(|d| d.format("%Y-%m-%d").to_string()),
        prs_monthly,
        prs_yearly,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_response_and_aggregates_monthly_yearly_with_gap_fill() {
        let payload = r#"{
            "total_count": 3,
            "incomplete_results": false,
            "items": [
                {"id": 1, "pull_request": {"merged_at": "2024-11-05T10:00:00Z"}},
                {"id": 1, "pull_request": {"merged_at": "2024-11-05T10:00:00Z"}},
                {"id": 2, "pull_request": {"merged_at": "2024-11-20T15:30:00Z"}},
                {"id": 3, "pull_request": {"merged_at": "2025-01-03T08:00:00Z"}}
            ]
        }"#;

        let resp: SearchResponse = serde_json::from_str(payload).unwrap();
        let mut seen = HashSet::new();
        let mut records = Vec::new();
        collect_items(resp.items, &mut seen, &mut records);

        let stats = aggregate_prs("@octocat".to_string(), records);
        assert_eq!(stats.total_merged_prs, 3);
        assert_eq!(stats.first_merged_date.as_deref(), Some("2024-11-05"));
        assert_eq!(stats.last_merged_date.as_deref(), Some("2025-01-03"));
        assert_eq!(
            stats.prs_monthly.labels,
            vec!["2024-11", "2024-12", "2025-01"]
        );
        assert_eq!(stats.prs_monthly.values, vec![2, 0, 1]);
        assert_eq!(stats.prs_yearly.labels, vec!["2024", "2025"]);
        assert_eq!(stats.prs_yearly.values, vec![2, 1]);
    }
}
