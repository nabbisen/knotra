//! RFC-088 R1: release.yaml's publishing shape — a publishing job can never run on workflow_dispatch, the
//! job graph is exactly `notes ─ build ─┬─ msix ─ store-check ─ publish ─┬─ crates` / `└─ store` (RFC-088
//! §2), the crates.io sign-in permission (`id-token: write`) lives nowhere but `crates`, `environment:
//! crates-io`/`environment: microsoft-store` are used only where RFC-088 says, and every action is pinned to
//! a commit with its version in a comment. Each rule is proved by breaking a textual copy of the file and
//! checking that the same check then fails - the same discipline scripts/test-store-release-notes.sh's own
//! mutations already apply to the scripts (RFC-088 §5).
//!
//! A real YAML parser (saphyr), not a hand-rolled regex over YAML: `actionlint` would need a new install
//! step in CI, which RFC-088 §5 asks to avoid when avoidable.

use saphyr::{LoadableYamlNode, Yaml};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const REPO_RELATIVE_PATH: &str = ".github/workflows/release.yaml";

/// Every job RFC-088's own graph names, and exactly what it needs — not merely that each named job needs
/// *these*, but that no other job exists and no named job needs anything else. `notes ─ build` and
/// `dependencies`/`third_party_licenses` feeding `build` come from RFC-060/RFC-063, unchanged by RFC-088;
/// everything from `msix` on is RFC-088 §2's own graph.
const EXPECTED_NEEDS: &[(&str, &[&str])] = &[
    ("notes", &[]),
    ("dependencies", &[]),
    ("third_party_licenses", &[]),
    ("build", &["notes", "dependencies", "third_party_licenses"]),
    ("msix", &["build"]),
    ("store-check", &["build", "msix"]),
    ("publish", &["build", "store-check"]),
    ("store", &["build", "msix", "store-check", "publish"]),
    ("crates", &["publish"]),
    ("crates-dry-run", &[]),
];

/// Every job that must never run except on a real tag push (never `workflow_dispatch`): the three that
/// publish or submit something, plus the check that gates them.
const PUSH_ONLY_JOBS: &[&str] = &["store-check", "publish", "store", "crates"];

/// job name -> its `environment:` field, or `None` if it must have none.
const EXPECTED_ENVIRONMENTS: &[(&str, Option<&str>)] = &[
    ("notes", None),
    ("dependencies", None),
    ("third_party_licenses", None),
    ("build", None),
    ("msix", None),
    ("store-check", Some("microsoft-store")),
    ("publish", None),
    ("store", Some("microsoft-store")),
    ("crates", Some("crates-io")),
    ("crates-dry-run", None),
];

fn read_release_yaml() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(REPO_RELATIVE_PATH);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    // Every anchor below is written against LF; a checkout with core.autocrlf=true (the default on GitHub's
    // windows-latest runners) gives CRLF instead, which would make every anchor miss without this.
    text.replace("\r\n", "\n")
}

fn parse(text: &str) -> Result<Yaml<'_>, String> {
    let mut docs = Yaml::load_from_str(text)
        .map_err(|e| format!("{REPO_RELATIVE_PATH} does not parse as YAML: {e}"))?;
    if docs.is_empty() {
        return Err(format!("{REPO_RELATIVE_PATH} has no YAML document"));
    }
    Ok(docs.remove(0))
}

fn jobs_of<'a>(doc: &'a Yaml<'a>) -> Result<&'a Yaml<'a>, String> {
    doc.as_mapping_get("jobs")
        .ok_or_else(|| format!("{REPO_RELATIVE_PATH} has no top-level 'jobs' mapping"))
}

fn job_names(jobs: &Yaml) -> Result<Vec<String>, String> {
    let map = jobs
        .as_mapping()
        .ok_or_else(|| "'jobs' is not a mapping".to_string())?;
    map.keys()
        .map(|k| {
            k.as_str()
                .map(str::to_string)
                .ok_or_else(|| "a job name is not a plain string".to_string())
        })
        .collect::<Result<Vec<_>, _>>()
}

/// `needs:` as a `Vec<String>`, regardless of whether the YAML wrote it as a bare string, a flow sequence, or
/// left it out (meaning "no needs", not an error — `notes`, `dependencies` and `crates-dry-run` have none).
fn needs_of(job: &Yaml) -> Vec<String> {
    match job.as_mapping_get("needs") {
        None => vec![],
        Some(y) => {
            if let Some(seq) = y.as_vec() {
                seq.iter()
                    .filter_map(|i| i.as_str().map(str::to_string))
                    .collect()
            } else if let Some(s) = y.as_str() {
                vec![s.to_string()]
            } else {
                vec![]
            }
        }
    }
}

