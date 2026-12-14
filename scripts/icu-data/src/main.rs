//! Writes `crates/icu-transliterator/data/`: `transforms.jsonl`, the CLDR
//! transform rules compiled by ICU4X's data generator (one line per
//! transform: its data identifier, a tab, its JSON data), and `ids.tsv`,
//! the ICU (legacy) ids and BCP 47 ids of each transform.
//!
//! Usage: `icu-data <cldr-json dir> <unicode rscd dir> <output dir>`
//! (scripts/icu-data.sh fetches the sources).
//!
//! ICU4X's generator skips the transforms that call the ICU built-ins it
//! does not have (`Any-Title`: el-Title, nl-Title; `Any-BreakInternal`:
//! Thai-Latin). The tool compiles a copy of the rules in which these calls
//! name `Any-Totitle` and `Any-Wordbreak`: the compiled rules then refer
//! to `x-any-totitle` and `x-any-wordbreak`, which
//! crates/icu-transliterator supplies at run time.
//!
//! ICU reads a block of consecutive `::` ids as one compound id, so a
//! filter on the block's first id (`:: [set] nfkc;`) filters the whole
//! block (Han-Spacedhan's `:: fullwidth-halfwidth;` only changes Han
//! text). ICU4X filters that id only: the copy repeats the filter on the
//! block's other ids.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The ICU built-ins ICU4X's generator skips, and the names the copy of
/// the rules gives them.
const BUILT_INS: [(&str, &str); 2] = [
    ("Any-Title", "Any-Totitle"),
    ("Any-BreakInternal", "Any-Wordbreak"),
];

/// The ids the compiled rules give the renamed built-ins, and the ids the
/// data gets instead: ICU4X hands an id it has no rules for to the
/// run-time lookup only if it parses as a locale, which `x-...` does not.
const BUILT_IN_IDS: [(&str, &str); 2] = [
    ("x-any-totitle", "und-x-totitle"),
    ("x-any-wordbreak", "und-x-brkintrn"),
];

/// Renames the built-in ids in the compiled rules (`BUILT_IN_IDS`).
fn rename_built_in_ids(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(s) => {
            if let Some((_, renamed)) = BUILT_IN_IDS.iter().find(|(id, _)| id == s) {
                *s = (*renamed).to_owned();
            }
        }
        serde_json::Value::Array(values) => values.iter_mut().for_each(rename_built_in_ids),
        serde_json::Value::Object(map) => map.values_mut().for_each(rename_built_in_ids),
        _ => {}
    }
}

/// The filter (`[...]`) that starts `text`, if it does.
fn leading_filter(text: &str) -> Option<&str> {
    if !text.starts_with('[') {
        return None;
    }
    let (mut depth, mut escaped) = (0usize, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The rules with the filter of each `::` block's first id repeated on the
/// block's other ids (see the module documentation).
fn spread_block_filters(rules: &str) -> String {
    let mut out = String::with_capacity(rules.len());
    let mut block_filter: Option<String> = None;
    for line in rules.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out.push_str(line);
            continue;
        }
        let Some(id) = trimmed.strip_prefix("::").map(str::trim_start) else {
            block_filter = None;
            out.push_str(line);
            continue;
        };
        match (leading_filter(id), &block_filter) {
            (Some(filter), _) => {
                let rest = id[filter.len()..].trim_start();
                // `:: [set];` alone is a global filter, not an id's
                block_filter = (!rest.starts_with(';')).then(|| filter.to_owned());
                out.push_str(line);
            }
            (None, Some(filter)) => {
                out.push_str(&format!(":: {filter} {id}\n"));
            }
            (None, None) => out.push_str(line),
        }
    }
    out
}

/// Copies `from` to `to`, with the built-in calls renamed in the rule
/// files (`*.txt`) of `cldr-transforms`.
fn copy_renaming_built_ins(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("copy directory");
    for entry in std::fs::read_dir(from).expect("read directory") {
        let entry = entry.expect("entry");
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().expect("file type").is_dir() {
            copy_renaming_built_ins(&source, &target);
        } else if source.extension().is_some_and(|e| e == "txt")
            && source.to_string_lossy().contains("cldr-transforms")
        {
            let mut rules = std::fs::read_to_string(&source).expect("rules");
            for (name, renamed) in BUILT_INS {
                rules = rules.replace(name, renamed);
            }
            let rules = spread_block_filters(&rules);
            std::fs::write(&target, rules).expect("write rules");
        } else {
            std::fs::copy(&source, &target).expect("copy file");
        }
    }
}

