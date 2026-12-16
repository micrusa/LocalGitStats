use std::fs;
use std::path::Path;
use std::process::Command;

use localgitstats::discover::discover_repos;
use localgitstats::filter::FileFilter;
use localgitstats::git::{ScanOptions, scan_repo};
use localgitstats::identity::AuthorFilter;
use localgitstats::report::write_outputs;
use localgitstats::stats::aggregate;
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd.output().expect("git command failed to spawn");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn end_to_end_author_dedup_renames_binaries_and_svgs() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    // Repo 1: Alice + Bob commits, binary/pdf/lockfile, rename, and empty-after-filter commit
    let repo1 = root.join("repo1");
    fs::create_dir_all(&repo1).unwrap();
    git(&repo1, &["init"], &[]);

    let alice_env = [
        ("GIT_AUTHOR_NAME", "Alice"),
        ("GIT_AUTHOR_EMAIL", "alice@example.com"),
        ("GIT_COMMITTER_NAME", "Alice"),
        ("GIT_COMMITTER_EMAIL", "alice@example.com"),
        ("GIT_AUTHOR_DATE", "2024-01-15T12:00:00Z"),
        ("GIT_COMMITTER_DATE", "2024-01-15T12:00:00Z"),
    ];
    fs::write(repo1.join("main.rs"), "fn main() {\n    println!(\"hi\");\n}\n").unwrap();
    fs::write(repo1.join("doc.pdf"), b"%PDF-1.4\nfake pdf\n").unwrap();
    fs::write(repo1.join("Cargo.lock"), "[[package]]\nname = \"foo\"\n").unwrap();
    git(&repo1, &["add", "."], &[]);
    git(&repo1, &["commit", "-m", "alice initial"], &alice_env);

    // Bob's commit should be ignored
    let bob_env = [
        ("GIT_AUTHOR_NAME", "Bob"),
        ("GIT_AUTHOR_EMAIL", "bob@example.com"),
        ("GIT_COMMITTER_NAME", "Bob"),
        ("GIT_COMMITTER_EMAIL", "bob@example.com"),
        ("GIT_AUTHOR_DATE", "2024-02-10T12:00:00Z"),
        ("GIT_COMMITTER_DATE", "2024-02-10T12:00:00Z"),
    ];
    fs::write(repo1.join("bob.py"), "print('bob')\nprint('two')\n").unwrap();
    git(&repo1, &["add", "."], &[]);
    git(&repo1, &["commit", "-m", "bob commit"], &bob_env);

    // Alice renames main.rs -> app.rs without adding lines, and adds 2 lines to lib.ts
    let alice_env2 = [
        ("GIT_AUTHOR_NAME", "Alice"),
        ("GIT_AUTHOR_EMAIL", "alice@example.com"),
        ("GIT_COMMITTER_NAME", "Alice"),
        ("GIT_COMMITTER_EMAIL", "alice@example.com"),
        ("GIT_AUTHOR_DATE", "2025-03-05T12:00:00Z"),
        ("GIT_COMMITTER_DATE", "2025-03-05T12:00:00Z"),
    ];
    git(&repo1, &["mv", "main.rs", "app.rs"], &[]);
    fs::write(repo1.join("lib.ts"), "export const x = 1;\nexport const y = 2;\n").unwrap();
    git(&repo1, &["add", "."], &[]);
    git(&repo1, &["commit", "-m", "alice rename and ts"], &alice_env2);

    // Alice commit touching only excluded image file: commit counts, 0 LOC
    let alice_env3 = [
        ("GIT_AUTHOR_NAME", "Alice"),
        ("GIT_AUTHOR_EMAIL", "alice@example.com"),
        ("GIT_COMMITTER_NAME", "Alice"),
        ("GIT_COMMITTER_EMAIL", "alice@example.com"),
        ("GIT_AUTHOR_DATE", "2025-03-06T12:00:00Z"),
        ("GIT_COMMITTER_DATE", "2025-03-06T12:00:00Z"),
    ];
    fs::write(repo1.join("pic.png"), [0x89, b'P', b'N', b'G', 0, 1, 2]).unwrap();
    git(&repo1, &["add", "."], &[]);
    git(&repo1, &["commit", "-m", "alice image only"], &alice_env3);

    // Repo 2: full clone of repo1 (all commits should deduplicate by SHA)
    let repo2 = root.join("repo1_clone");
    git(
        root,
        &[
            "clone",
            repo1.to_str().unwrap(),
            repo2.to_str().unwrap(),
        ],
        &[],
    );

    // Repo 3: empty repo (no commits yet) should not fail
    let repo3 = root.join("empty_repo");
    fs::create_dir_all(&repo3).unwrap();
    git(&repo3, &["init"], &[]);

    let discovered = discover_repos(root, &[]).unwrap();
    assert_eq!(discovered.len(), 3);

    let author = AuthorFilter::from_explicit(&["alice@example.com"], &[], &[]);
    let filter = FileFilter::new(&[]);
    let opts = ScanOptions {
        include_merges: false,
        head_only: false,
        since: None,
        until: None,
    };

    let results: Vec<(String, Vec<_>)> = discovered
        .iter()
        .map(|r| {
            let recs = scan_repo(r, &author, &filter, &opts).unwrap();
            (r.display().to_string(), recs)
        })
        .collect();

    let stats = aggregate(author.describe(), root.display().to_string(), results, 8);
    assert_eq!(stats.total_commits, 3);
    assert_eq!(stats.total_loc, 5); // 3 lines in main.rs + 2 lines in lib.ts (rename added 0)
    assert_eq!(stats.loc_yearly.labels, vec!["2024", "2025"]);
    assert_eq!(stats.loc_yearly.values, vec![3, 2]);
    assert_eq!(stats.commits_yearly.values, vec![1, 2]);

    let out_dir = root.join("out");
    write_outputs(&stats, &out_dir, true, true).unwrap();

    for expected in [
        "loc_weekly.svg",
        "loc_monthly.svg",
        "loc_yearly.svg",
        "loc_by_ext_weekly.svg",
        "loc_by_ext_monthly.svg",
        "loc_by_ext_yearly.svg",
        "commits_weekly.svg",
        "commits_monthly.svg",
        "commits_yearly.svg",
        "stats.json",
        "report.md",
    ] {
        let p = out_dir.join(expected);
        assert!(p.exists(), "missing output file {expected}");
        if expected.ends_with(".svg") {
            let content = fs::read_to_string(&p).unwrap();
            assert!(content.starts_with("<svg ") && content.ends_with("</svg>\n"));
        }
    }
}