fn check_job_graph(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;

    let actual_names: BTreeSet<String> = job_names(jobs)?.into_iter().collect();
    let expected_names: BTreeSet<String> =
        EXPECTED_NEEDS.iter().map(|(n, _)| n.to_string()).collect();
    if actual_names != expected_names {
        return Err(format!(
            "release.yaml's jobs are {actual_names:?}, RFC-088's graph names {expected_names:?}"
        ));
    }

    for (name, expected) in EXPECTED_NEEDS {
        let job = map
            .iter()
            .find(|(k, _)| k.as_str() == Some(name))
            .map(|(_, v)| v)
            .ok_or_else(|| format!("no job named '{name}'"))?;
        let actual: BTreeSet<String> = needs_of(job).into_iter().collect();
        let expected: BTreeSet<String> = expected.iter().map(|s| s.to_string()).collect();
        if actual != expected {
            return Err(format!(
                "job '{name}' needs {actual:?}, RFC-088 §2 says {expected:?}"
            ));
        }
    }
    Ok(())
}

fn check_publishing_jobs_push_only(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;
    for name in PUSH_ONLY_JOBS {
        let job = map
            .iter()
            .find(|(k, _)| k.as_str() == Some(*name))
            .map(|(_, v)| v)
            .ok_or_else(|| format!("no job named '{name}'"))?;
        let if_text = job.as_mapping_get("if").and_then(Yaml::as_str);
        if if_text != Some("github.event_name == 'push'") {
            return Err(format!(
                "job '{name}' has if: {if_text:?}, expected exactly \"github.event_name == 'push'\" \
                 — otherwise it could run on workflow_dispatch"
            ));
        }
    }
    Ok(())
}

fn check_environments_scoped(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;
    for (name, expected) in EXPECTED_ENVIRONMENTS {
        let job = map
            .iter()
            .find(|(k, _)| k.as_str() == Some(*name))
            .map(|(_, v)| v)
            .ok_or_else(|| format!("no job named '{name}'"))?;
        let actual = job.as_mapping_get("environment").and_then(Yaml::as_str);
        if actual != *expected {
            return Err(format!(
                "job '{name}' has environment: {actual:?}, expected {expected:?}"
            ));
        }
    }
    Ok(())
}

/// The crates.io sign-in permission (`id-token: write`) is what lets `crates` mint an OIDC token for
/// crates.io trusted publishing; it must exist on that job and nowhere else, or a copy of this permission on
/// another job would let that job authenticate too.
fn check_sign_in_permission_unique(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;
    let mut holders = Vec::new();
    for (k, job) in map.iter() {
        let Some(name) = k.as_str() else { continue };
        let has_id_token = job
            .as_mapping_get("permissions")
            .and_then(|p| p.as_mapping_get("id-token"))
            .and_then(Yaml::as_str)
            == Some("write");
        if has_id_token {
            holders.push(name.to_string());
        }
    }
    if holders != vec!["crates".to_string()] {
        return Err(format!(
            "'id-token: write' is on {holders:?}, expected only ['crates']"
        ));
    }
    Ok(())
}

/// Every `uses:` line's ref, after the `@`, is a 40-character lowercase-hex commit, with a `# v...` comment
/// naming the version — RFC-088 D6 extends this to every action in the file, not only the ones this handoff
/// added.
fn check_actions_pinned(text: &str) -> Result<(), String> {
    for (lineno, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("uses: ") else {
            continue;
        };
        let Some(at) = rest.find('@') else {
            return Err(format!(
                "line {}: 'uses:' has no '@': {trimmed}",
                lineno + 1
            ));
        };
        let after_at = &rest[at + 1..];
        let ref_end = after_at.find(char::is_whitespace).unwrap_or(after_at.len());
        let git_ref = &after_at[..ref_end];
        let is_pinned = git_ref.len() == 40
            && git_ref
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
        if !is_pinned {
            return Err(format!(
                "line {}: 'uses:' is pinned to '{git_ref}', not a 40-character lowercase-hex commit",
                lineno + 1
            ));
        }
        let comment = after_at[ref_end..].trim_start();
        if !comment.starts_with("# v") {
            return Err(format!(
                "line {}: the pinned action has no '# v...' comment naming its version",
                lineno + 1
            ));
        }
    }
    Ok(())
}