use icu_provider_export::prelude::*;
use icu_provider_fs::export::serializers::Json;
use icu_provider_fs::export::{FilesystemExporter, Options};

/// The ids of one direction of a transform: `(legacy id, BCP 47 id)`.
fn ids(
    metadata: &serde_json::Map<String, serde_json::Value>,
    backward: bool,
) -> Vec<(String, String)> {
    let field = |name: &str| metadata.get(name).and_then(serde_json::Value::as_str);
    let (alias, bcp47, source, target) = if backward {
        (
            field("_backwardAlias"),
            field("_backwardAliasBcp47"),
            field("_target"),
            field("_source"),
        )
    } else {
        (
            field("_alias"),
            field("_aliasBcp47"),
            field("_source"),
            field("_target"),
        )
    };
    let Some(bcp47) = bcp47 else {
        return Vec::new();
    };
    let primary = bcp47.split(' ').next().unwrap_or_default().to_owned();
    let mut names: Vec<String> = alias
        .unwrap_or_default()
        .split(' ')
        .filter(|a| !a.is_empty())
        .map(str::to_owned)
        .collect();
    if let (Some(source), Some(target)) = (source, target) {
        names.push(match field("_variant") {
            Some(variant) => format!("{source}-{target}/{variant}"),
            None => format!("{source}-{target}"),
        });
    }
    names
        .into_iter()
        .map(|name| (name, primary.clone()))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, cldr, rscd, out] = args.as_slice() else {
        eprintln!("usage: icu-data <cldr-json dir> <unicode rscd dir> <output dir>");
        std::process::exit(2);
    };
    let out = PathBuf::from(out);

    let transforms = Path::new(cldr).join("cldr-transforms/transforms");
    let mut table: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(&transforms)
        .expect("cldr-transforms")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for file in files {
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        let metadata = json.as_object().expect("an object");
        let visibility = metadata
            .get("_visibility")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("external")
            .to_owned();
        let direction = metadata
            .get("_direction")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let mut all = Vec::new();
        if matches!(direction, "forward" | "both") {
            all.extend(ids(metadata, false));
        }
        if matches!(direction, "backward" | "both") {
            all.extend(ids(metadata, true));
        }
        for (name, bcp47) in all {
            table
                .entry(name.to_ascii_lowercase())
                .or_insert((bcp47.to_ascii_lowercase(), visibility.clone()));
        }
    }
    std::fs::create_dir_all(&out).expect("output directory");
    let mut tsv = String::from(
        "# @generated by scripts/icu-data.sh from CLDR's cldr-transforms: lowercase ICU id, BCP 47 id, visibility\n",
    );
    for (name, (bcp47, visibility)) in &table {
        tsv.push_str(&format!("{name}\t{bcp47}\t{visibility}\n"));
    }
    std::fs::write(out.join("ids.tsv"), tsv).expect("ids.tsv");

    let patched = std::env::temp_dir().join(format!("icu-data-cldr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&patched);
    copy_renaming_built_ins(Path::new(cldr), &patched);
    let provider = icu_provider_source::SourceDataProvider::new_custom()
        .with_cldr(&patched)
        .expect("CLDR data")
        .with_unicode_rscd(Path::new(rscd))
        .expect("Unicode data");
    let json = std::env::temp_dir().join(format!("icu-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&json);
    let mut options = Options::default();
    options.root = json.clone();
    ExportDriver::new(
        [DataLocaleFamily::FULL],
        DeduplicationStrategy::None.into(),
        LocaleFallbacker::new_without_data(),
    )
    .with_markers([icu_experimental::transliterate::provider::TransliteratorRulesV1::INFO])
    .export(
        &provider,
        FilesystemExporter::try_new(Box::new(Json::default()), options).expect("exporter"),
    )
    .expect("export");

    // <root>/transliterator/rules/v1/<id>/und.json
    let rules = json.join("transliterator/rules/v1");
    let mut ids: Vec<String> = std::fs::read_dir(&rules)
        .expect("exported rules")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    ids.sort();
    let mut lines = String::new();
    for id in ids {
        let data = std::fs::read_to_string(rules.join(&id).join("und.json")).expect("und.json");
        let mut data: serde_json::Value = serde_json::from_str(&data).expect("rules JSON");
        rename_built_in_ids(&mut data);
        lines.push_str(&id);
        lines.push('\t');
        lines.push_str(&serde_json::to_string(&data).expect("rules JSON"));
        lines.push('\n');
    }
    std::fs::write(out.join("transforms.jsonl"), lines).expect("transforms.jsonl");
    let _ = std::fs::remove_dir_all(&json);
    let _ = std::fs::remove_dir_all(&patched);
}
