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

/// `environment:` is either a bare string or a mapping (`environment: { name: ..., url: ... }`) — GitHub
/// accepts both. Amendment A1 §6/F6: the original check only read the bare-string form, so a job written
/// with the mapping form parsed as "no environment" (`None`) and silently passed either way — missing both a
/// job that smuggled in an environment this way, and a failure to prove a required one is really there.
fn environment_name(job: &Yaml) -> Option<String> {
    match job.as_mapping_get("environment") {
        None => None,
        Some(y) => y.as_str().map(str::to_string).or_else(|| {
            y.as_mapping_get("name")
                .and_then(Yaml::as_str)
                .map(str::to_string)
        }),
    }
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
        let actual = environment_name(job);
        if actual.as_deref() != *expected {
            return Err(format!(
                "job '{name}' has environment: {actual:?}, expected {expected:?}"
            ));
        }
    }
    Ok(())
}

/// Does a `permissions:` node (a job's own, or the workflow's top-level one) grant `id-token: write` — either
/// directly, or via the single-string shorthand `write-all`, which GitHub treats as every permission
/// (Amendment A1 §6/F6: the original check only read `permissions.id-token`, missing both this shorthand and
/// a workflow-wide `permissions:` block applying to every job that does not override it).
fn grants_id_token_write(permissions: &Yaml) -> bool {
    if permissions.as_str() == Some("write-all") {
        return true;
    }
    permissions
        .as_mapping_get("id-token")
        .and_then(Yaml::as_str)
        == Some("write")
}

