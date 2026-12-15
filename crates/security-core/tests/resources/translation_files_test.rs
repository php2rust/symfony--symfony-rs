//! Port of TranslationFilesTest.php.
//!
//! Upstream: symfony/security-core Tests/Resources/TranslationFilesTest.php
//!
//! The XLIFF files are upstream's `Resources/translations`, read from the
//! fetched upstream tree (`scripts/fetch-upstream.sh`).

use std::path::PathBuf;

use php_dom::{Document, LoadOptions, load_xml};
use symfony_translation::XliffUtils;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn translations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/security-core/Resources/translations")
}

/// `provideTranslationFiles()`: `glob(.../Resources/translations/*.xlf)`,
/// sorted like `glob()`. Empty, with a note on stderr, when upstream is not
/// fetched.
fn provide_translation_files() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    if !translations_dir().is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return Ok(files);
    }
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
    if !translations_dir().is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return Ok(());
    }
    let nb = std::fs::read(translations_dir().join("security.nb.xlf"))?;
    let no = std::fs::read(translations_dir().join("security.no.xlf"))?;
    assert!(
        nb == no,
        "The NO locale should be an alias for the NB variant of the Norwegian language."
    );
    Ok(())
}
