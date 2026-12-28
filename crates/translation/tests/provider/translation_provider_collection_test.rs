//! TranslationProviderCollectionTest.php at symfony/translation v8.2.2.
//! Names and assertions are PHPUnit's; `assertSame()` on providers is
//! `Arc::ptr_eq`.
//!
//! Upstream: symfony/translation Tests/Provider/TranslationProviderCollectionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_translation::provider::{
    NullProvider, ProviderInterface, TranslationProviderCollection,
};
use rstest::{fixture, rstest};

/// `createProviderCollection()`.
#[fixture]
fn collection() -> TranslationProviderCollection {
    TranslationProviderCollection::new([
        (
            Key::from("foo"),
            Arc::new(NullProvider) as Arc<dyn ProviderInterface>,
        ),
        (Key::from("baz"), Arc::new(NullProvider)),
    ])
}

#[rstest]
fn testKeys(collection: TranslationProviderCollection) {
    assert_eq!(collection.keys(), [Key::from("foo"), Key::from("baz")]);
}

#[rstest]
fn testKeysWithGenerator() {
    // `(static function () { yield 'foo' => ...; yield 'baz' => ...; })()`.
    let generator = ["foo", "baz"].into_iter().map(|name| {
        (
            Key::from(name),
            Arc::new(NullProvider) as Arc<dyn ProviderInterface>,
        )
    });
    assert_eq!(
        TranslationProviderCollection::new(generator).keys(),
        [Key::from("foo"), Key::from("baz")]
    );
}

#[rstest]
fn testToString(collection: TranslationProviderCollection) {
    assert_eq!(collection.to_php_string().as_bytes(), b"[foo,baz]");
}

#[rstest]
fn testHas(collection: TranslationProviderCollection) {
    assert!(collection.has("foo"));
}

#[rstest]
fn testGet() {
    let provider: Arc<dyn ProviderInterface> = Arc::new(NullProvider);
    let collection = TranslationProviderCollection::new([
        (Key::from("foo"), provider.clone()),
        (Key::from("baz"), Arc::new(NullProvider)),
    ]);
    assert!(Arc::ptr_eq(&provider, &collection.get("foo").unwrap()));
}

#[rstest]
fn testGetThrowsException(collection: TranslationProviderCollection) {
    let error = collection.get("invalid").unwrap_err();
    assert_eq!(
        (error.class().is_invalid_argument(), error.get_message()),
        (
            true,
            &b"Provider \"invalid\" not found. Available: \"[foo,baz]\"."[..]
        )
    );
}
