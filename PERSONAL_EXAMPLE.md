# Personal Git Stats Example

Generated with `localgitstats` scanning local Git repositories for a single personal Git profile.

## Overview

| Metric | Value |
| --- | --- |
| **Date range** | `2020-04-09` to `2026-12-16` |
| **Repositories** | 64 matched (84 discovered) |
| **Total commits** | 5,570 |
| **Total written LOC** | 1,125,786 |
| **Active months** | 74 / 81 (91.4%) |
| **Active weeks** | 236 / 350 (67.4%) |
| **Scan time** | 4.49s (parallel across 84 repos) |

## Key Takeaways

- **Sustained acceleration in 2024–2026**: Commit volume climbed from an average of ~395 commits/year in 2020–2023 to **1,549 commits in 2025** and **1,818 commits in 2026** (peaking at **301 commits in 2026-06**).
- **Multi-year consistency**: Activity spans **91.4% of all months** over 6.7 years, with only a quieter trough in 2022 (114 commits) before ramping sharply from 2023 onward.
- **Why LOC spikes can diverge from commit spikes**: The highest LOC week (`2024-W30`, 258,742 LOC) and month (`2024-07`, 262,843 LOC) came largely from bulk `.html` content, whereas the highest commit-velocity periods (`2020-W28` with 121 commits, and `2026-06` with 301 commits) reflect steady feature iteration across multi-repo projects.
- **Core language stack**: Outside of `.html` (27.1%), the primary codebase is driven by **Java** (20.6%), **Dart/Flutter** (16.4%), **Kotlin** (6.7%), and **TypeScript/TSX** (5.0% combined), supported by Markdown docs (5.0%), JSON configs (4.0%), XML, JS, CSS, Python, SQL, and Rust.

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

## Breakdown Tables

### Yearly Progression

| Year | Commits | Written LOC |
| --- | ---: | ---: |
| 2020 | 765 | 29,577 |
| 2021 | 337 | 21,743 |
| 2022 | 114 | 12,710 |
| 2023 | 365 | 38,200 |
| 2024 | 622 | 379,706 |
| 2025 | 1,549 | 262,776 |
| 2026 | 1,818 | 381,074 |

### Top File Extensions

| Extension | Written LOC | Share |
| --- | ---: | ---: |
| `.html` | 304,876 | 27.1% |
| `.java` | 231,716 | 20.6% |
| `.dart` | 184,107 | 16.4% |
| `.kt` | 75,005 | 6.7% |
| `.md` | 56,708 | 5.0% |
| `.json` | 45,474 | 4.0% |
| `.ts` | 33,145 | 2.9% |
| `.tsx` | 23,390 | 2.1% |
| `.xml` | 21,786 | 1.9% |
| `.js` | 20,945 | 1.9% |
| `.css` | 14,006 | 1.2% |
| `.txt` | 10,589 | 0.9% |
| `.py` | 9,319 | 0.8% |
| `.sql` | 8,264 | 0.7% |
| `.rs` | 6,775 | 0.6% |

### Notes & Limitations

- Only commits authored by the configured local Git profile across local repositories are counted; commits in repos not cloned locally or authored under other emails are excluded unless passed via `--email` / `--github-user`.
- Written LOC measures Git insertions (`--numstat --no-merges -M`). Binary files, lockfiles, datasets (`.csv`, `.cdf`, etc.), and vendored/build paths are excluded by default.
