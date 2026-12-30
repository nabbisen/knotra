use super::*;

/// First-level (plain-language) keys must not leak developer jargon.
/// Expert terms remain available behind "Show details" via the technical
/// keys (status.*, card.*, action.*), but the plain.* and tier.* layers
/// are what non-technical users read first.
const FIRST_LEVEL_PREFIXES: &[&str] = &["plain.", "tier.", "workspace.", "dashboard.", "filter."];

/// Words that must never appear in first-level English wording.
///
/// RFC-073 A8 handoff Amendment A1 §2: "uncommitted" (and "commit",
/// the verb it names) are first-level vocabulary now — "Uncommitted
/// changes" replaces "Unsaved work" precisely because it says, in
/// plain words, what the user needs to do next. The exemption this
/// list once needed for "commit" (`filter.ahead`/
/// `dashboard.progress.ahead`, below) is gone with it, not merely
/// emptied.
const FORBIDDEN_EN: &[&str] = &[
    "fetch", "pull", "tag", "branch", "conflict", "detached", "upstream", "rollback", "execute",
    "cli", "stash", "merge", "repo",
];

#[test]
fn first_level_wording_has_no_developer_jargon() {
    let en = en_strings();
    // Collect every violation across every key before asserting, and
    // sort by key, so the failure output does not depend on
    // `HashMap`'s non-deterministic iteration order and never hides a
    // second violation behind the first one `assert!` would have hit.
    let mut violations: Vec<(Key, &'static str)> = Vec::new();
    for (key, value) in en.iter() {
        if !FIRST_LEVEL_PREFIXES.iter().any(|p| key.starts_with(p)) {
            continue;
        }
        let lower = value.to_lowercase();
        for bad in FORBIDDEN_EN {
            // RFC-077 D4: the Stopped sentence for a merge names the
            // operation it undid, by the RFC's own verbatim table —
            // the same "which action" naming "cherry-pick"/"revert"/
            // "rebase" already do in their own sibling keys, none of
            // which `FORBIDDEN_EN` lists.
            if *bad == "merge" && *key == "plain.resolve.stopped.merge" {
                continue;
            }
            if lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == *bad)
            {
                violations.push((*key, *bad));
            }
        }
    }
    violations.sort_unstable();
    assert!(
        violations.is_empty(),
        "first-level keys contain forbidden developer terms (move \
         expert wording behind \"Show details\"): {}",
        violations
            .iter()
            .map(|(key, bad)| format!("`{key}` contains `{bad}` ({:?})", en[key]))
            .collect::<Vec<_>>()
            .join("; ")
    );
}

/// RFC-073 A8 handoff Amendment A1 §2: "unsaved"/「未保存」 is not used
/// for a project's state anywhere, under any key — not only the
/// first-level ones `first_level_wording_has_no_developer_jargon`
/// above already scopes to. **Seen failing first**, before the §2
/// rename, against `plain.status.unsaved_work`, `filter.dirty`,
/// `plain.get_latest.note_unsaved`, `plain.release.blocker_unsaved`,
/// `plain.switch.reason_dirty`/`dirty_hint`, and their Japanese
/// counterparts.
#[test]
fn no_catalog_value_says_unsaved_anywhere() {
    for (locale_name, strings) in [("en", en_strings()), ("ja", ja_strings())] {
        for (key, value) in strings.iter() {
            let lower = value.to_lowercase();
            assert!(
                !lower.contains("unsaved") && !value.contains("未保存"),
                "{locale_name} key `{key}` = {value:?} still says \"unsaved\"/「未保存」 — \
                 a project's state is \"uncommitted changes\" everywhere now"
            );
        }
    }
}

