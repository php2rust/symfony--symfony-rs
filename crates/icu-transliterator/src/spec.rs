//! Upstream: none
//!
//! How ICU finds the transform of a `Source-Target/Variant` id
//! (`TransliteratorRegistry::find`): the exact id first, then the source's
//! fallbacks with the variant, then without it. A source is a locale (when
//! ICU's transliterator data has a bundle on its fallback path: its
//! parents, then its script), a script (its long name) or a plain name.

use icu_locale::LocaleExpander;
use icu_locale_core::LanguageIdentifier;
use icu_locale_core::subtags::{Language, Script as ScriptSubtag, language};
use icu_properties::props::Script;
use icu_properties::{PropertyNamesLong, PropertyParser};

use crate::data;

/// The languages of ICU 72's transliterator bundles besides root (probed
/// in the oracle with `ResourceBundle::create(..., 'ICUDATA-translit')`).
const BUNDLE_LANGUAGES: [Language; 2] = [language!("el"), language!("en")];

/// The BCP 47 id of the transform ICU creates for `source-target/variant`,
/// if any.
pub(crate) fn find(source: &str, target: &str, variant: Option<&str>) -> Option<&'static str> {
    let exact = match variant {
        Some(variant) => format!("{source}-{target}/{variant}"),
        None => format!("{source}-{target}"),
    };
    if let Some(found) = data::bcp47_of(&exact) {
        return Some(found);
    }
    let chain = source_chain(source);
    if let (Some(variant), Some(top)) = (variant, chain.first())
        && let Some(found) = data::bcp47_of(&format!("{top}-{target}/{variant}"))
    {
        return Some(found);
    }
    chain
        .iter()
        .find_map(|source| data::bcp47_of(&format!("{source}-{target}")))
}

/// The sources ICU tries for `spec`, most specific first.
fn source_chain(spec: &str) -> Vec<String> {
    let script = script_name(spec);
    if has_bundle(spec) {
        let mut chain = vec![spec.to_owned()];
        let mut current = spec;
        while let Some(i) = current.rfind('_').filter(|&i| i > 0) {
            current = &current[..i];
            chain.push(current.to_owned());
        }
        chain.extend(script);
        chain
    } else if let Some(script) = script {
        vec![script]
    } else {
        vec![spec.to_owned()]
    }
}

fn parse_locale(spec: &str) -> Option<LanguageIdentifier> {
    spec.replace('_', "-").parse().ok()
}

/// Whether ICU opens a transliterator bundle for the locale `spec`
/// without falling back to the default (root) one: a locale of a bundle's
/// language, or one whose script is not its language's likely script
/// (CLDR's parent of such a locale is root itself).
fn has_bundle(spec: &str) -> bool {
    let Some(locale) = parse_locale(spec) else {
        return false;
    };
    if BUNDLE_LANGUAGES.contains(&locale.language) {
        return true;
    }
    let Some(script) = locale.script else {
        return false;
    };
    let mut likely = LanguageIdentifier::from((locale.language, None, None));
    LocaleExpander::new_extended().maximize(&mut likely);
    likely.script != Some(script)
}

/// The long name of the script that `spec` names (a script name or code,
/// in any case) or that its locale writes in (ICU's `uscript_getCode()`).
pub(crate) fn script_name(spec: &str) -> Option<String> {
    if !spec.contains(['-', '_'])
        && let Some(script) = PropertyParser::<Script>::new().get_loose(spec)
    {
        return long_name(script);
    }
    let locale = parse_locale(spec)?;
    if let Some(script) = locale_script(&locale) {
        return Some(script);
    }
    let mut likely = locale;
    LocaleExpander::new_extended().maximize(&mut likely);
    locale_script(&likely)
}

/// The first script of a locale: Katakana for Japanese, Hangul for Korean,
/// Han for the Han variants, else its script subtag.
fn locale_script(locale: &LanguageIdentifier) -> Option<String> {
    if locale.language == language!("ja") {
        return long_name(Script::Katakana);
    }
    if locale.language == language!("ko") {
        return long_name(Script::Hangul);
    }
    let subtag: ScriptSubtag = locale.script?;
    match subtag.as_str() {
        "Hani" | "Hans" | "Hant" => long_name(Script::Han),
        code => long_name(PropertyParser::<Script>::new().get_loose(code)?),
    }
}

/// A script's long name (`Cyrillic`, `Han`).
pub(crate) fn long_name(script: Script) -> Option<String> {
    PropertyNamesLong::<Script>::new()
        .get(script)
        .map(str::to_owned)
}
