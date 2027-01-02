//! Port of Symfony\Component\Translation\Tests\Dumper\IcuResFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/IcuResFileDumperTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_translation::LoaderInterface;
use php2rs_rustfony_translation::dumper::{DumperInterface, IcuResFileDumper};
use php2rs_rustfony_translation::loader::IcuResFileLoader;
use rstest::rstest;

use super::{catalogue_with, format};
use crate::common::{TmpDir, upstream_fixture};

/// `resourcebundle/res/en.res` is binary: read from upstream's checkout.
#[test]
fn testFormatCatalogue() {
    let Some(path) = upstream_fixture("resourcebundle/res/en.res") else {
        return;
    };
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = IcuResFileDumper::new();

    assert_eq!(
        std::fs::read(String::from_utf8(path).unwrap()).unwrap(),
        format(&dumper, &catalogue, "messages", &PhpArray::new())
    );
}

/// Ids of more than 64 KB in all.
fn long_ids() -> Vec<(String, String)> {
    (0..700)
        .map(|i| {
            (
                std::format!("{}{i}", "x".repeat(100)),
                std::format!("message {i}"),
            )
        })
        .collect()
}

/// PHP also reads each message with `\ResourceBundle`; the loader is the
/// port's reader of these files.
#[rstest]
#[case::short_messages(
    [
        ("Save changes", "Enregistrer"),
        ("Cancel", "Annuler"),
        ("cafe", "café"),
        ("price", "10 €"),
        ("smile", "😀"),
        ("empty", ""),
        ("a", "ab"),
    ]
    .map(|(id, message)| (id.to_owned(), message.to_owned()))
    .to_vec()
)]
#[case::more_than_64_kb_of_ids(long_ids())]
fn testDumpedMessagesCanBeLoaded(#[case] messages: Vec<(String, String)>) {
    let dir = TmpDir::new("sf_icu_res");
    let messages: PhpArray = messages
        .iter()
        .map(|(id, message)| (Key::from(id.as_str()), Value::from(message.as_str())))
        .collect();
    let catalogue = catalogue_with("en", &[]);
    catalogue.add(&messages, b"messages");
    let path = dir.0.to_string_lossy().into_owned();

    IcuResFileDumper::new()
        .dump(&catalogue, &php_array!["path" => path.as_str()])
        .unwrap();

    let loaded = IcuResFileLoader
        .load(
            std::format!("{path}/messages").as_bytes(),
            b"en",
            b"messages",
        )
        .unwrap();
    assert!(phpunit_equals(
        &Value::Array(messages),
        &Value::Array(loaded.all(Some(b"messages")))
    ));
}
