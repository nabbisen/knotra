use crate::tests::source_files::implementation_source_files;

fn view_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view")
}

const NAMES: &[&str] = &[
    "on_press_maybe(",
    "on_submit_maybe(",
    "secondary_control_maybe(",
    "primary_control_maybe(",
    "danger_control_maybe(",
    "ghost_control_maybe(",
    "reasoned_control_maybe(",
    // RFC-089 D6: `changelog.rs`'s project picker moved from
    // `ghost_control_maybe` to this, a disabled-capable call in its own
    // right (`on_toggle: Option<...>`).
    "checkbox_control_maybe(",
    // RFC-089 Amendment A1 §1: `reasoned_control_maybe`'s own borderless-
    // row twin (`shell.rs`'s workspace switcher) — same `Option<Message>`/
    // `id` shape.
    "reasoned_ghost_row_maybe(",
];

/// RFC-033 Amendment A3, H3: the same normalization
/// `danger_control_ids_guard.rs` uses — strip all whitespace, keep
/// only the suffix from `"ids::"` onward — so a fully-qualified call
/// site and a shortened one (a local `use` already strips the
/// `crate::view::` prefix) name the same control. Duplicated rather
/// than shared across the two guard modules, the same tradeoff
/// `rust_files_under`/`view_dir` already accept in both.
fn normalize_id_expression(expr: &str) -> String {
    let no_whitespace: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    let from_ids = match no_whitespace.find("ids::") {
        Some(i) => &no_whitespace[i..],
        None => &no_whitespace,
    };
    // Keep only the dotted call path, not its own arguments (which
    // differ per call even for the same control, e.g. `(&ws.id)` for
    // a per-row `Id`) or anything chained after the call closes.
    match from_ids.find('(') {
        Some(i) => from_ids[..i].to_owned(),
        None => from_ids.to_owned(),
    }
}

/// The nearest enclosing `fn` name above line `at` (0-indexed) in
/// `lines` — the identity for a site with no `ids::` expression of
/// its own to name it by at all: a generic builder taking `id` as a
/// parameter (the real `Id` differs per caller and is not the
/// relevant fact for this guard), or a genuinely per-row dynamic
/// control with no static `Id` anywhere in its own construction.
fn enclosing_fn_name(lines: &[&str], at: usize) -> Option<String> {
    lines[..at].iter().rev().find_map(|line| {
        let trimmed = line.trim_start().trim_start_matches("pub ");
        let after_fn = trimmed.strip_prefix("fn ")?;
        let name_end = after_fn.find(['<', '(', ' '])?;
        Some(after_fn[..name_end].to_owned())
    })
}

/// Every real disabled-capable call site in `source`, as `(line
/// number, call name, identity)` — whole-line comments dropped first
/// (a mention of one of these names in prose is not a call). `source`
/// itself is only ever a file `implementation_source_files` already
/// selected (never a `tests.rs` file, so there is no
/// `mod tests` boundary left to cut at here).
///
/// Identity: a normalized `ids::` expression found within 10 lines
/// either side of the call (covers both a trailing argument, the
/// common case, and a leading `.id(...)` set before `.on_press_maybe`
/// is chained on, or an id bound to a local a few lines above the
/// call), or else the nearest enclosing `fn`'s own name when no
/// `ids::` expression exists nearby at all.
fn disableable_call_sites_in(source: &str) -> Vec<(usize, &'static str, String)> {
    let live = source;
    let lines: Vec<&str> = live.lines().collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        for name in NAMES {
            if !line.contains(name) {
                continue;
            }
            // Forward first, nearest line first (the call's own
            // trailing argument, the common shape — a multi-line call
            // can have another control's own `ids::` sibling sitting
            // closer *behind* it than its own argument sits ahead of
            // it, e.g. `freezer.rs`'s `ghost_control_maybe(` for
            // Close with `show_details()`'s own call two lines
            // behind it but `done_close()`'s own argument four lines
            // ahead), only falling back to behind the call (a
            // leading `.id(...)` set before `.on_submit_maybe` is
            // chained on, or an id bound to a local a few lines
            // above) when nothing at all follows.
            let nearby_id = (1..=10)
                .find_map(|distance| {
                    let j = i.checked_add(distance)?;
                    let candidate = *lines.get(j)?;
                    (!candidate.trim_start().starts_with("//") && candidate.contains("ids::"))
                        .then(|| normalize_id_expression(candidate.trim().trim_end_matches(',')))
                })
                .or_else(|| {
                    (1..=10).find_map(|distance| {
                        let j = i.checked_sub(distance)?;
                        let candidate = lines[j];
                        (!candidate.trim_start().starts_with("//") && candidate.contains("ids::"))
                            .then(|| {
                                normalize_id_expression(candidate.trim().trim_end_matches(','))
                            })
                    })
                });
            let identity = nearby_id.unwrap_or_else(|| {
                format!("fn:{}", enclosing_fn_name(&lines, i).unwrap_or_default())
            });
            found.push((i + 1, *name, identity));
        }
    }
    found
}

