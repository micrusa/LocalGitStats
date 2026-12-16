# localgitstats

A fast, **vibecoded** Rust CLI that recursively scans local Git repositories under a folder (default: `~/Documents`) and generates standalone SVG charts for your full commit history:

- **Global written LOC** per week, month, and year (`loc_{weekly,monthly,yearly}.svg`)
- **Written LOC by file extension** per week, month, and year (`loc_by_ext_{weekly,monthly,yearly}.svg`)
- **Commit count** per week, month, and year (`commits_{weekly,monthly,yearly}.svg`)
- **Merged GitHub PRs** *(optional, via `--merged-prs` and `gh api`)* per month and year (`prs_{monthly,yearly}.svg`)

See [PERSONAL_EXAMPLE.md](./PERSONAL_EXAMPLE.md) for a real-world output with all 9 charts and analysis.

## Usage

```bash
# Build & run with defaults (scans ~/Documents for your local git config user.email)
cargo run --release

# Custom root folder and output directory
cargo run --release -- ~/Projects -o ./my-stats --report --json

# Match multiple emails, names, or GitHub noreply addresses
cargo run --release -- --email work@company.com --github-user myhandle

# Include monthly & yearly merged PR charts via GitHub CLI (`gh api`)
cargo run --release -- --merged-prs

# Exclude extra extensions or directories
cargo run --release -- --exclude-ext html --exclude-dir archive
```

Run `cargo run --release -- --help` for all options (`--top-ext`, `--since`, `--until`, `--include-merges`, `--head-only`, `--jobs`, `--no-default-author`, `--redact-author`).

## How it counts

- **Author filtering**: Defaults to `git config --get-all user.email` (exact case-insensitive match), so commits by other contributors in cloned or shared repos are excluded.
- **Deduplication**: Deduplicates linked Git worktrees by `git-common-dir` and deduplicates shared commits globally by commit SHA across clones, forks, and branches.
- **Written LOC**: Counts Git-reported line insertions (`--numstat --no-merges -M`). Pure renames add `0` LOC. Commits touching only excluded files still count toward commit charts.
- **Exclusions**: Automatically skips Git-detected binaries, media/images/audio/video, archives, PDFs/office docs, fonts, databases/datasets (`.csv`, `.tsv`, `.cdf`, `.sqlite`, etc.), lockfiles (`Cargo.lock`, `package-lock.json`, `yarn.lock`, `pubspec.lock`, etc.), minified/generated files, and vendored paths (`node_modules`, `target`, `vendor`, `dist`, `build`).
