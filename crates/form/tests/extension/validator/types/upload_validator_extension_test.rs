//! Port of Extension/Validator/Type/UploadValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/UploadValidatorExtensionTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::extension::validator::types::upload_validator_extension::UploadValidatorExtension;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_translation_contracts::TranslatorInterface;

use super::base_validator_extension_test_case::Result;

/// `DummyTranslator`: counts its `trans()` calls.
#[derive(Debug, Default)]
struct DummyTranslator {
    trans_calls: AtomicUsize,
}

impl TranslatorInterface for DummyTranslator {
    fn trans(
        &self,
        _id: Option<&[u8]>,
        _parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> std::result::Result<PhpString, Thrown> {
        self.trans_calls.fetch_add(1, Ordering::SeqCst);

        Ok(PhpString::from("translated max {{ max }}!"))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

/// The resolver of both tests, configured by the extension: returns the
/// resolved options.
fn resolve(translator: &Arc<DummyTranslator>) -> Result<PhpArray> {
    let extension = UploadValidatorExtension::new(translator.clone(), None);

    let resolver = OptionsResolver::new();
    resolver.set_default("post_max_size_message", Value::from("old max {{ max }}!"))?;
    resolver.set_default(
        "upload_max_size_message",
        DefaultValue::lazy(|options| {
            let post_max_size_message = options.offset_get("post_max_size_message")?;

            Ok(Callable::new(move |_| Ok(post_max_size_message.clone())).to_value())
        }),
    )?;

    extension.configure_options(&resolver)?;
    Ok(resolver.resolve(&PhpArray::new())?)
}

/// `$options['upload_max_size_message']()`.
fn call_message(options: &PhpArray) -> Result<Value> {
    let message = options
        .get(&"upload_max_size_message".into())
        .and_then(Callable::from_value)
        .ok_or("upload_max_size_message is not callable")?;
    Ok(message.call(&[])?)
}

#[test]
fn testPostMaxSizeTranslation() -> Result {
    let translator = Arc::new(DummyTranslator::default());
    let options = resolve(&translator)?;

    assert_eq!(
        Some("translated max {{ max }}!"),
        call_message(&options)?
            .as_string()
            .and_then(PhpString::to_str)
    );
    Ok(())
}

#[test]
fn testPostMaxSizeTranslationIsDeferred() -> Result {
    let translator = Arc::new(DummyTranslator::default());
    let options = resolve(&translator)?;

    assert_eq!(
        0,
        translator.trans_calls.load(Ordering::SeqCst),
        "The message must not be translated while resolving options."
    );

    call_message(&options)?;

    assert_eq!(1, translator.trans_calls.load(Ordering::SeqCst));
    Ok(())
}
