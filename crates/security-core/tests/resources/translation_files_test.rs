//! Port of TranslationFilesTest.php.
//!
//! Upstream: symfony/security-core Tests/Resources/TranslationFilesTest.php
//!
//! The XLIFF files are the crate's `resources/translations`, which are
//! upstream's `Resources/translations`.

use std::path::PathBuf;

use php2rs_compatibility_tools::dom::{Document, LoadOptions, load_xml};
use php2rs_rustfony_security_core::translations::{CATALOGUES, DOMAIN};
use symfony_translation::XliffUtils;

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
    let nb = std::fs::read(translations_dir().join("security.nb.xlf"))?;
    let no = std::fs::read(translations_dir().join("security.no.xlf"))?;
    assert!(
        nb == no,
        "The NO locale should be an alias for the NB variant of the Norwegian language."
    );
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
        .join("../../upstream/symfony/security-core/Resources/translations");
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
