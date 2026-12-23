//! Upstream: none
//!
//! ICU's `AnyTransliterator` (`Any-Latin` and the other `Any-<script>`): the
//! text is cut into script runs, and each run goes through the transform
//! from its script to the target script, when there is one.
//!
//! A run starts after the previous run's last character of its own script
//! (it takes back the Common and Inherited characters before it, which the
//! previous run already transformed) and ends before the next character of
//! another script. ICU gives the run's transform the rest of the text as
//! context; here it gets the letters before it ([`context_before`]).

use icu_properties::CodePointMapData;
use icu_properties::props::Script;

use crate::{Step, spec};

/// How many characters of context a run gets before it. The rules of
/// CLDR's transforms look at the letters next to the run.
const CONTEXT: usize = 16;

fn is_neutral(c: char) -> bool {
    matches!(
        CodePointMapData::<Script>::new().get(c),
        Script::Common | Script::Inherited
    )
}

/// The end of `text`, the already transformed text before a run, that the
/// run's transform gets as context: letters only, because a transform may
/// change neutral characters.
pub(crate) fn context_before(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .take(CONTEXT)
        .take_while(|(_, c)| !is_neutral(*c))
        .last()
        .map_or(text.len(), |(index, _)| index);
    &text[start..]
}

/// The steps that transform a run of `source` into the `target` script,
/// like ICU's `AnyTransliterator::getTransliterator()`: none when the
/// scripts are the same or nothing transforms one into the other.
///
/// ICU 72 changes no full-width or half-width form outside what the run's
/// transform changes (oracle cases `Ж１`, `ｶ｡`, `東！`), so there is no
/// width step before it.
pub(crate) fn run_steps(source: Script, target: Script) -> Option<Vec<Step>> {
    if source == target {
        return None;
    }
    let source_name = spec::long_name(source)?;
    let target_name = spec::long_name(target)?;
    let steps = match spec::find(&source_name, &target_name, None) {
        Some(id) => vec![Step::Rules(id)],
        // ICU pivots through Latin
        None => vec![
            Step::Rules(spec::find(&source_name, "Latin", None)?),
            Step::Rules(spec::find("Latin", &target_name, None)?),
        ],
    };
    Some(steps)
}

/// The script runs of `text` from byte `from`: `(start, end, script)`,
/// with `script` `None` for a run of Common and Inherited characters only.
pub(crate) fn next_run(text: &str, from: usize) -> Option<(usize, usize, Option<Script>)> {
    if from >= text.len() {
        return None;
    }
    let scripts = CodePointMapData::<Script>::new();
    let mut start = from;
    while let Some(c) = text.get(..start).and_then(|s| s.chars().next_back()) {
        if !is_neutral(c) {
            break;
        }
        start -= c.len_utf8();
    }
    let mut script = None;
    let mut end = from;
    for c in text.get(from..)?.chars() {
        if !is_neutral(c) {
            let s = scripts.get(c);
            match script {
                None => script = Some(s),
                Some(current) if current != s => break,
                Some(_) => {}
            }
        }
        end += c.len_utf8();
    }
    Some((start, end, script))
}
