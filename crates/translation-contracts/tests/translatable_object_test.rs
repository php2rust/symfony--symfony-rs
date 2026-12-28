//! A translatable message as a PHP object: its class has the method
//! `trans()`, which a template looks for (`message.trans is defined`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_translation_contracts::translatable_object::TranslatableObject;
use php2rs_rustfony_translation_contracts::translator_object::TranslatorObject;
use php2rs_rustfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

/// Gives the id and the locale.
struct Translator;

impl TranslatorInterface for Translator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        _parameters: &PhpArray,
        _domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let id = String::from_utf8_lossy(id.unwrap_or_default()).into_owned();
        Ok(format!("{id} ({})", locale.unwrap_or("none")).into())
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

struct Greeting;

impl TranslatableInterface for Greeting {
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        translator.trans(Some(b"hello"), &PhpArray::new(), None, locale)
    }
}

#[test]
fn a_translatable_has_the_method_trans() {
    let Value::Object(object) = TranslatableObject::new("Greeting", Arc::new(Greeting)).value()
    else {
        unreachable!("an object");
    };
    let translator = TranslatorObject::new(&[], Arc::new(Translator)).into_value();

    assert_eq!(vec!["trans".to_owned()], object.methods());
    assert_eq!(
        Value::from("hello (fr)"),
        object
            .call_method("trans", &[translator.clone(), Value::from("fr")])
            .unwrap()
            .unwrap()
    );
    assert_eq!(
        Value::from("hello (none)"),
        object.call_method("TRANS", &[translator]).unwrap().unwrap()
    );
    assert_eq!(
        "TypeError",
        object
            .call_method("trans", &[Value::Null])
            .unwrap()
            .unwrap_err()
            .class
    );
}
