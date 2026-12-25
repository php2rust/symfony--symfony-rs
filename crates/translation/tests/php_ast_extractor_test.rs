//! Port of Symfony\Component\Translation\Tests\Extractor\PhpAstExtractorTest.php.
//! Names and assertions are PHPUnit's; the provider's resources are rstest
//! cases. The fixtures are PHP files, read from the `upstream/` checkout:
//! the tests skip, with a note, when it is not fetched.
//!
//! Upstream: symfony/translation Tests/Extractor/PhpAstExtractorTest.php

use std::collections::BTreeMap;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use rstest::rstest;
use symfony_translation::extractor::visitor::{
    ConstraintVisitor, NodeVisitor, TransMethodVisitor, TranslatableMessageVisitor,
};
use symfony_translation::extractor::{ExtractorInterface, PhpAstExtractor, Resource};
use symfony_translation::message_catalogue::MessageCatalogue;

/// `PhpAstExtractorTest::OTHER_DOMAIN`.
const OTHER_DOMAIN: &[u8] = b"not_messages";

/// `str_replace(DIRECTORY_SEPARATOR, '/', __DIR__)`, the test's directory
/// in the upstream checkout.
fn test_dir() -> Option<String> {
    let dir = format!(
        "{}/../../upstream/symfony/translation/Tests/Extractor",
        env!("CARGO_MANIFEST_DIR")
    )
    .replace(std::path::MAIN_SEPARATOR, "/");
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: {dir} is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

fn visitors() -> Vec<Arc<dyn NodeVisitor>> {
    vec![
        Arc::new(TransMethodVisitor::new()),
        Arc::new(TranslatableMessageVisitor::new()),
        Arc::new(ConstraintVisitor::new(vec![
            b"NotBlank".to_vec(),
            b"Isbn".to_vec(),
            b"Length".to_vec(),
        ])),
    ]
}

/// The test class's own constant, which PHP finds by reflection.
fn extractor(visitors: Vec<Arc<dyn NodeVisitor>>) -> PhpAstExtractor {
    PhpAstExtractor::new(visitors, b"").with_constants(Arc::new(|class, constant| {
        (class == b"Symfony\\Component\\Translation\\Tests\\Extractor\\PhpAstExtractorTest"
            && constant == b"OTHER_DOMAIN")
            .then(|| OTHER_DOMAIN.to_vec())
    }))
}

type Catalogue = BTreeMap<String, BTreeMap<String, String>>;

/// `assertEquals()` on arrays with string keys: their order does not count.
fn unordered(all: &PhpArray) -> Catalogue {
    let bytes = |key: &Key| match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
    };
    all.iter()
        .map(|(domain, messages)| {
            let Value::Array(messages) = messages else {
                panic!("a domain's messages are an array");
            };
            let messages = messages
                .iter()
                .map(|(id, translation)| {
                    (
                        bytes(id),
                        String::from_utf8_lossy(
                            translation.to_php_string().expect("a string").as_bytes(),
                        )
                        .into_owned(),
                    )
                })
                .collect();
            (bytes(domain), messages)
        })
        .collect()
}