/// RFC-089 D5: "Rollback"/"atomically" are VCS/engineering terms;
/// History, the release window and the result strip now say the same
/// things in plain words ("Undo"/"Undone", "Every project gets the
/// release point, or none does."). Scanned across the *whole* catalog,
/// not only the first-level prefixes above — `history.*` (where three
/// of the four retired keys live) is not one of them.
#[test]
fn no_catalog_value_says_rollback_or_atomically_anywhere() {
    for (locale_name, strings) in [("en", en_strings()), ("ja", ja_strings())] {
        for (key, value) in strings.iter() {
            let lower = value.to_lowercase();
            assert!(
                !lower.contains("rollback") && !lower.contains("atomic"),
                "{locale_name} key `{key}` = {value:?} still says \"rollback\"/\"atomic\" — \
                 plain words now say the same thing"
            );
            assert!(
                !value.contains("ロールバック"),
                "{locale_name} key `{key}` = {value:?} still says 「ロールバック」"
            );
        }
    }
}

/// RFC-073 A8 handoff §1 W9, written for real by Amendment A3 — the
/// original handoff round claimed this done but never wrote it:
/// `plain.release.fix_one`'s 「保存前に1件修正してください。」 still had no
/// space before 件, undetected. A Japanese count is
/// "the number, one space, then 件" everywhere — a digit or a `}`
/// (an unexpanded `{n}` placeholder) sitting directly before 件 means
/// either a literal count was typed into the catalog instead of being
/// formatted in, or a placeholder lost its own trailing space.
///
/// This only scans the catalog's own stored values; the *composed*
/// `✓ {n} {suffix}` and `{label}: {n} {suffix}` strings `selection_bar`
/// builds at render time are checked separately, by
/// `selection_bar::tests::selected_count_line_is_exact_in_both_languages`
/// and `hidden_count_line_is_exact_in_both_languages` — this crate has
/// no `AppState` to render them against.
///
/// **Seen failing first**, against `plain.release.fix_one`'s
/// unspaced 「1件」.
#[test]
fn no_japanese_count_sits_directly_against_ken() {
    let ja = ja_strings();
    for (key, value) in ja.iter() {
        for (i, _) in value.match_indices('件') {
            if i == 0 {
                continue;
            }
            let before = value[..i].chars().next_back().unwrap();
            assert!(
                !before.is_ascii_digit() && before != '}',
                "ja key `{key}` = {value:?} has `{before}` directly before 件 — \
                 a count must read \"the number, one space, then 件\""
            );
        }
    }
}

/// RFC-073 A8 handoff §1 D19, written for real by Amendment A3 §1
/// (the original round renamed most result words but
/// missed `history.status_success`'s own 「成功」 and
/// `plain.activity.skipped_count`'s own 「対象外」, both visible live in
/// `setting-a-after/04-history.png` and the plan dialog). Every key
/// that shows one project's or one run's whole result, in Japanese, is
/// one of exactly six words. 「対象外」 keeps its own, different,
/// correct meaning in `plain.selection.hidden_suffix` ("not included",
/// a selection fact, never an operation's result) — not in this list,
/// and not touched by this test.
///
/// **Seen failing first**, against `history.status_success` = 「成功」
/// (not one of the six).
#[test]
fn japanese_result_words_are_only_the_six_the_handoff_names() {
    const RESULT_WORD_KEYS: &[&str] = &[
        "plain.activity.succeeded",
        "plain.activity.failed",
        "plain.result.done",
        "plain.result.failed",
        "plain.result.skipped",
        "history.status_success",
        "history.status_partial",
        "history.status_skipped",
        "history.status_failed",
        "history.status_rollback_failed",
        "history.rollback_note",
    ];
    // RFC-089 D5 renamed two of these six: "ロールバック済み"/
    // "ロールバック失敗" -> "取り消し済み"/"取り消し失敗".
    const ALLOWED: &[&str] = &[
        "完了",
        "失敗",
        "スキップ",
        "一部失敗",
        "取り消し済み",
        "取り消し失敗",
    ];
    let ja = ja_strings();
    for key in RESULT_WORD_KEYS {
        let value = ja
            .get(key)
            .unwrap_or_else(|| panic!("missing ja key `{key}`"));
        assert!(
            ALLOWED.contains(value),
            "ja key `{key}` = {value:?} is not one of the six result words D19 names: \
             {ALLOWED:?}"
        );
    }
}