/// The crates.io sign-in permission (`id-token: write`) is what lets `crates` mint an OIDC token for
/// crates.io trusted publishing; it must exist on that job and nowhere else, or a copy of this permission on
/// another job (or a workflow-wide grant) would let that job authenticate too.
fn check_sign_in_permission_unique(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    if let Some(top) = doc.as_mapping_get("permissions")
        && grants_id_token_write(top)
    {
        return Err(
            "the workflow's own top-level 'permissions:' grants id-token: write (or write-all) — every \
             job that does not override it would then inherit crates.io's own sign-in permission"
                .to_string(),
        );
    }
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;
    let mut holders = Vec::new();
    for (k, job) in map.iter() {
        let Some(name) = k.as_str() else { continue };
        let has_id_token = job
            .as_mapping_get("permissions")
            .is_some_and(grants_id_token_write);
        if has_id_token {
            holders.push(name.to_string());
        }
    }
    if holders != vec!["crates".to_string()] {
        return Err(format!(
            "'id-token: write' (or 'write-all') is on {holders:?}, expected only ['crates']"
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
        // Amendment A1 §6/F6: a step can write its list-item dash and `uses:` on the same line
        // (`- uses: actions/checkout@...`), which `trim_start()` alone does not turn into something
        // `strip_prefix("uses: ")` matches — it still starts with `- `, not `uses: `.
        let after_dash = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some(rest) = after_dash.strip_prefix("uses: ") else {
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

/// Every `if:` value anywhere in the document (job-level or step-level) — walked recursively so a new job or
/// a nested structure needs no change here.
fn every_if_value<'a>(node: &'a Yaml<'a>, out: &mut Vec<&'a str>) {
    if let Some(map) = node.as_mapping() {
        for (k, v) in map.iter() {
            if k.as_str() == Some("if")
                && let Some(s) = v.as_str()
            {
                out.push(s);
            }
            every_if_value(v, out);
        }
    } else if let Some(seq) = node.as_vec() {
        for item in seq {
            every_if_value(item, out);
        }
    }
}

/// Amendment A1 §6/F6: `always()`, `cancelled()` and `failure()` would each let a step or job run (or a
/// skip/failure propagate) in a way this file's own per-step skip chains, and `needs.X.outputs.skip` reads,
/// are built specifically to avoid. Scoped to actual `if:` values (not the file's own prose, which explains,
/// in comments, exactly why these are not used) — a plain substring search over the whole file would catch
/// its own explanatory comments as if they were violations.
fn check_no_dangerous_conditionals(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let mut ifs = Vec::new();
    every_if_value(&doc, &mut ifs);
    for if_text in ifs {
        for bad in ["always()", "cancelled()", "failure()"] {
            if if_text.contains(bad) {
                return Err(format!(
                    "an 'if:' value contains '{bad}' ({if_text:?}) — the pre-release and Store-publish skip \
                     chains are built entirely on steps.*.outputs.skip / needs.*.outputs.skip; any of these \
                     three could let a step run, or a failure propagate, in a way that bypasses them"
                ));
            }
        }
    }
    Ok(())
}

/// Amendment A1 §5/§6: `store-check` and `store` share one `concurrency:` group that never cancels a
/// running job — what actually stops two different tags' own runs from reaching the Store at once, replacing
/// the old comment that left this to "the operational practice of pushing one release tag at a time".
fn check_concurrency_group(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;
    let mut groups = Vec::new();
    for name in ["store-check", "store"] {
        let job = map
            .iter()
            .find(|(k, _)| k.as_str() == Some(name))
            .map(|(_, v)| v)
            .ok_or_else(|| format!("no job named '{name}'"))?;
        let concurrency = job
            .as_mapping_get("concurrency")
            .ok_or_else(|| format!("job '{name}' has no 'concurrency:' group"))?;
        let group = concurrency
            .as_mapping_get("group")
            .and_then(Yaml::as_str)
            .ok_or_else(|| format!("job '{name}'s concurrency has no 'group:'"))?;
        let cancel = concurrency.as_mapping_get("cancel-in-progress");
        if cancel.and_then(Yaml::as_bool) != Some(false) {
            return Err(format!(
                "job '{name}'s concurrency has cancel-in-progress: {cancel:?}, expected exactly `false` — a \
                 second release's job must queue, never cancel a submission mid-flight"
            ));
        }
        groups.push(group.to_string());
    }
    if groups[0] != groups[1] {
        return Err(format!(
            "'store-check' and 'store' use different concurrency groups ({groups:?}) — two different tags' \
             runs could then both reach the Store at once, one in each job"
        ));
    }
    Ok(())
}

/// RFC-088 Amendment A1 §6/F6: a prior claim that this was already checked did not hold; nothing did.
/// `msix` has no job-level
/// `if:` of its own (a pre-release tag's hyphenated ref would then skip the whole job, and a skipped job
/// skips every job that needs it — store-check, then publish, then crates and store, which must still
/// publish the GitHub release and crates.io on such a tag). Every step in `msix` that actually packages
/// instead carries its own `steps.decide.outputs.skip` condition; `store-check` and `store` each take their
/// skip decision from the job before them, rather than re-deriving the same pre-release-tag-shape test.
fn check_pre_release_chain(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let jobs = jobs_of(&doc)?;
    let map = jobs.as_mapping().ok_or("'jobs' is not a mapping")?;

    let find_job = |name: &str| -> Result<&Yaml, String> {
        map.iter()
            .find(|(k, _)| k.as_str() == Some(name))
            .map(|(_, v)| v)
            .ok_or_else(|| format!("no job named '{name}'"))
    };
    let find_step = |job: &Yaml, step_name: &str| -> Result<(), String> {
        let steps = job
            .as_mapping_get("steps")
            .and_then(Yaml::as_vec)
            .ok_or("job has no 'steps' sequence")?;
        let step = steps
            .iter()
            .find(|s| s.as_mapping_get("name").and_then(Yaml::as_str) == Some(step_name))
            .ok_or_else(|| format!("no step named '{step_name}'"))?;
        let run_text = step
            .as_mapping_get("run")
            .and_then(Yaml::as_str)
            .unwrap_or("");
        let if_text = step
            .as_mapping_get("if")
            .and_then(Yaml::as_str)
            .unwrap_or("");
        if !(run_text.contains("needs.msix.outputs.skip")
            || run_text.contains("needs.store-check.outputs.skip")
            || if_text.contains("needs.msix.outputs.skip")
            || if_text.contains("needs.store-check.outputs.skip"))
        {
            return Err(format!(
                "step '{step_name}' does not read the previous job's own 'outputs.skip' — it would be \
                 re-deriving the pre-release-tag-shape test a second time instead of reusing the decision"
            ));
        }
        Ok(())
    };

    let msix = find_job("msix")?;
    if msix.as_mapping_get("if").is_some() {
        return Err(
            "job 'msix' has its own 'if:' — a pre-release tag would then skip the whole job, which would \
             also skip store-check, publish, crates and store"
                .to_string(),
        );
    }
    let msix_steps = msix
        .as_mapping_get("steps")
        .and_then(Yaml::as_vec)
        .ok_or("job 'msix' has no 'steps' sequence")?;
    for step in msix_steps {
        let name = step
            .as_mapping_get("name")
            .and_then(Yaml::as_str)
            .unwrap_or("<unnamed>");
        // The decision step and the checkout run unconditionally, by design — neither packages anything.
        if matches!(
            name,
            "Decide whether to package an MSIX" | "Checkout repository"
        ) {
            continue;
        }
        let if_text = step
            .as_mapping_get("if")
            .and_then(Yaml::as_str)
            .unwrap_or("");
        // Amendment A1 §4's two rehearsal-only steps run only on workflow_dispatch, with no
        // steps.decide.outputs.skip condition at all — they are deliberately outside this chain, never part
        // of real packaging on a tag push, so they are not required to carry it.
        let is_dispatch_only = if_text == "github.event_name == 'workflow_dispatch'";
        if is_dispatch_only {
            continue;
        }
        if !if_text.contains("steps.decide.outputs.skip") {
            return Err(format!(
                "msix step '{name}' has if: {if_text:?} — every step that actually packages must read \
                 steps.decide.outputs.skip, or a real failure inside it could be masked on a pre-release tag"
            ));
        }
    }

    find_step(find_job("store-check")?, "Decide whether to check")?;
    find_step(find_job("store")?, "Decide whether to submit")?;
    Ok(())
}

fn assert_all_pass(text: &str) {
    check_job_graph(text).unwrap();
    check_publishing_jobs_push_only(text).unwrap();
    check_environments_scoped(text).unwrap();
    check_sign_in_permission_unique(text).unwrap();
    check_actions_pinned(text).unwrap();
    check_no_dangerous_conditionals(text).unwrap();
    check_concurrency_group(text).unwrap();
    check_pre_release_chain(text).unwrap();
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
        "      cancel-in-progress: false\n    outputs:",
        "      cancel-in-progress: false\n    permissions:\n      id-token: write\n    outputs:",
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

    // Amendment A1 §6/F6: an environment smuggled in via the mapping form, on a job that must have none —
    // the original check's `.as_str()`-only read would have seen `None` here too and wrongly agreed.
    let mutated = text.replacen(
        "  build:\n    name: ${{ matrix.name }}\n    needs: [notes, dependencies, third_party_licenses]\n    runs-on: ${{ matrix.os }}",
        "  build:\n    name: ${{ matrix.name }}\n    needs: [notes, dependencies, third_party_licenses]\n    runs-on: ${{ matrix.os }}\n    environment:\n      name: crates-io",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_environments_scoped(&mutated).is_err(),
        "'build' gaining environment: {{ name: crates-io }} (the mapping form) was not caught"
    );

    // a workflow-wide permissions: write-all grant would hand every job crates.io's own sign-in permission
    let mutated = text.replacen(
        "permissions:\n  contents: read\n\ndefaults:",
        "permissions: write-all\n\ndefaults:",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_sign_in_permission_unique(&mutated).is_err(),
        "a workflow-wide 'permissions: write-all' was not caught"
    );

    // an action pinned to a tag, written with its dash and 'uses:' on the same line
    let mutated = text.replacen(
        "      - name: Checkout repository\n        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7\n        with:\n          fetch-depth: 0",
        "      - uses: actions/checkout@v7\n        with:\n          fetch-depth: 0",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_actions_pinned(&mutated).is_err(),
        "'- uses:' on one line, pinned to a tag, was not caught"
    );

    // always() finds its way into an 'if:' - exactly what the skip chains are built to avoid
    let mutated = text.replacen(
        "        if: steps.decide.outputs.skip != 'true'\n        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8\n        with:\n          name: release-Windows-x64",
        "        if: always()\n        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8\n        with:\n          name: release-Windows-x64",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_no_dangerous_conditionals(&mutated).is_err(),
        "'if: always()' was not caught"
    );

    // store's own concurrency group stops cancelling a running submission mid-flight
    let mutated = text.replacen(
        "    concurrency:\n      group: microsoft-store-submission\n      cancel-in-progress: false\n    steps:\n      - name: Decide whether to submit",
        "    concurrency:\n      group: microsoft-store-submission\n      cancel-in-progress: true\n    steps:\n      - name: Decide whether to submit",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_concurrency_group(&mutated).is_err(),
        "'store' gaining cancel-in-progress: true was not caught"
    );

    // msix gains its own job-level 'if:', the pre-RFC-088-Amendment-A1 shape that would skip the whole job
    // (and everything needing it) on a pre-release tag
    let mutated = text.replacen(
        "  msix:\n    name: Windows MSIX package\n    needs: build\n    runs-on: windows-latest",
        "  msix:\n    name: Windows MSIX package\n    needs: build\n    if: github.event_name != 'push' || github.ref_name != 'this-cannot-happen'\n    runs-on: windows-latest",
        1,
    );
    assert_ne!(mutated, text, "the mutation changed nothing");
    assert!(
        check_pre_release_chain(&mutated).is_err(),
        "'msix' gaining its own job-level 'if:' was not caught"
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
        "scripts/store-upload-prep.sh",
        "scripts/test-store-check.sh",
        "scripts/test-store-release-notes.sh",
        "scripts/test-store-upload-prep.sh",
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

/// Amendment A1 §7: `release_scripts` runs on its own narrower filter now
/// (`^scripts/|^\.github/workflows/release\.yaml$|^\.github/workflows/ci\.yaml$`), not the broad `test` one —
/// every `scripts/*.sh` file and `release.yaml`/`ci.yaml` themselves must match it, and an ordinary code path
/// elsewhere must not, or the 12-minute mutation run would still pay for changes that cannot touch it.
#[test]
fn ci_yaml_s_release_scripts_filter_is_narrower_than_the_broad_one() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yaml");
    let ci = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let marker =
        "matches '^scripts/|^\\.github/workflows/release\\.yaml$|^\\.github/workflows/ci\\.yaml$'";
    assert!(
        ci.contains(marker),
        "ci.yaml's release_scripts path filter is not what this test expects — re-check it by hand"
    );
    for path in [
        ".github/workflows/release.yaml",
        ".github/workflows/ci.yaml",
        "scripts/install-msstore.sh",
        "scripts/store-upload-prep.sh",
        "scripts/test-store-upload-prep.sh",
    ] {
        let matches = path.starts_with("scripts/")
            || path == ".github/workflows/release.yaml"
            || path == ".github/workflows/ci.yaml";
        assert!(
            matches,
            "{path} should match release_scripts's own filter but this test says it does not"
        );
    }
    for path in [
        "crates/knotra-app/tests/release_workflow_structure.rs",
        "crates/knotra-app/src/view/dashboard.rs",
        "CHANGELOG.md",
    ] {
        let matches = path.starts_with("scripts/")
            || path == ".github/workflows/release.yaml"
            || path == ".github/workflows/ci.yaml";
        assert!(
            !matches,
            "{path} should NOT match release_scripts's own filter, but this test says it does — an ordinary \
             code change would then still pay for the 12-minute mutation run"
        );
    }
}
