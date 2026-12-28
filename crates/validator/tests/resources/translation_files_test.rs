//! Port of TranslationFilesTest.php.
//!
//! Upstream: symfony/validator Tests/Resources/TranslationFilesTest.php
//!
//! The XLIFF files are the crate's `resources/translations`, which are
//! upstream's `Resources/translations`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::dom::{Document, LoadOptions, load_xml};
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_validator::translations::{CATALOGUES, DOMAIN};
use symfony_translation::{IdentityTranslator, XliffUtils};
use symfony_translation_contracts::{LocaleAwareInterface as _, TranslatorInterface as _};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn translations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/translations")
}

/// `provideTranslationFiles()`: `glob(.../Resources/translations/*.xlf)`,
/// sorted like `glob()`.
fn provide_translation_files() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(translations_dir())? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "xlf") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn load(path: &PathBuf) -> Result<Document, Box<dyn std::error::Error>> {
    let source = std::fs::read(path)?;
    load_xml(
        &source,
        LoadOptions {
            validate_on_parse: false,
        },
    )
    .map_err(|e| format!("{}: {e:?}", path.display()))?
    .document
    .ok_or_else(|| format!("{}: empty document", path.display()).into())
}

fn assert_translation_file_is_valid(path: &PathBuf) -> TestResult {
    let document = load(path)?;
    let errors = XliffUtils::validate_schema(&document)?
        .map_err(|refusal| format!("{}: {refusal}", path.display()))?;
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        errors.len(),
        0,
        "\"{}\" is invalid:\n{}",
        path.display(),
        messages.join("\n")
    );
    Ok(())
}

#[test]
fn testTranslationFileIsValid() -> TestResult {
    for path in provide_translation_files()? {
        assert_translation_file_is_valid(&path)?;
    }
    Ok(())
}

/// The same check as `testTranslationFileIsValid()`: no entity loader is
/// involved in either.
#[test]
fn testTranslationFileIsValidWithoutEntityLoader() -> TestResult {
    for path in provide_translation_files()? {
        assert_translation_file_is_valid(&path)?;
    }
    Ok(())
}

#[test]
fn testNorwegianAlias() -> TestResult {
    let nb = std::fs::read(translations_dir().join("validators.nb.xlf"))?;
    let no = std::fs::read(translations_dir().join("validators.no.xlf"))?;
    assert!(
        nb == no,
        "The NO locale should be an alias for the NB variant of the Norwegian language."
    );
    Ok(())
}

/// `preg_match_all('/\{\{ \w++ \}\}/', $subject)`: the whole matches.
fn placeholders(
    pattern: &Pcre,
    subject: &[u8],
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let mut found = Vec::new();
    let mut offset = 0;
    while let Some(groups) = pattern.captures_from(subject, offset)? {
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        found.push(subject[start..end].to_vec());
        offset = if end > start { end } else { end + 1 };
        if offset > subject.len() {
            break;
        }
    }
    Ok(found)
}

/// `str_replace($search, '', $subject)` for an array of searches, one
/// after the other.
fn remove_all(subject: &[u8], searches: &[Vec<u8>]) -> Vec<u8> {
    let mut result = subject.to_vec();
    for search in searches {
        if search.is_empty() {
            continue;
        }
        let mut next = Vec::with_capacity(result.len());
        let mut rest = result.as_slice();
        while let Some(position) = rest
            .windows(search.len())
            .position(|w| w == search.as_slice())
        {
            next.extend_from_slice(&rest[..position]);
            rest = &rest[position + search.len()..];
        }
        next.extend_from_slice(rest);
        result = next;
    }
    result
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn testTargetsOnlyUseTheirSourcePlaceholders() -> TestResult {
    let pattern = Pcre::new(br"/\{\{ \w++ \}\}/")?;
    let mut invalid_units: Vec<String> = Vec::new();

    for path in provide_translation_files()? {
        let document = load(&path)?;
        for unit in document.get_elements_by_tag_name(document.root(), "trans-unit") {
            let source = document
                .get_elements_by_tag_name(unit, "source")
                .first()
                .map_or_default(|&node| document.text_content(node));
            let target = document
                .get_elements_by_tag_name(unit, "target")
                .first()
                .map_or_default(|&node| document.text_content(node));
            let found = placeholders(&pattern, source.as_bytes())?;
            let target = remove_all(target.as_bytes(), &found);

            if contains(&target, b"{{") || contains(&target, b"}}") {
                let name = path
                    .file_name()
                    .map_or_default(|name| name.to_string_lossy().into_owned());
                invalid_units.push(format!("{name} #{}", document.get_attribute(unit, "id")));
            }
        }
    }

    assert_eq!(invalid_units, Vec::<String>::new());
    Ok(())
}

/// Not upstream's: [`CATALOGUES`] has every shipped file.
#[test]
fn catalogues_are_the_shipped_files() -> TestResult {
    let files = provide_translation_files()?;
    assert_eq!(files.len(), CATALOGUES.len());
    for (path, (locale, contents)) in files.iter().zip(CATALOGUES) {
        let name = format!("{DOMAIN}.{locale}.xlf");
        assert!(path.ends_with(&name), "{} is not {name}", path.display());
        assert_eq!(std::fs::read(path)?, contents.as_bytes(), "{name}");
    }
    Ok(())
}

/// Not upstream's: the shipped files are the pinned upstream's.
#[test]
fn catalogues_are_upstreams() -> TestResult {
    let upstream = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/validator/Resources/translations");
    if !upstream.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return Ok(());
    }
    assert_eq!(std::fs::read_dir(&upstream)?.count(), CATALOGUES.len());
    for (locale, contents) in CATALOGUES {
        let name = format!("{DOMAIN}.{locale}.xlf");
        assert_eq!(
            std::fs::read(upstream.join(&name))?,
            contents.as_bytes(),
            "{name}"
        );
    }
    Ok(())
}