/// Every key defined in either catalog must also exist in the other —
/// **every** key, not only first-level ones (RFC-038 Stage 1, §3b).
///
/// Before this stage the check was scoped to `FIRST_LEVEL_PREFIXES`
/// because `settings.*`/`history.*` (and everything else outside that
/// list) had stayed symmetric by discipline alone, with nothing
/// enforcing it. Measured before widening the check: 381 English keys,
/// 381 Japanese, zero gaps in either direction — so this widening finds
/// nothing new today; it exists to catch the *next* omission, including
/// the ~16 `settings.*`/`history.*` keys this stage is about to add to
/// namespaces `FIRST_LEVEL_PREFIXES` never covered.
#[test]
fn all_keys_are_localised_in_both_catalogs() {
    let en = en_strings();
    let ja = ja_strings();
    for key in en.keys() {
        assert!(
            ja.contains_key(key),
            "key `{key}` is missing from the Japanese catalog"
        );
    }
    for key in ja.keys() {
        assert!(
            en.contains_key(key),
            "key `{key}` is missing from the English catalog"
        );
    }
}

/// A catalog test: a template's `{name}` placeholders
/// are a contract with its call site, so both locales must offer
/// exactly the same set — a template that gains `{failed}` in English
/// but not Japanese would silently print the literal `{failed}` in
/// the Japanese UI instead of failing anywhere else.
///
/// `{n} and {n}` would collect as `{"n"}` (a `HashSet`, not a count),
/// matching `placeholders::fill`'s own `replacen(..., 1)` limit: a
/// template never repeats one placeholder name twice, so this check
/// does not need to either.
fn placeholder_names(value: &str) -> std::collections::HashSet<&str> {
    let mut names = std::collections::HashSet::new();
    let mut rest = value;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        names.insert(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
    }
    names
}

#[test]
fn every_templates_placeholders_match_across_both_locales() {
    let en = en_strings();
    let ja = ja_strings();
    for (key, en_value) in en.iter() {
        let Some(ja_value) = ja.get(key) else {
            continue; // `all_keys_are_localised_in_both_catalogs` reports this.
        };
        let en_names = placeholder_names(en_value);
        let ja_names = placeholder_names(ja_value);
        assert_eq!(
            en_names, ja_names,
            "key `{key}` has placeholders {en_names:?} in English but \
             {ja_names:?} in Japanese -- both locales must name the same set"
        );
    }
}

/// RFC-073 D16/Stage 4 item 2: "Check" means only "check for updates" —
/// every English value that uses the standalone word "Check"/"check"
/// (not "checking"/"checked"/"checks", read literally as a different
/// word) must belong to the one meaning D16's three phrases name:
/// "Check for updates", "Only check for updates", "Ready check". A
/// value qualifies by containing `"for updates"` or `"ready check"`
/// (case-insensitive, either substring, anywhere in the value) — not
/// by exact phrase match alone, since D16's own new text wraps the
/// phrase ("**Check all projects for updates**" —
/// `palette.action.check_all`) rather than always repeating it
/// verbatim.
///
/// Amendment A7 §2 reworded the four values Stage 4 had found and
/// exempted here (`plain.get_latest.note_uncommitted`,
/// `plain.empty.welcome_body`, `plain.release.blocker_unreadable`,
/// `plain.switch.dirty_hint`) — the owner-approved texts no longer use
/// "check" at all (`note_uncommitted`'s own "only checks for updates" is
/// the plural/gerund form this test's own word-boundary match
/// deliberately does not catch, same as "Checking…" elsewhere), so the
/// exemption list these once needed is gone with them, not merely
/// emptied.
///
/// RFC-074 Amendment A2 D7 adds a fourth allowed phrase,
/// `"then get anything new"`: `plain.get_latest.action_check_then_get`
/// ("Check, then get anything new") is still D16's one meaning — a
/// `Pull` entry is checked for updates first, and gets anything new
/// the check finds — just worded by the owner as its own two-clause
/// sentence rather than wrapping "for updates".
#[test]
fn check_means_only_checking_for_updates() {
    let en = en_strings();
    let mut violations = Vec::new();
    for (key, value) in en.iter() {
        let lower = value.to_lowercase();
        let has_check_word = lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "check");
        if !has_check_word {
            continue;
        }
        let in_allowed_context = lower.contains("for updates")
            || lower.contains("ready check")
            || lower.contains("then get anything new");
        if !in_allowed_context {
            violations.push(format!("{key} = {value:?}"));
        }
    }
    assert!(
        violations.is_empty(),
        "{} English value(s) use \"Check\"/\"check\" outside \"Check for \
         updates\", \"Only check for updates\" or \"Ready check\":\n{}",
        violations.len(),
        violations.join("\n")
    );
}