fn expected_catalogue() -> Catalogue {
    let expected_heredoc = "heredoc key with whitespace and escaped $\n sequences";
    let expected_nowdoc = "nowdoc key with whitespace and nonescaped \\$\\n sequences";
    let mut messages: Vec<String> = Vec::new();
    let mut not_messages: Vec<String> = Vec::new();
    for prefix in [
        "translatable ",
        "translatable-fqn ",
        "translatable-short ",
        "translatable-short-fqn ",
        "",
    ] {
        for key in [
            "single-quoted key".to_owned(),
            "double-quoted key".to_owned(),
            "heredoc key".to_owned(),
            "nowdoc key".to_owned(),
            "double-quoted key with whitespace and escaped $\n\" sequences".to_owned(),
            "single-quoted key with whitespace and nonescaped \\$\\n' sequences".to_owned(),
            "single-quoted key with \"quote mark at the end\"".to_owned(),
            expected_heredoc.to_owned(),
            expected_nowdoc.to_owned(),
            "concatenated message with heredoc and nowdoc".to_owned(),
            "default domain".to_owned(),
        ] {
            messages.push(format!("{prefix}{key}"));
        }
        for key in [
            "other-domain-test-no-params-short-array",
            "other-domain-test-no-params-long-array",
            "other-domain-test-params-short-array",
            "other-domain-test-params-long-array",
            "typecast",
        ] {
            not_messages.push(format!("{prefix}{key}"));
        }
    }
    messages.extend(
        [
            "mix-named-arguments",
            "mix-named-arguments-locale",
            "mix-named-arguments-without-domain",
        ]
        .map(str::to_owned),
    );
    not_messages.extend(
        [
            "ordered-named-arguments-in-trans-method",
            "disordered-named-arguments-in-trans-method",
            "variable-assignation-inlined-in-trans-method-call1",
            "variable-assignation-inlined-in-trans-method-call2",
            "variable-assignation-inlined-in-trans-method-call3",
            "variable-assignation-inlined-with-named-arguments-in-trans-method",
            "mix-named-arguments-without-parameters",
            "mix-named-arguments-disordered",
            "const-domain",
        ]
        .map(str::to_owned),
    );
    let validators: Vec<String> = [
        "message-in-constraint-attribute",
        // 'custom Isbn message from attribute' => 'prefixcustom Isbn message from attribute',
        "custom Isbn message from attribute with options as array",
        "custom Length exact message from attribute from named argument",
        "custom Length exact message from attribute from named argument 1/2",
        "custom Length min message from attribute from named argument 2/2",
        // 'custom Isbn message' => 'prefixcustom Isbn message',
        "custom Isbn message with options as array",
        "custom Isbn message from named argument",
        "custom Length exact message from named argument",
        "custom Length exact message from named argument 1/2",
        "custom Length min message from named argument 2/2",
    ]
    .map(str::to_owned)
    .to_vec();
    let domain = |ids: Vec<String>| {
        ids.into_iter()
            .map(|id| (id.clone(), format!("prefix{id}")))
            .collect()
    };
    BTreeMap::from([
        ("messages".to_owned(), domain(messages)),
        ("not_messages".to_owned(), domain(not_messages)),
        ("validators".to_owned(), domain(validators)),
    ])
}

/// `['sources' => [$source]]`.
fn sources(source: &str) -> Value {
    let mut sources = PhpArray::new();
    let _ = sources.push(Value::string(source));
    let mut metadata = PhpArray::new();
    metadata.insert(Key::from("sources"), Value::Array(sources));
    Value::Array(metadata)
}

/// `resourcesProvider()`.
fn resource(kind: &str, directory: &str) -> Resource {
    let mut entries: Vec<String> = std::fs::read_dir(directory)
        .expect("the fixture directory")
        .map(|entry| {
            format!(
                "{directory}{}",
                entry.expect("an entry").file_name().to_string_lossy()
            )
        })
        .collect();
    let php_files: Vec<Vec<u8>> = entries
        .iter()
        .filter(|path| {
            [
                "translatable.html.php",
                "translatable-fqn.html.php",
                "translatable-short.html.php",
                "translatable-short-fqn.html.php",
                "translation.html.php",
                "validator-constraints.php",
            ]
            .iter()
            .any(|name| path.ends_with(&format!("/{name}")))
        })
        .map(|path| path.clone().into_bytes())
        .collect();
    // glob() sorts its paths.
    if kind.ends_with("glob") {
        entries.sort();
    }
    match kind {
        "directory" => Resource::Path(directory.as_bytes().to_vec()),
        "php_files" => Resource::Paths(php_files),
        _ => Resource::Paths(entries.into_iter().map(String::into_bytes).collect()),
    }
}

