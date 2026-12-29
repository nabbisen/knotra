//! Builds `index.md`'s content: each entry's number, name, and which
//! type/variant(s) [`coverage`](crate::tests::screen_catalogue::coverage)
//! says it shows — inverted from this catalogue's own coverage data
//! rather than re-derived by hand, so it can never drift from what RFC-084
//! §2's matches (and §2's two hand-kept tables) actually say.

use std::collections::BTreeMap;

use crate::tests::screen_catalogue::coverage::Coverage;
use crate::tests::screen_catalogue::coverage::hand_listed::{
    GIT_OPERATION_TABLE, RECOVERY_SITUATION_TABLE,
};
use crate::tests::screen_catalogue::tests::all_variant_coverages;

/// Entry name -> every `"Type::Variant"` label that names it, pooling
/// every compiler-checked match (`all_variant_coverages`) and the two
/// hand-kept tables (`GitOperation`, `RecoverySituation`) alike.
fn entry_to_variants() -> BTreeMap<&'static str, Vec<String>> {
    let mut map: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();

    for (label, coverage) in all_variant_coverages() {
        if let Coverage::ShownBy(names) = coverage {
            for name in names {
                map.entry(name).or_default().push(label.to_owned());
            }
        }
    }

    for (variant, entry_name) in GIT_OPERATION_TABLE {
        map.entry(entry_name)
            .or_default()
            .push(format!("GitOperation::{variant}"));
    }

    for (variant, entry_name) in RECOVERY_SITUATION_TABLE {
        if let Some(entry_name) = entry_name {
            map.entry(entry_name)
                .or_default()
                .push(format!("RecoverySituation::{variant}"));
        }
    }

    map
}

/// `(number, raw entry name, png file name)`, already in the order they
/// were drawn.
pub(super) fn build_index_md(rows: &[(usize, String, String)]) -> String {
    let variants = entry_to_variants();
    let mut out = String::from(
        "# RFC-084 drawn screens\n\n\
         Number, catalogue entry name, drawn file name, and which type/variant(s) the\n\
         picture shows (both settings share this same numbering and list — only the `a/`/`b/`\n\
         folder and each picture's own locale/zoom/theme differ).\n\n",
    );
    for (number, raw_name, file_name) in rows {
        let vs = variants.get(raw_name.as_str()).cloned().unwrap_or_default();
        out.push_str(&format!("- `{number:02}` **{raw_name}** (`{file_name}`)"));
        if !vs.is_empty() {
            out.push_str(&format!(" — {}", vs.join(", ")));
        } else {
            out.push_str(" — (not named by any §2 coverage match; a §3-table-only state)");
        }
        out.push('\n');
    }
    out
}