/// `new IdentityTranslator()` with the locale of the file's name.
fn translator_of(path: &Path) -> IdentityTranslator {
    let mut translator = IdentityTranslator::new();
    let name = path
        .file_stem()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    translator.set_locale(name.strip_prefix("validators.").unwrap_or(&name));
    translator
}

/// `$translator->trans($id, ['%count%' => $count])`.
fn trans(translator: &IdentityTranslator, id: &str, count: i64) -> Result<PhpString, Thrown> {
    let mut parameters = PhpArray::new();
    parameters.insert("%count%", Value::Int(count));
    translator.trans(Some(id.as_bytes()), &parameters, None, None)
}

/// The id, the source and the target of each `trans-unit`.
fn trans_units(document: &Document) -> Vec<(String, String, String)> {
    let text = |unit, name| {
        document
            .get_elements_by_tag_name(unit, name)
            .first()
            .map_or_default(|&node| document.text_content(node))
    };
    document
        .get_elements_by_tag_name(document.root(), "trans-unit")
        .into_iter()
        .map(|unit| {
            (
                document.get_attribute(unit, "id").to_owned(),
                text(unit, "source"),
                text(unit, "target"),
            )
        })
        .collect()
}

#[test]
fn testSingleFormLocalesDisplayTheCountOfPluralMessages() -> TestResult {
    let pattern = Pcre::new(br"/\{\{ \w++ \}\}/")?;
    let mut invalid_units: Vec<String> = Vec::new();

    for path in provide_translation_files()? {
        // locales with a single plural form only display the first form of a message
        if trans(&translator_of(&path), "a|b|c|d|e|f", 2)?.as_bytes() != b"a" {
            continue;
        }

        for (id, source, target) in trans_units(&load(&path)?) {
            let Some((_, last_source_form)) = source.rsplit_once('|') else {
                continue;
            };
            let first_target_form = target.split('|').next().unwrap_or_default();
            if placeholders(&pattern, last_source_form.as_bytes())?
                .iter()
                .any(|placeholder| !contains(first_target_form.as_bytes(), placeholder))
            {
                invalid_units.push(format!("{} #{id}", path.display()));
            }
        }
    }

    assert_eq!(invalid_units, Vec::<String>::new());
    Ok(())
}

#[test]
fn testPluralMessagesHaveAllTheFormsOfTheirLocale() -> TestResult {
    let mut invalid_units: Vec<String> = Vec::new();

    for path in provide_translation_files()? {
        let translator = translator_of(&path);

        let mut counts_by_form: HashMap<PhpString, i64> = HashMap::new();
        for count in 0..200 {
            counts_by_form
                .entry(trans(&translator, "0|1|2|3|4|5", count)?)
                .or_insert(count);
        }

        for (id, source, target) in trans_units(&load(&path)?) {
            if source.contains('|')
                && counts_by_form
                    .values()
                    .any(|&count| trans(&translator, &target, count).is_err())
            {
                invalid_units.push(format!("{} #{id}", path.display()));
            }
        }
    }

    assert_eq!(invalid_units, Vec::<String>::new());
    Ok(())
}