// -------------------------------------------------------------------
// RFC-042: catalog integrity guards. Both scan `crates/` source text —
// regexes over Rust source, not a real parser — which the RFC itself
// names as a known hazard ("two of my own measurements... came back
// wrong from regexes over Rust source"). R3: each was proven to fail
// on a planted violation before being trusted; see the review request
// for the exact failure message observed.
// -------------------------------------------------------------------

/// Recursively collect every `.rs` file under `dir`. No
/// filesystem-walking dependency exists in this crate, and `crates/` is
/// under 100 files — small enough that a hand-rolled walk is simpler
/// than adding one for two tests.
fn rust_files_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(rust_files_under(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

/// `crates/`, resolved from this crate's own manifest directory —
/// `knotra-ui` lives at `crates/knotra-ui`, so one `..` reaches it.
fn crates_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// `rust_files_under(crates_dir())` includes this file's own source —
/// both guards below scan `crates/` for the literal text patterns they
/// themselves are implemented with (`.t("` and `"...` in their own
/// doc comments and string literals), so scanning this file finds
/// those patterns describing themselves, not real call sites. `i18n.rs`
/// is the catalog's own implementation, never a *consumer* calling
/// `.t(...)` on itself, so excluding it costs no real coverage.
/// Confirmed by observing the exact false positives this produced
/// before the exclusion was added (see the review request).
///
/// Deliberately **not** the "implementation source only"
/// helper: these three tests scan test code on purpose (see
/// `skip_reason_never_routes_through_t`'s own doc comment below), so a
/// blanket test-file exclusion would silently narrow what they check.
/// The only files excluded are the two that describe these very
/// patterns about themselves — `i18n.rs`/`catalog_sentence_guard.rs`
/// and, since each one's own tests moved into a sibling
/// `tests.rs` that repeats the same self-describing text, anything
/// under their own `i18n/`/`catalog_sentence_guard/` directory too.
fn is_scan_target(path: &std::path::Path) -> bool {
    // `catalog_sentence_guard.rs` is the same kind of
    // self-describing exception `i18n.rs` already is above -- its own
    // source contains the literal text `.t("` inside a string literal
    // (`call.contains(".t(")`), which this raw text scan cannot tell
    // apart from a real call site.
    for self_describing in ["i18n", "catalog_sentence_guard"] {
        if path.ends_with(format!("{self_describing}.rs"))
            || path.components().any(|c| c.as_os_str() == self_describing)
        {
            return false;
        }
    }
    true
}

/// Extract every key named in a literal `.t("key")` call — the form
/// `state.t("...")`/`self.t("...")` — from `source`. Cannot and does
/// not try to see dynamically built keys (`err.i18n_key()` and
/// friends) — RFC-042 D2 accepts that gap explicitly; D3 (the
/// `debug_assert!` in `Catalog::t`) covers those instead.
fn literal_t_call_keys(source: &str) -> Vec<&str> {
    let mut keys = Vec::new();
    let mut rest = source;
    while let Some(pos) = rest.find(".t(\"") {
        let after = &rest[pos + 4..];
        let Some(end) = after.find('"') else { break };
        keys.push(&after[..end]);
        rest = &after[end + 1..];
    }
    keys
}

#[test]
fn every_literal_t_call_names_an_existing_key() {
    let en = en_strings();
    let files = rust_files_under(&crates_dir());
    assert!(
        files.len() > 50,
        "found only {} .rs files under crates/ -- path resolution is \
         broken (expected 90+), not that nothing needed checking",
        files.len()
    );

    let mut missing = Vec::new();
    for file in files.iter().filter(|f| is_scan_target(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        for key in literal_t_call_keys(&source) {
            if !en.contains_key(key) {
                missing.push(format!("{key} (in {})", file.display()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "these literal .t(\"...\") calls name a key absent from \
         en_strings(): {missing:?}"
    );
}

/// Extract the RHS of every `field = ...;` assignment to `field` from
/// `source`, bounded by the first depth-0 `;` — not a parser, so
/// nesting is tracked by counting all of `([{`/`)]}` together rather
/// than matching bracket types, which is sufficient to find the true
/// top-level statement terminator without needing to distinguish them.
fn assignment_rhs<'a>(source: &'a str, field: &str) -> Vec<&'a str> {
    let marker = format!("{field} = ");
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(pos) = rest.find(&marker) {
        let body = &rest[pos + marker.len()..];
        let mut depth = 0i32;
        let mut end = None;
        for (i, c) in body.char_indices() {
            match c {
                '(' | '{' | '[' => depth += 1,
                ')' | '}' | ']' => depth -= 1,
                ';' if depth == 0 => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        found.push(&body[..end]);
        rest = &body[end..];
    }
    found
}

#[test]
fn status_bar_and_settings_save_msg_always_route_through_t() {
    let files = rust_files_under(&crates_dir());
    assert!(
        files.len() > 50,
        "found only {} .rs files under crates/ -- path resolution is \
         broken (expected 90+), not that nothing needed checking",
        files.len()
    );

    let mut violations = Vec::new();
    for file in files.iter().filter(|f| is_scan_target(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        for field in ["status_bar", "settings_save_msg"] {
            for rhs in assignment_rhs(&source, field) {
                let has_string_literal = rhs.contains('"');
                let has_t_call = rhs.contains(".t(");
                if has_string_literal && !has_t_call {
                    violations.push(format!("{field} in {}: {rhs}", file.display()));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "these assignments contain a string literal with no `.t(...)` \
         call anywhere in the expression: {violations:?}"
    );
}

/// The struct-literal sibling of `assignment_rhs`: extracts the RHS of
/// every `field: ...,` struct-literal assignment to `field` from
/// `source`, bounded by the first depth-0 `,` rather than `;`. Needed
/// because most `skip_reason` writers use struct-literal syntax
/// (`ProjectOperationResult { skip_reason: ..., .. }`), the form
/// `assignment_rhs` was not built to bound. Also matches a field
/// *declaration* (`pub skip_reason: Option<String>,`) — harmless, since
/// a type has no `.t(` in it and the check below only flags that
/// substring's presence.
fn struct_literal_rhs<'a>(source: &'a str, field: &str) -> Vec<&'a str> {
    let marker = format!("{field}: ");
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(pos) = rest.find(&marker) {
        let body = &rest[pos + marker.len()..];
        let mut depth = 0i32;
        let mut end = None;
        for (i, c) in body.char_indices() {
            match c {
                '(' | '{' | '[' => depth += 1,
                ')' | '}' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        found.push(&body[..end]);
        rest = &body[end..];
    }
    found
}

/// RFC-046 D5: the mirror of `status_bar_and_settings_save_msg_always_route_through_t`,
/// opposite polarity — that test asserts certain fields **must** route
/// through `t()`; this one asserts `skip_reason` **never** does.
/// `skip_reason` is a stable `RetryExclusionReason` code (D1), persisted
/// to disk and reloaded at startup — a `t()` call baked into it would
/// permanently freeze whatever locale was active at write time into a
/// user's history (RFC-046's Problem section). Scans both assignment
/// shapes seen in this codebase: `field = ...;` (`app/sync.rs:49`) and
/// `field: ...,` (every other writer). No test-file exclusion is
/// needed — once `tests.rs`'s one prose fixture becomes a code (RFC-046
/// R8), no test assigns `skip_reason` through `t()` either, so scanning
/// everything `is_scan_target` already allows is simpler and stricter
/// than carving out an exception.
#[test]
fn skip_reason_never_routes_through_t() {
    let files = rust_files_under(&crates_dir());
    assert!(
        files.len() > 50,
        "found only {} .rs files under crates/ -- path resolution is \
         broken (expected 90+), not that nothing needed checking",
        files.len()
    );

    let mut violations = Vec::new();
    for file in files.iter().filter(|f| is_scan_target(f)) {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let mut rhs_values = assignment_rhs(&source, "skip_reason");
        rhs_values.extend(struct_literal_rhs(&source, "skip_reason"));
        for rhs in rhs_values {
            if rhs.contains(".t(") {
                violations.push(format!("skip_reason in {}: {rhs}", file.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "RFC-046 D1: skip_reason must hold a stable RetryExclusionReason \
         code, never rendered text -- these assignments route through \
         `.t(...)`: {violations:?}"
    );
}

#[test]
fn japanese_dashboard_filters_do_not_retain_english_direction_labels() {
    let ja = ja_strings();
    for key in ["filter.behind", "filter.ahead"] {
        let value = ja.get(key).expect("Japanese filter translation");
        assert!(!value.contains("Behind"), "{key} retained English Behind");
        assert!(!value.contains("Ahead"), "{key} retained English Ahead");
    }
}

/// `en_strings`/`ja_strings` build their catalog with repeated `m.insert`
/// calls into a `HashMap`, so a re-inserted key silently overwrites the
/// earlier value instead of failing to compile or panicking at runtime.
/// The resolved-map assertions above can't see this class of defect
/// (they only ever observe the map's, i.e. the *last* insert's, value),
/// so this test scans the source text directly for a key inserted twice
/// within the same catalog function. Each function's body is bounded by
/// its own closing brace (`\n}`), not by the next `fn`, because
/// `ja_strings` is the last top-level function in the file — bounding on
/// `\nfn ` would run to end-of-file and misattribute duplicates found
/// inside this test module to `ja_strings`.
#[test]
fn catalog_functions_insert_each_key_only_once() {
    let source = include_str!("../i18n.rs");
    for fn_name in ["en_strings", "ja_strings"] {
        let marker = format!("fn {fn_name}(");
        let start = source
            .find(&marker)
            .unwrap_or_else(|| panic!("could not locate fn {fn_name}"));
        let body = &source[start..];
        let body = &body[..body.find("\n}").unwrap_or(body.len())];
        if fn_name == "ja_strings" {
            assert!(
                !body.contains("mod tests"),
                "ja_strings body escaped its function"
            );
        }

        let mut seen = std::collections::HashSet::new();
        let mut duplicates = Vec::new();
        let mut rest = body;
        while let Some(pos) = rest.find("m.insert(") {
            rest = &rest[pos + "m.insert(".len()..];
            if let Some(key) = rest
                .trim_start()
                .strip_prefix('"')
                .and_then(|after_quote| after_quote.find('"').map(|end| &after_quote[..end]))
                && !seen.insert(key)
            {
                duplicates.push(key.to_owned());
            }
        }

        assert!(
            duplicates.is_empty(),
            "{fn_name} inserts these keys more than once: {duplicates:?}"
        );
    }
}