fn assert_all_pass(text: &str) {
    check_job_graph(text).unwrap();
    check_publishing_jobs_push_only(text).unwrap();
    check_environments_scoped(text).unwrap();
    check_sign_in_permission_unique(text).unwrap();
    check_actions_pinned(text).unwrap();
}

#[test]
fn release_yaml_job_graph_matches_rfc_088() {
    assert_all_pass(&read_release_yaml());
}

/// RFC-088 §5: "each rule proved by breaking a copy." Every mutation below is applied to a fresh in-memory
/// copy of the real file's text — nothing here ever writes to release.yaml itself.
#[test]
fn each_rule_is_proved_by_breaking_a_copy() {
    let text = read_release_yaml();

    // the job graph: publish no longer needs store-check, so a failed Store check would not hold it back
    // (the real YAML field, not this job's own header comment, which quotes the same text)
    let mutated = text.replacen(
        "\n    needs: [build, store-check]\n",
        "\n    needs: build\n",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_job_graph(&mutated).is_err(),
        "publish dropping store-check from its needs was not caught"
    );

    // a publishing job could run on workflow_dispatch
    let mutated = text.replacen(
        "    # tag push publishes.\n    if: github.event_name == 'push'\n    permissions:",
        "    # tag push publishes.\n    permissions:",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_publishing_jobs_push_only(&mutated).is_err(),
        "publish losing its push-only guard was not caught"
    );

    // the crates.io sign-in permission copied onto another job
    let mutated = text.replacen(
        "    environment: microsoft-store\n    outputs:",
        "    environment: microsoft-store\n    permissions:\n      id-token: write\n    outputs:",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_sign_in_permission_unique(&mutated).is_err(),
        "a copy of 'id-token: write' on store-check was not caught"
    );

    // a job gains an environment RFC-088 never gave it
    let mutated = text.replacen(
        "  build:\n    name: ${{ matrix.name }}\n    needs: [notes, dependencies, third_party_licenses]\n    runs-on: ${{ matrix.os }}",
        "  build:\n    name: ${{ matrix.name }}\n    needs: [notes, dependencies, third_party_licenses]\n    runs-on: ${{ matrix.os }}\n    environment: crates-io",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_environments_scoped(&mutated).is_err(),
        "'build' gaining environment: crates-io was not caught"
    );

    // an action is pinned to a tag, not a commit
    let mutated = text.replacen(
        "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7",
        "uses: actions/checkout@v7",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_actions_pinned(&mutated).is_err(),
        "an action pinned to a tag instead of a commit was not caught"
    );

    // the real file still passes every one of these checks, unmutated
    assert_all_pass(&text);
}

/// RFC-083's path filter (`ci.yaml`'s `changes` job) decides purely by exclusion
/// (`DOCS_REGEX='^docs/|^rfcs/|^[^/]+\.md$'`): any path not matching that regex already counts as a code
/// path. `.github/workflows/release.yaml` and every `scripts/*.sh` file RFC-088 adds fail that regex, so they
/// already trigger `lint`/`test`/`msrv` with no new filter entry — this test is the instrument that keeps
/// that true if the regex ever changes.
#[test]
fn ci_yaml_s_path_filter_already_covers_release_yaml_and_scripts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yaml");
    let ci = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let marker = "DOCS_REGEX='^docs/|^rfcs/|^[^/]+\\.md$'";
    assert!(
        ci.contains(marker),
        "ci.yaml's DOCS_REGEX is not what this test expects — RFC-083's path filter may have changed; \
         re-check that release.yaml and scripts/*.sh still count as code paths"
    );
    for path in [
        ".github/workflows/release.yaml",
        "scripts/install-msstore.sh",
        "scripts/store-check.sh",
        "scripts/store-release-notes.sh",
        "scripts/test-store-check.sh",
        "scripts/test-store-release-notes.sh",
        "scripts/msstore-cli.pin",
    ] {
        let docs_regex_matches = path.starts_with("docs/")
            || path.starts_with("rfcs/")
            || (!path.contains('/') && path.ends_with(".md"));
        assert!(
            !docs_regex_matches,
            "{path} matches DOCS_REGEX, so it would NOT trigger lint/test/msrv on its own"
        );
    }
}
