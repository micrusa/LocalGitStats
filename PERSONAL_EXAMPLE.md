# Personal Git Stats Example

Generated with `localgitstats --out example/charts --merged-prs --redact-author --exclude-ext html --exclude-ext htm` scanning local Git repositories for a single personal Git profile (plus GitHub merged PR history via `gh api`).

## Overview

| Metric | Value |
| --- | --- |
| **Date range** | `2020-04-09` to `2026-12-16` |
| **Repositories** | 65 matched (84 discovered) |
| **Total commits** | 5,576 |
| **Total written LOC** | 825,894 |
| **Total merged PRs** | 338 (`2020-05-03` to `2026-12-16`) |
| **Active months** | 74 / 81 (91.4%) |
| **Active weeks** | 236 / 350 (67.4%) |
| **Scan time** | 12.80s (84 repos + `gh api`) |

## Key Takeaways

- **Steady year-over-year growth since 2022**: Written LOC scaled monotonically from **11,311 LOC (2022)** → **37,129 (2023)** → **103,193 (2024)** → **262,520 (2025)** → **360,421 (2026)**, while annual commits rose from 114 to **1,824** in 2026.
- **Shift to PR-driven workflow in 2025–2026**: After years of mostly direct-to-branch commits (5 PRs in 2020, 0 in 2021–2024), merged PRs jumped to **44 in 2025** and **289 in 2026** (85.5% of all-time merged PRs, peaking at **54 merged PRs in 2026-08**).
- **Multi-year consistency**: Activity spans **91.4% of all months** (74/81) and **67.4% of all weeks** (236/350) across 6.7 years.
- **Peak periods**: Highest written LOC occurred in **2025-W14** (161,376 LOC) and **2025-04** (163,434 LOC), while peak commit cadence hit **121 commits in 2020-W28** and **301 commits in 2026-06**.
- **Core language stack**: Led by **Java** (`.java`, 28.1%), **Dart/Flutter** (`.dart`, 22.5%), **Kotlin** (`.kt`, 9.1%), and **TypeScript/TSX** (`.ts` + `.tsx`, 6.8% combined), alongside Markdown docs (6.9%), JSON configs (5.5%), XML, JS, CSS, Rust, Python, SQL, and SCSS.

---

## Global Written LOC

![Written LOC per Year](./example/charts/loc_yearly.svg)

![Written LOC per Month](./example/charts/loc_monthly.svg)

![Written LOC per Week](./example/charts/loc_weekly.svg)

---

## Written LOC by File Extension

![Written LOC by Extension per Year](./example/charts/loc_by_ext_yearly.svg)

![Written LOC by Extension per Month](./example/charts/loc_by_ext_monthly.svg)

![Written LOC by Extension per Week](./example/charts/loc_by_ext_weekly.svg)

---

## Commit Count

![Commits per Year](./example/charts/commits_yearly.svg)

![Commits per Month](./example/charts/commits_monthly.svg)

![Commits per Week](./example/charts/commits_weekly.svg)

---

## Merged Pull Requests (GitHub)

![Merged PRs per Year](./example/charts/prs_yearly.svg)

![Merged PRs per Month](./example/charts/prs_monthly.svg)

---

## Breakdown Tables

### Yearly Progression

| Year | Commits | Written LOC | Merged PRs |
| --- | ---: | ---: | ---: |
| 2020 | 765 | 29,577 | 5 |
| 2021 | 337 | 21,743 | 0 |
| 2022 | 114 | 11,311 | 0 |
| 2023 | 365 | 37,129 | 0 |
| 2024 | 622 | 103,193 | 0 |
| 2025 | 1,549 | 262,520 | 44 |
| 2026 | 1,824 | 360,421 | 289 |

### Top File Extensions

| Extension | Written LOC | Share |
| --- | ---: | ---: |
| `.java` | 231,716 | 28.1% |
| `.dart` | 185,771 | 22.5% |
| `.kt` | 75,331 | 9.1% |
| `.md` | 56,869 | 6.9% |
| `.json` | 45,650 | 5.5% |
| `.ts` | 33,145 | 4.0% |
| `.tsx` | 23,390 | 2.8% |
| `.xml` | 21,786 | 2.6% |
| `.js` | 20,945 | 2.5% |
| `.css` | 14,006 | 1.7% |
| `.txt` | 10,589 | 1.3% |
| `.rs` | 9,428 | 1.1% |
| `.py` | 9,319 | 1.1% |
| `.sql` | 8,274 | 1.0% |
| `.scss` | 6,298 | 0.8% |

### Notes & Limitations

- Only commits authored by the configured local Git profile across local repositories are counted; commits in repos not cloned locally or authored under other emails are excluded unless passed via `--email` / `--github-user`.
- Written LOC measures Git insertions (`--numstat --no-merges -M`). Binary files, lockfiles, datasets (`.csv`, `.cdf`, etc.), vendored/build paths, and `.html`/`.htm` files are excluded from this example.
- Merged PR counts come from GitHub's `search/issues` API (`is:pr is:merged author:<user>`) via `gh api` across all accessible GitHub repositories.