/// The byte index, in `source`, of the first line of `lines[..line_idx]`
/// (0-indexed) -- `source.lines()` drops each `'\n'`, so every line's
/// own length needs `+ 1` back to land on the next line's own first
/// byte. This project's own text-scanning guards already assume Unix
/// line endings throughout (`disableable_call_sites_in` above, and
/// every sibling guard's own line-based scan); this helper makes the
/// same assumption, not a new one.
fn byte_offset_of_line(lines: &[&str], line_idx: usize) -> usize {
    lines[..line_idx].iter().map(|l| l.len() + 1).sum()
}

/// The byte index of the real `name`-tagged call's own opening `(`,
/// searching forward from `from_byte` in `source` -- every `name`
/// this module passes already ends in `(` (every entry in [`NAMES`]
/// already does, and `"dialog_footer("` is written out the same way),
/// so the paren is simply `name`'s own last byte once found.
fn call_open_paren(source: &str, name: &str, from_byte: usize) -> Option<usize> {
    debug_assert!(name.ends_with('('));
    source[from_byte..]
        .find(name)
        .map(|rel| from_byte + rel + name.len() - 1)
}

/// RFC-033 Amendment A4 §1: the byte index of the `)` matching the `(`
/// at `open_idx` in `source` -- `(`/`[`/`{` all deepen one shared
/// counter and `)`/`]`/`{` all shallow it (Rust syntax guarantees they
/// nest properly, so whichever closing bracket first brings the
/// counter back to zero is the real match for `open_idx`, and the
/// `c == b')'` check below is only a cheap extra sanity check, not
/// the real disambiguator), with string-literal contents skipped
/// (tracking `\"` escapes) so a reason sentence's own punctuation is
/// never mistaken for Rust syntax. `None` when the source ends with
/// the brackets still open -- the "the scan cannot parse this" case
/// H2 and H3/A4 §1 both ask to fail loudly on, never silently pass.
fn find_matching_close_paren(source: &str, open_idx: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(open_idx) != Some(&b'(') {
        return None;
    }
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &c) in bytes.iter().enumerate().skip(open_idx) {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                in_string = false;
            }
            continue;
        }
        match c {
            b'"' => in_string = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return (c == b')').then_some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits `args_text` (the text strictly between a call's own `(` and
/// `)`) on commas at depth 0, skipping string-literal contents the
/// same way [`find_matching_close_paren`] does, so a reason string's
/// own comma, or a nested call's own arguments, never produces a
/// spurious split. A trailing comma's own empty final piece is
/// dropped, matching every real call site in this file (each argument
/// list ends with one).
fn split_top_level_args(args_text: &str) -> Vec<&str> {
    let bytes = args_text.as_bytes();
    let mut parts = Vec::new();
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut start = 0usize;
    for (i, &c) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                in_string = false;
            }
            continue;
        }
        match c {
            b'"' => in_string = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(args_text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = args_text[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

/// RFC-033 Amendment A4 §1: a real `reasoned_control_maybe(` call
/// site's own fourth argument (its `reason`) must not be the literal
/// text `None` -- found by parsing the call's own argument list, not
/// by trusting the function's signature alone. `Err` names the file
/// and line for every way this can fail, including a call whose
/// argument list this scan cannot parse at all (never silently
/// skipped).
fn check_reasoned_control_maybe_reason(
    live: &str,
    lines: &[&str],
    line_idx: usize,
    file_name: &str,
    call_name: &str,
) -> Result<(), String> {
    let line_start = byte_offset_of_line(lines, line_idx);
    let open = call_open_paren(live, call_name, line_start)
        .ok_or_else(|| format!("{file_name}:{}: could not locate {call_name}", line_idx + 1))?;
    let close = find_matching_close_paren(live, open).ok_or_else(|| {
        format!(
            "{file_name}:{}: {call_name}...)'s argument list could not be \
             parsed (unbalanced brackets)",
            line_idx + 1
        )
    })?;
    let args = split_top_level_args(&live[open + 1..close]);
    let reason = args.get(3).ok_or_else(|| {
        format!(
            "{file_name}:{}: {call_name}...) has {} argument(s), expected at \
             least 4 (reason is the 4th)",
            line_idx + 1,
            args.len()
        )
    })?;
    if *reason == "None" {
        return Err(format!(
            "{file_name}:{}: {call_name}...)'s own reason argument is the \
             literal None",
            line_idx + 1
        ));
    }
    Ok(())
}

/// RFC-033 Amendment A4 §1: a `"reasoned-via-dialog-footer"` entry's
/// own control must sit inside, or be passed by name shortly after, a
/// real `dialog_footer(` call whose own fifth argument (its `reason`)
/// is likewise not the literal `None`. Two real shapes exist today
/// (this module's own doc comment): the control built inline as one
/// of `dialog_footer`'s own arguments, and the control built as a
/// local a few lines before its own later `dialog_footer(...)` call --
/// handled uniformly by picking whichever real `dialog_footer(` span
/// either contains this control's own call, or is the nearest one
/// starting after it (scanned in file order, so the first span
/// satisfying either condition is always the right one).
fn check_reasoned_via_dialog_footer_reason(
    live: &str,
    lines: &[&str],
    control_line_idx: usize,
    control_call_name: &str,
    file_name: &str,
) -> Result<(), String> {
    let control_line_start = byte_offset_of_line(lines, control_line_idx);
    let control_open =
        call_open_paren(live, control_call_name, control_line_start).ok_or_else(|| {
            format!(
                "{file_name}:{}: could not locate {control_call_name}",
                control_line_idx + 1
            )
        })?;

    let mut best: Option<(usize, usize)> = None;
    let mut search_from = 0usize;
    while let Some(rel) = live[search_from..].find("dialog_footer(") {
        let name_start = search_from + rel;
        let open = name_start + "dialog_footer(".len() - 1;
        let Some(close) = find_matching_close_paren(live, open) else {
            return Err(format!(
                "{file_name}: a dialog_footer(...) call (byte {name_start}) could not be \
                 parsed (unbalanced brackets)"
            ));
        };
        let contains = open <= control_open && control_open <= close;
        if contains || open > control_open {
            best = Some((open, close));
            break;
        }
        search_from = close + 1;
    }
    let (open, close) = best.ok_or_else(|| {
        format!(
            "{file_name}:{}: {control_call_name} is not inside, or followed by, any \
             dialog_footer(...) call",
            control_line_idx + 1
        )
    })?;
    let args = split_top_level_args(&live[open + 1..close]);
    let reason = args.get(4).ok_or_else(|| {
        format!(
            "{file_name}: dialog_footer(...) at byte {open} has {} argument(s), expected at \
             least 5 (reason is the 5th)",
            args.len()
        )
    })?;
    if *reason == "None" {
        return Err(format!(
            "{file_name}:{}: {control_call_name}'s own dialog_footer(...) passes None as \
             its reason",
            control_line_idx + 1
        ));
    }
    Ok(())
}

/// RFC-033 Amendment A2/A3, H3: every disabled-capable call site that
/// is not `reasoned_control_maybe` itself, named by file and
/// identity, with the category this module's own doc comment
/// explains. 29 entries today — the 38 real sites the scan finds,
/// minus the nine on `reasoned_control_maybe` directly (RFC-033
/// Amendment A2 D3 moved `selection_bar.rs`'s fetch/pull/switch onto
/// it), which need no entry (checked by name alone in the test below).
const ALLOW_LIST: &[(&str, &str, &str)] = &[
    (
        "settings.rs",
        "ids::settings::workspace_rename",
        "exempt-unreachable",
    ),
    (
        "settings.rs",
        "ids::settings::workspace_remove",
        "hand-rolled",
    ),
    (
        "settings.rs",
        "ids::settings::add_workspace",
        "exempt-unreachable",
    ),
    // RFC-033 Amendment A2 D3: fetch/pull/switch moved onto
    // `reasoned_control_maybe` directly (each now carries its own
    // action-specific reason, in its own column) and so need no entry
    // any more; only `tag` stays hand-rolled — it never had a reason of
    // its own.
    ("selection_bar.rs", "ids::selection_bar::tag", "hand-rolled"),
    (
        "command_palette.rs",
        "ids::palette::query",
        "exempt-not-visible",
    ),
    ("command_palette.rs", "fn:result_item", "hand-rolled"),
    (
        "shell.rs",
        "fn:icon_control_with_tooltip",
        "exempt-unreachable",
    ),
    ("shell.rs", "fn:header_icon_control", "exempt-unreachable"),
    (
        "add_project_modal.rs",
        "ids::add_project::next",
        "reasoned-via-dialog-footer",
    ),
    (
        "add_project_modal.rs",
        "ids::add_project::add",
        "reasoned-via-dialog-footer",
    ),
    (
        "add_project_modal.rs",
        "ids::add_project::search_add",
        "reasoned-via-dialog-footer",
    ),
    (
        "activity_strip.rs",
        "ids::activity_strip::retry",
        "hand-rolled",
    ),
    (
        "workspace_manager.rs",
        "ids::workspace_manager::confirm",
        "reasoned-via-dialog-footer",
    ),
    (
        "workspace_manager.rs",
        "ids::workspace_manager::confirm_delete",
        "reasoned-via-dialog-footer",
    ),
    ("row.rs", "fn:row_action_control", "exempt-prior-decision"),
    ("toolbar.rs", "fn:select_mode_button", "hand-rolled"),
    ("context_switch.rs", "fn:switch_modal", "hand-rolled"),
    (
        "context_switch.rs",
        "ids::context_switch::confirm",
        "reasoned-via-dialog-footer",
    ),
    (
        "changelog.rs",
        "ids::changelog::generate",
        "reasoned-via-dialog-footer",
    ),
    (
        "changelog.rs",
        "ids::changelog::project_toggle",
        "exempt-self-evident",
    ),
    (
        "smart_pull.rs",
        "ids::smart_pull::review_retry",
        "reasoned-via-dialog-footer",
    ),
    (
        "smart_pull.rs",
        "ids::smart_pull::start",
        "reasoned-via-dialog-footer",
    ),
    (
        "smart_pull.rs",
        "fn:pick_disposition_btn",
        "exempt-self-evident",
    ),
    (
        "conflict.rs",
        "ids::resolve::stop_this_fix",
        "reasoned-via-dialog-footer",
    ),
    (
        "conflict.rs",
        "ids::resolve::done_close",
        "reasoned-via-dialog-footer",
    ),
    (
        "freezer.rs",
        "ids::freezer::check_readiness",
        "reasoned-via-dialog-footer",
    ),
    (
        "freezer.rs",
        "ids::freezer::save",
        "reasoned-via-dialog-footer",
    ),
    (
        "freezer.rs",
        "ids::freezer::done_close",
        "exempt-self-evident",
    ),
];

const RECOGNIZED_CATEGORIES: &[&str] = &[
    "reasoned-via-dialog-footer",
    "hand-rolled",
    "exempt-unreachable",
    "exempt-not-visible",
    "exempt-self-evident",
    "exempt-prior-decision",
];

/// RFC-033 Amendment A2/A3, H3 (presence), made exact by Amendment A4
/// §1 (the reason itself): every real site, checked
/// individually — a `reasoned_control_maybe` site's own fourth
/// argument, or a `"reasoned-via-dialog-footer"` entry's own
/// `dialog_footer(...)`'s fifth argument, must not be the literal
/// `None`; every other site must appear in [`ALLOW_LIST`] under a
/// category this module recognizes, matched by its own file and
/// identity, not just counted.
///
/// The presence mutations H3 asked to show, each confirmed directly in
/// a temporary, reverted edit (never committed) — the count-based
/// guard this replaces could not have caught any of them, since none
/// of the three changes the total count:
/// - **an unlisted site** — a real (non-comment, so the scan's own
///   whole-line-comment skip does not hide it) `primary_control_
///   maybe(` call added to `freezer.rs`, with a fake `ids::freezer::
///   fake_unlisted_site()` placed as a trailing same-call comment so
///   the scan's own nearest-`ids::` search resolves to it, not added
///   to `ALLOW_LIST` — failed here, naming exactly `freezer.rs:
///   ids::freezer::fake_unlisted_site`.
/// - **a stale `ALLOW_LIST` entry** — a bogus entry
///   (`settings.rs`/`ids::settings::workspace_remove_renamed`) added
///   to `ALLOW_LIST` with no real call site behind it (standing in
///   for a site whose identity changed in `view/` without
///   `ALLOW_LIST` being updated to match) — failed here, naming the
///   orphaned entry and explaining that it no longer matches anything
///   the scan finds.
/// - **an unrecognized category** — a bogus entry with a made-up
///   category string (`"hand-wavey-trust-me"`) — failed here before
///   even reaching the scan, since `ALLOW_LIST` is only as trustworthy
///   as the fixed set of categories it is allowed to cite.
///
/// The three reason mutations Amendment A4 §1 asks to show, each
/// confirmed directly in a temporary, reverted edit (never
/// committed) — none of the three changes which sites exist or how
/// many, only whether a real reason sits behind one, so the presence
/// checks above pass on every one of them unless the checks below
/// also run:
/// - `freezer.rs`'s Share reason argument set to the literal `None`
///   — failed by
///   [`check_reasoned_control_maybe_reason`], naming
///   `freezer.rs`'s own line.
/// - one `"reasoned-via-dialog-footer"` site's own `dialog_footer(
///   ...)` reason argument set to the literal `None` — failed by
///   [`check_reasoned_via_dialog_footer_reason`], naming the site's
///   own line.
/// - a `reasoned_control_maybe(` call whose argument list this scan
///   cannot parse (an unbalanced, hand-edited paren) — failed by
///   [`check_reasoned_control_maybe_reason`]'s own parse-error path,
///   not silently skipped.
#[test]
fn every_disableable_call_site_is_reasoned_or_allow_listed() {
    for &(_, _, category) in ALLOW_LIST {
        assert!(
            RECOGNIZED_CATEGORIES.contains(&category),
            "ALLOW_LIST names a category this guard does not recognize: {category:?}"
        );
    }

    let mut found: Vec<(String, String, usize, &'static str)> = Vec::new();
    let mut reason_failures: Vec<String> = Vec::new();

    for file in implementation_source_files(&view_dir()) {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        let file_name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let live = source.clone();
        let lines: Vec<&str> = live.lines().collect();

        for (line, call_name, identity) in disableable_call_sites_in(&source) {
            // RFC-089 Amendment A1 §1: `reasoned_ghost_row_maybe` carries
            // the exact same `reason` argument `reasoned_control_maybe`
            // does (only its layout differs) — checked the same way,
            // never allow-listed.
            if call_name == "reasoned_control_maybe(" || call_name == "reasoned_ghost_row_maybe(" {
                if let Err(e) = check_reasoned_control_maybe_reason(
                    &live,
                    &lines,
                    line - 1,
                    &file_name,
                    call_name,
                ) {
                    reason_failures.push(e);
                }
                continue;
            }
            found.push((file_name.clone(), identity, line, call_name));
        }

        for &(entry_file, entry_identity, category) in ALLOW_LIST {
            if entry_file != file_name || category != "reasoned-via-dialog-footer" {
                continue;
            }
            let Some(&(_, _, line, call_name)) = found
                .iter()
                .find(|(f, id, _, _)| f == &file_name && id.as_str() == entry_identity)
            else {
                // A stale entry with no matching site at all -- the
                // `missing` check below already names this; checking
                // its reason here too would only repeat the same
                // root cause under a different message.
                continue;
            };
            if let Err(e) = check_reasoned_via_dialog_footer_reason(
                &live,
                &lines,
                line - 1,
                call_name,
                &file_name,
            ) {
                reason_failures.push(e);
            }
        }
    }

    let allowed: std::collections::HashSet<(&str, &str)> = ALLOW_LIST
        .iter()
        .map(|&(file, identity, _)| (file, identity))
        .collect();

    let mut extra: Vec<String> = Vec::new();
    for (file, identity, line, _) in &found {
        if !allowed.contains(&(file.as_str(), identity.as_str())) {
            extra.push(format!(
                "{file}: {identity} (line {line}) is not in ALLOW_LIST"
            ));
        }
    }

    let found_pairs: std::collections::HashSet<(&str, &str)> = found
        .iter()
        .map(|(file, identity, _, _)| (file.as_str(), identity.as_str()))
        .collect();
    let mut missing: Vec<String> = Vec::new();
    for &(file, identity, category) in ALLOW_LIST {
        if !found_pairs.contains(&(file, identity)) {
            missing.push(format!(
                "{file}: {identity} ({category}) is in ALLOW_LIST but the scan no longer \
                 finds an unreasoned call site matching it — either it is now reasoned (drop \
                 the entry) or it moved (update the entry)"
            ));
        }
    }

    assert!(
        extra.is_empty() && missing.is_empty() && reason_failures.is_empty(),
        "reason_or_hidden_guard: ALLOW_LIST, the real source, or a real reason have drifted \
         apart:\n{}",
        extra
            .into_iter()
            .chain(missing)
            .chain(reason_failures)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Restated here as a bare count — kept alongside the per-site check
/// above as a cheap, independent cross-check: 9 real sites reasoned
/// directly (RFC-033 Amendment A2 D3 moved `selection_bar.rs`'s
/// fetch/pull/switch onto `reasoned_control_maybe`, from 6; RFC-089
/// Amendment A1 §1 renamed one of the 9, `shell.rs`'s workspace
/// switcher, to `reasoned_ghost_row_maybe` — the same reason argument,
/// so still counted here, not in [`ALLOW_LIST`]) plus however many are
/// in `ALLOW_LIST` today.
#[test]
fn disableable_call_site_count_matches_reasoned_plus_allow_listed() {
    let mut total = 0;
    for file in implementation_source_files(&view_dir()) {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        total += disableable_call_sites_in(&source).len();
    }
    assert_eq!(
        total,
        9 + ALLOW_LIST.len(),
        "found {total} real disabled-capable call sites under view/, expected 9 (on \
         reasoned_control_maybe/reasoned_ghost_row_maybe directly) + {} (ALLOW_LIST) — a site \
         was added or removed",
        ALLOW_LIST.len()
    );
}
