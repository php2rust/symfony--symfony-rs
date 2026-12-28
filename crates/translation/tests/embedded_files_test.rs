//! The file loaders read the files of an embedded package (`vendor://`),
//! as PHP reads a bundle's `translations/` from a phar.
//!
//! Upstream: none

use php2rs_rustfony_translation::{
    Class, JsonFileLoader, LoaderInterface, XliffFileLoader, YamlFileLoader,
};
use rstest::rstest;
use symfony_finder::embedded::embed;

const XLIFF: &str = r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="nl" datatype="plaintext" original="file.ext">
        <body>
            <trans-unit id="1"><source>foo</source><target>bar</target></trans-unit>
        </body>
    </file>
</xliff>
"#;

#[rstest]
#[case::xliff(&XliffFileLoader::default(), "xlf", XLIFF)]
#[case::json(&JsonFileLoader::default(), "json", r#"{"foo": "bar"}"#)]
#[case::yaml(&YamlFileLoader::default(), "yaml", "foo: bar")]
fn an_embedded_file_is_loaded(
    #[case] loader: &dyn LoaderInterface,
    #[case] extension: &str,
    #[case] contents: &str,
) {
    let url = embed(
        &format!("acme/bundle/translations/messages.nl.{extension}"),
        contents.as_bytes(),
    );

    let catalogue = loader.load(url.as_bytes(), b"nl", b"messages").unwrap();

    assert_eq!("bar", catalogue.get(b"foo", b"messages").to_string_lossy());
    assert_eq!(1, catalogue.get_resources().len());
}

#[test]
fn a_missing_embedded_file_is_not_found() {
    let error = XliffFileLoader::default()
        .load(
            b"vendor://acme/bundle/translations/missing.xlf",
            b"nl",
            b"messages",
        )
        .unwrap_err();

    assert!(matches!(error.class(), Class::NotFoundResource));
}
