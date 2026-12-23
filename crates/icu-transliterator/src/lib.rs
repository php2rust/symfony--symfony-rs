//! Upstream: none
//!
//! ext-intl's `Transliterator` (`Transliterator::create()`,
//! `transliterate()`, `$id`) for the ids symfony/string uses, on ICU4X's
//! transliterator and CLDR's transform rules (`data/`, written by
//! scripts/icu-data.sh).
//!
//! An id is a `;`-separated list of `Source-Target/Variant` ids (`Target`
//! alone means `Any-Target`). Each one is, like in ICU:
//! - a CLDR transform, found by its ICU id or alias, then through the
//!   source's fallbacks (`el_GR-Lower` is `el-Lower`, `Cyrillic-Latin/BGN`
//!   is `Cyrillic-Latin`, `ru-Latin` is `Cyrillic-Latin`);
//! - a built-in: `Any-NFD`, `Any-NFC`, `Any-NFKD`, `Any-NFKC`, `Any-Lower`,
//!   `Any-Upper`, `Any-Title`, `Any-Null`, `Any-Remove`;
//! - `Any-<script>` (no variant: ICU 72 registers none for Latin), which
//!   transforms each script run of the text into the script.
//!
//! Filters (`[...]` in an id) and reverse ids are not supported: `create()`
//! returns `None` for them.

mod any_script;
mod built_ins;
mod data;
mod spec;

use std::cell::RefCell;
use std::collections::HashMap;

use icu_casemap::CaseMapper;
use icu_locale_core::{LanguageIdentifier, Locale};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::PropertyParser;
use icu_properties::props::Script;
use icu_provider::prelude::AsDeserializingBufferProvider;

/// One transform of a transliterator.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// The CLDR transform with this BCP 47 id.
    Rules(&'static str),
    Nfd,
    Nfc,
    Nfkd,
    Nfkc,
    Lower,
    Upper,
    Title,
    Null,
    Remove,
    /// Each script run into this script.
    AnyScript(Script),
}

/// A transliterator, as `Transliterator::create()` returns it. It holds
/// ids only: the ICU4X transliterators are built on first use and kept per
/// thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transliterator {
    id: String,
    steps: Vec<Step>,
}

impl Transliterator {
    /// `Transliterator::create($id)`: `None` when ICU has no such
    /// transliterator.
    #[must_use]
    pub fn create(id: &str) -> Option<Self> {
        let mut steps = Vec::new();
        for element in id.split(';').map(str::trim) {
            if element.is_empty() {
                continue;
            }
            steps.push(resolve(element)?);
        }
        if steps.is_empty() {
            return None;
        }
        // A transform whose rules ICU4X cannot load does not exist here
        for step in &steps {
            if let Step::Rules(bcp47) = step {
                with_engine(bcp47, |engine| engine.map(|_| ()))?;
            }
        }
        Some(Self {
            id: id.to_owned(),
            steps,
        })
    }

    /// The id it was created with (`$transliterator->id`).
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `$transliterator->transliterate($string)`.
    #[must_use]
    pub fn transliterate(&self, input: &str) -> String {
        let mut text = input.to_owned();
        for step in &self.steps {
            text = apply(step, text);
        }
        text
    }
}

/// The step of one `Source-Target/Variant` id.
fn resolve(id: &str) -> Option<Step> {
    if id.starts_with('[') || id.contains(['(', ')']) {
        return None;
    }
    let (id, variant) = match id.split_once('/') {
        Some((id, variant)) => (id, Some(variant)),
        None => (id, None),
    };
    let (source, target) = id.split_once('-').unwrap_or(("Any", id));
    if source.is_empty() || target.is_empty() || variant.is_some_and(str::is_empty) {
        return None;
    }
    if let Some(bcp47) = data::bcp47_of(&match variant {
        Some(variant) => format!("{source}-{target}/{variant}"),
        None => format!("{source}-{target}"),
    }) {
        return Some(Step::Rules(bcp47));
    }
    if source.eq_ignore_ascii_case("any") && variant.is_none() {
        let built_in = match target.to_ascii_lowercase().as_str() {
            "nfd" => Some(Step::Nfd),
            "nfc" => Some(Step::Nfc),
            "nfkd" => Some(Step::Nfkd),
            "nfkc" => Some(Step::Nfkc),
            "lower" => Some(Step::Lower),
            "upper" => Some(Step::Upper),
            "title" => Some(Step::Title),
            "null" => Some(Step::Null),
            "remove" => Some(Step::Remove),
            _ => None,
        };
        if built_in.is_some() {
            return built_in;
        }
        if let Some(script) = PropertyParser::<Script>::new().get_loose(target)
            && data::has_target(target)
        {
            return Some(Step::AnyScript(script));
        }
    }
    spec::find(source, target, variant).map(Step::Rules)
}