#[rstest]
#[case::directory("directory")]
#[case::php_files("php_files")]
#[case::glob("glob")]
#[case::spl_files("spl_files")]
#[case::array_object_glob("array_object_glob")]
#[case::array_object_spl_files("array_object_spl_files")]
fn testExtraction(#[case] kind: &str) {
    let Some(dir) = test_dir() else {
        return;
    };
    let directory = format!("{dir}/../Fixtures/extractor-ast/");
    let extractor = extractor(visitors());
    extractor.set_prefix("prefix");
    let catalogue = MessageCatalogue::new("en", PhpArray::new());

    extractor
        .extract(&resource(kind, &directory), &catalogue)
        .expect("extract()");

    assert_eq!(expected_catalogue(), unordered(&catalogue.all(None)));

    for (file, prefix) in [
        ("translatable.html.php", "translatable "),
        ("translatable-fqn.html.php", "translatable-fqn "),
        ("translatable-short.html.php", "translatable-short "),
        ("translatable-short-fqn.html.php", "translatable-short-fqn "),
        ("translation.html.php", ""),
    ] {
        let filename = format!("{dir}/../Fixtures/extractor-ast/{file}");
        assert_eq!(
            sources(&format!("{filename}:2")),
            catalogue.get_metadata(format!("{prefix}single-quoted key").as_bytes(), b"messages")
        );
        assert_eq!(
            sources(&format!("{filename}:37")),
            catalogue.get_metadata(
                format!("{prefix}other-domain-test-no-params-short-array").as_bytes(),
                b"not_messages"
            )
        );
    }
}

#[test]
fn testExtractionFromIndentedHeredocNowdoc() {
    let Some(dir) = test_dir() else {
        return;
    };
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    let extractor = extractor(visitors());
    extractor.set_prefix("prefix");
    extractor
        .extract(
            &Resource::Path(
                format!("{dir}/../Fixtures/extractor-7.3/translation.html.php").into_bytes(),
            ),
            &catalogue,
        )
        .expect("extract()");

    let expected = BTreeMap::from([(
        "messages".to_owned(),
        BTreeMap::from([
            (
                "heredoc\nindented\n  further".to_owned(),
                "prefixheredoc\nindented\n  further".to_owned(),
            ),
            (
                "nowdoc\nindented\n  further".to_owned(),
                "prefixnowdoc\nindented\n  further".to_owned(),
            ),
        ]),
    )]);
    assert_eq!(expected, unordered(&catalogue.all(None)));
}

#[test]
fn testExtractionSkipsClassesNamedTranslatableMessageInOtherNamespaces() {
    let Some(dir) = test_dir() else {
        return;
    };
    let extractor = extractor(vec![Arc::new(TranslatableMessageVisitor::new())]);
    let catalogue = MessageCatalogue::new("en", PhpArray::new());

    extractor
        .extract(
            &Resource::Path(
                format!("{dir}/../Fixtures/extractor-ast-other-namespace/").into_bytes(),
            ),
            &catalogue,
        )
        .expect("extract()");

    let mut expected = PhpArray::new();
    expected.insert(
        Key::from("message from the Symfony class"),
        Value::string("message from the Symfony class"),
    );
    assert_eq!(
        Value::Array(expected),
        Value::Array(catalogue.all(Some(b"messages")))
    );
}

#[test]
fn testExtractionSkipsFilesWithSyntaxErrors() {
    let Some(dir) = test_dir() else {
        return;
    };
    let extractor = extractor(vec![Arc::new(TransMethodVisitor::new())]);
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    let directory = format!("{dir}/../Fixtures/extractor-ast-syntax-error/");

    extractor
        .extract(&Resource::Path(directory.into_bytes()), &catalogue)
        .expect("extract()");

    let mut expected = PhpArray::new();
    expected.insert(
        "message from a valid file",
        Value::string("message from a valid file"),
    );
    assert_eq!(expected, catalogue.all(Some(b"messages")));
}
