use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, IsoWeek, NaiveDate, Utc};
use serde::Serialize;

use crate::git::CommitRecord;
use crate::github::PrStats;

#[derive(Debug, Clone, Serialize)]
pub struct TimeSeries {
    pub labels: Vec<String>,
    pub values: Vec<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StackedTimeSeries {
    pub labels: Vec<String>,
    pub categories: Vec<String>,
    /// series[category_index][bucket_index]
    pub series: Vec<Vec<u64>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtensionSummary {
    pub extension: String,
    pub loc: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoSummary {
    pub path: String,
    pub commits: u64,
    pub loc: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AggregatedStats {
    pub author_description: String,
    pub root_path: String,
    pub repos_discovered: usize,
    pub repos_with_commits: usize,
    pub total_commits: u64,
    pub total_loc: u64,
    pub first_commit_date: Option<String>,
    pub last_commit_date: Option<String>,
    pub extensions: Vec<ExtensionSummary>,
    pub top_repos: Vec<RepoSummary>,
    pub loc_weekly: TimeSeries,
    pub loc_monthly: TimeSeries,
    pub loc_yearly: TimeSeries,
    pub loc_by_ext_weekly: StackedTimeSeries,
    pub loc_by_ext_monthly: StackedTimeSeries,
    pub loc_by_ext_yearly: StackedTimeSeries,
    pub commits_weekly: TimeSeries,
    pub commits_monthly: TimeSeries,
    pub commits_yearly: TimeSeries,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_prs: Option<PrStats>,
}

#[derive(Default)]
struct BucketData {
    commits: u64,
    total_loc: u64,
    by_ext: HashMap<String, u64>,
}

pub fn aggregate(
    author_description: String,
    root_path: String,
    repo_results: Vec<(String, Vec<CommitRecord>)>,
    top_ext_count: usize,
) -> AggregatedStats {
    let repos_discovered = repo_results.len();
    let mut seen_shas: HashSet<String> = HashSet::new();

    let mut weekly: BTreeMap<(i32, u32), BucketData> = BTreeMap::new();
    let mut monthly: BTreeMap<(i32, u32), BucketData> = BTreeMap::new();
    let mut yearly: BTreeMap<i32, BucketData> = BTreeMap::new();

    let mut global_ext: HashMap<String, u64> = HashMap::new();
    let mut total_commits: u64 = 0;
    let mut total_loc: u64 = 0;
    let mut min_date: Option<NaiveDate> = None;
    let mut max_date: Option<NaiveDate> = None;
    let mut repo_summaries: Vec<RepoSummary> = Vec::new();
    let mut repos_with_commits: usize = 0;

    for (repo_path, commits) in repo_results {
        let mut repo_commits: u64 = 0;
        let mut repo_loc: u64 = 0;

        for commit in commits {
            if !seen_shas.insert(commit.sha) {
                continue;
            }
            let Some(dt) = DateTime::<Utc>::from_timestamp(commit.timestamp, 0) else {
                continue;
            };
            let date = dt.date_naive();
            min_date = Some(match min_date {
                Some(d) => d.min(date),
                None => date,
            });
            max_date = Some(match max_date {
                Some(d) => d.max(date),
                None => date,
            });

            let iso: IsoWeek = date.iso_week();
            let wk_key = (iso.year(), iso.week());
            let mo_key = (date.year(), date.month());
            let yr_key = date.year();

            let commit_loc: u64 = commit.ext_loc.iter().map(|(_, v)| *v).sum();

            total_commits += 1;
            total_loc += commit_loc;
            repo_commits += 1;
            repo_loc += commit_loc;

            record_bucket(weekly.entry(wk_key).or_default(), commit_loc, &commit.ext_loc);
            record_bucket(monthly.entry(mo_key).or_default(), commit_loc, &commit.ext_loc);
            record_bucket(yearly.entry(yr_key).or_default(), commit_loc, &commit.ext_loc);

            for (ext, loc) in commit.ext_loc {
                *global_ext.entry(ext).or_insert(0) += loc;
            }
        }

        if repo_commits > 0 {
            repos_with_commits += 1;
            repo_summaries.push(RepoSummary {
                path: repo_path,
                commits: repo_commits,
                loc: repo_loc,
            });
        }
    }

    repo_summaries.sort_by(|a, b| b.loc.cmp(&a.loc).then_with(|| b.commits.cmp(&a.commits)));

    let mut ext_pairs: Vec<(String, u64)> = global_ext.into_iter().collect();
    ext_pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let extensions: Vec<ExtensionSummary> = ext_pairs
        .iter()
        .map(|(ext, loc)| ExtensionSummary {
            extension: ext.clone(),
            loc: *loc,
            share_pct: if total_loc > 0 {
                (*loc as f64 / total_loc as f64) * 100.0
            } else {
                0.0
            },
        })
        .collect();

    let top_n = top_ext_count.max(1);
    let mut categories: Vec<String> = ext_pairs
        .iter()
        .take(top_n)
        .map(|(e, _)| e.clone())
        .collect();
    if ext_pairs.len() > top_n {
        categories.push("Other".to_string());
    }

    let (week_keys, month_keys, year_keys) = match (min_date, max_date) {
        (Some(start), Some(end)) => (
            generate_week_keys(start, end),
            generate_month_keys(start, end),
            generate_year_keys(start, end),
        ),
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };

    let week_labels: Vec<String> = week_keys
        .iter()
        .map(|(y, w)| format!("{y:04}-W{w:02}"))
        .collect();
    let month_labels: Vec<String> = month_keys
        .iter()
        .map(|(y, m)| format!("{y:04}-{m:02}"))
        .collect();
    let year_labels: Vec<String> = year_keys.iter().map(|y| format!("{y:04}")).collect();

    let loc_weekly = build_series(&week_keys, &week_labels, &weekly, |b| b.total_loc);
    let loc_monthly = build_series(&month_keys, &month_labels, &monthly, |b| b.total_loc);
    let loc_yearly = build_series(&year_keys, &year_labels, &yearly, |b| b.total_loc);

    let commits_weekly = build_series(&week_keys, &week_labels, &weekly, |b| b.commits);
    let commits_monthly = build_series(&month_keys, &month_labels, &monthly, |b| b.commits);
    let commits_yearly = build_series(&year_keys, &year_labels, &yearly, |b| b.commits);

    let loc_by_ext_weekly = build_stacked(&week_keys, &week_labels, &weekly, &categories);
    let loc_by_ext_monthly = build_stacked(&month_keys, &month_labels, &monthly, &categories);
    let loc_by_ext_yearly = build_stacked(&year_keys, &year_labels, &yearly, &categories);

    AggregatedStats {
        author_description,
        root_path,
        repos_discovered,
        repos_with_commits,
        total_commits,
        total_loc,
        first_commit_date: min_date.map(|d| d.format("%Y-%m-%d").to_string()),
        last_commit_date: max_date.map(|d| d.format("%Y-%m-%d").to_string()),
        extensions,
        top_repos: repo_summaries,
        loc_weekly,
        loc_monthly,
        loc_yearly,
        loc_by_ext_weekly,
        loc_by_ext_monthly,
        loc_by_ext_yearly,
        commits_weekly,
        commits_monthly,
        commits_yearly,
        merged_prs: None,
    }
}

fn record_bucket(bucket: &mut BucketData, commit_loc: u64, ext_loc: &[(String, u64)]) {
    bucket.commits += 1;
    bucket.total_loc += commit_loc;
    for (ext, loc) in ext_loc {
        *bucket.by_ext.entry(ext.clone()).or_insert(0) += *loc;
    }
}

fn build_series<K: Ord>(
    keys: &[K],
    labels: &[String],
    map: &BTreeMap<K, BucketData>,
    extract: impl Fn(&BucketData) -> u64,
) -> TimeSeries {
    let values = keys
        .iter()
        .map(|k| map.get(k).map(&extract).unwrap_or(0))
        .collect();
    TimeSeries {
        labels: labels.to_vec(),
        values,
    }
}

fn build_stacked<K: Ord>(
    keys: &[K],
    labels: &[String],
    map: &BTreeMap<K, BucketData>,
    categories: &[String],
) -> StackedTimeSeries {
    let has_other = categories.last().map(|s| s == "Other").unwrap_or(false);
    let named_count = if has_other {
        categories.len().saturating_sub(1)
    } else {
        categories.len()
    };
    let cat_index: HashMap<&str, usize> = categories[..named_count]
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();

    let mut series = vec![vec![0u64; keys.len()]; categories.len()];
    for (bucket_idx, key) in keys.iter().enumerate() {
        let Some(data) = map.get(key) else {
            continue;
        };
        for (ext, loc) in &data.by_ext {
            if let Some(&ci) = cat_index.get(ext.as_str()) {
                series[ci][bucket_idx] += *loc;
            } else if has_other {
                series[named_count][bucket_idx] += *loc;
            }
        }
    }

    StackedTimeSeries {
        labels: labels.to_vec(),
        categories: categories.to_vec(),
        series,
    }
}

fn generate_week_keys(start: NaiveDate, end: NaiveDate) -> Vec<(i32, u32)> {
    let mut keys = Vec::new();
    let start_iso = start.iso_week();
    let end_iso = end.iso_week();
    let end_key = (end_iso.year(), end_iso.week());

    // Step week by week from the Monday of start's ISO week
    let mut d = NaiveDate::from_isoywd_opt(start_iso.year(), start_iso.week(), chrono::Weekday::Mon)
        .unwrap_or(start);
    loop {
        let iso = d.iso_week();
        let key = (iso.year(), iso.week());
        keys.push(key);
        if key >= end_key {
            break;
        }
        d += Duration::days(7);
    }
    keys
}

fn generate_month_keys(start: NaiveDate, end: NaiveDate) -> Vec<(i32, u32)> {
    let mut keys = Vec::new();
    let mut y = start.year();
    let mut m = start.month();
    let end_key = (end.year(), end.month());
    loop {
        keys.push((y, m));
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
    keys
}

fn generate_year_keys(start: NaiveDate, end: NaiveDate) -> Vec<i32> {
    (start.year()..=end.year()).collect()
}