type Engine = icu_experimental::transliterate::Transliterator;

thread_local! {
    /// The ICU4X transliterators built so far, by BCP 47 id (`None`: the
    /// rules do not load).
    static ENGINES: RefCell<HashMap<&'static str, Option<Engine>>> = RefCell::new(HashMap::new());
}

/// Builds the ICU4X transliterator of a CLDR transform.
fn build_engine(bcp47: &'static str) -> Option<Engine> {
    let locale = bcp47.parse::<Locale>().ok()?;
    Engine::try_new_with_override_unstable(
        &data::Rules.as_deserializing(),
        &icu_normalizer::provider::Baked,
        &icu_casemap::provider::Baked,
        &locale,
        built_ins::lookup,
    )
    .ok()
}

/// Runs `f` with the ICU4X transliterator of a CLDR transform (`None`
/// when its rules do not load).
fn with_engine<R>(bcp47: &'static str, f: impl FnOnce(Option<&Engine>) -> R) -> R {
    if !ENGINES.with_borrow(|engines| engines.contains_key(bcp47)) {
        let built = build_engine(bcp47);
        ENGINES.with_borrow_mut(|engines| engines.insert(bcp47, built));
    }
    ENGINES.with_borrow(|engines| f(engines.get(bcp47).and_then(Option::as_ref)))
}

fn apply(step: &Step, text: String) -> String {
    let root = LanguageIdentifier::UNKNOWN;
    match step {
        Step::Rules(bcp47) => with_engine(bcp47, |engine| match engine {
            Some(engine) => engine.transliterate(text),
            None => text,
        }),
        Step::Nfd => DecomposingNormalizerBorrowed::new_nfd()
            .normalize(&text)
            .into_owned(),
        Step::Nfkd => DecomposingNormalizerBorrowed::new_nfkd()
            .normalize(&text)
            .into_owned(),
        Step::Nfc => ComposingNormalizerBorrowed::new_nfc()
            .normalize(&text)
            .into_owned(),
        Step::Nfkc => ComposingNormalizerBorrowed::new_nfkc()
            .normalize(&text)
            .into_owned(),
        Step::Lower => CaseMapper::new()
            .lowercase_to_string(&text, &root)
            .into_owned(),
        Step::Upper => CaseMapper::new()
            .uppercase_to_string(&text, &root)
            .into_owned(),
        Step::Title => built_ins::title(&text, 0..text.len()),
        Step::Null => text,
        Step::Remove => String::new(),
        Step::AnyScript(target) => any_script_transliterate(text, *target),
    }
}

/// [`apply`] to a script run, with the text before it as the context its
/// rules may look at (`Han-Latin` puts a space between a Latin letter and
/// a Han character).
///
/// ICU gives the transform the whole text and the range to change. ICU4X
/// changes all it is given, so the run is transformed with the letters
/// before it, and they are taken off again; without them when the
/// transform would change them.
///
/// The text after the run is not given. In ICU, a rule that only inserts
/// text does not apply at the end of the range (`Han-Latin` puts no space
/// between a Han character and the script after it), and ICU4X has no way
/// to end the range there.
fn apply_after(step: &Step, before: &str, run: String) -> String {
    let context = any_script::context_before(before);
    if !context.is_empty() && apply(step, context.to_owned()) == context {
        let output = apply(step, format!("{context}{run}"));
        if let Some(output) = output.strip_prefix(context) {
            return output.to_owned();
        }
    }
    apply(step, run)
}

/// `Any-<target>`: each script run through its transform.
fn any_script_transliterate(mut text: String, target: Script) -> String {
    let mut limit = 0;
    while let Some((start, end, script)) = any_script::next_run(&text, limit) {
        let Some(steps) = script.and_then(|script| any_script::run_steps(script, target)) else {
            limit = end;
            continue;
        };
        let mut run = text[start..end].to_owned();
        for step in &steps {
            run = apply_after(step, &text[..start], run);
        }
        text.replace_range(start..end, &run);
        limit = start + run.len();
    }
    text
}
