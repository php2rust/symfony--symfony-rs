//! StaticMessageTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/StaticMessageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::static_message::StaticMessage;
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use rstest::rstest;
use symfony_translation_contracts::TranslatableInterface;

use crate::common::messages;

#[rstest]
fn testTrans() {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(messages(&[("Symfony is great!", "Symfony est super !")])),
            "fr",
            Some(""),
        )
        .unwrap();

    let translatable = StaticMessage::new("Symfony is great!");

    assert_eq!(
        translatable
            .trans(&translator, Some("fr"))
            .unwrap()
            .as_bytes(),
        b"Symfony is great!"
    );
}
