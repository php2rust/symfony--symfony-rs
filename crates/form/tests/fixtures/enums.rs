//! Port of Tests/Fixtures/Answer.php, Number.php, Suit.php and
//! TranslatableTextAlign.php: the enums of `EnumTypeTest`.
//!
//! Upstream: symfony/form Tests/Fixtures/Answer.php Tests/Fixtures/Number.php Tests/Fixtures/Suit.php Tests/Fixtures/TranslatableTextAlign.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

/// `Answer::class`.
pub const ANSWER: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Answer";
/// `Number::class`.
pub const NUMBER: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Number";
/// `Suit::class`.
pub const SUIT: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Suit";
/// `TranslatableTextAlign::class`.
pub const TRANSLATABLE_TEXT_ALIGN: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\TranslatableTextAlign";

/// The cases of `enum $class { case ...; }` as values.
fn declare(class: &str, cases: &[(&str, Option<Value>)]) -> Vec<Value> {
    let cases: Vec<(String, Option<Value>)> = cases
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    EnumCase::declare(class, &cases)
        .into_iter()
        .map(|case| Value::Object(case.object()))
        .collect()
}

/// `Answer::cases()`: `Yes`, `No`, `FourtyTwo`.
pub fn answer_cases() -> Vec<Value> {
    declare(ANSWER, &[("Yes", None), ("No", None), ("FourtyTwo", None)])
}

/// `Number::cases()`: `One = 101`, `Two = 102`, `Three = 103`.
pub fn number_cases() -> Vec<Value> {
    declare(
        NUMBER,
        &[
            ("One", Some(Value::from(101))),
            ("Two", Some(Value::from(102))),
            ("Three", Some(Value::from(103))),
        ],
    )
}

/// `Suit::cases()`: `Hearts = 'H'`, `Diamonds = 'D'`, `Clubs = 'C'`,
/// `Spades = 'S'`.
pub fn suit_cases() -> Vec<Value> {
    declare(
        SUIT,
        &[
            ("Hearts", Some(Value::from("H"))),
            ("Diamonds", Some(Value::from("D"))),
            ("Clubs", Some(Value::from("C"))),
            ("Spades", Some(Value::from("S"))),
        ],
    )
}

/// A case of `enum TranslatableTextAlign implements TranslatableInterface`.
#[derive(Debug)]
pub struct TranslatableTextAlign {
    name: &'static str,
}

impl TranslatableInterface for TranslatableTextAlign {
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        translator.trans(Some(self.name.as_bytes()), &PhpArray::new(), None, locale)
    }
}

impl PhpObject for TranslatableTextAlign {
    fn class(&self) -> &str {
        TRANSLATABLE_TEXT_ALIGN
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("name", Value::from(self.name));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            TRANSLATABLE_TEXT_ALIGN,
            "UnitEnum",
            "Symfony\\Contracts\\Translation\\TranslatableInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The cases (singletons): `Left`, `Center`, `Right`.
static TEXT_ALIGNS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    ["Left", "Center", "Right"]
        .map(|name| {
            let case = Arc::new(TranslatableTextAlign { name });
            TranslatableObject::of_object(Arc::clone(&case) as Object, case).value()
        })
        .to_vec()
});

/// `TranslatableTextAlign::cases()`.
pub fn translatable_text_align_cases() -> Vec<Value> {
    TEXT_ALIGNS.clone()
}

/// The case `$class::$name` of a declared enum.
pub fn case(cases: fn() -> Vec<Value>, name: &str) -> Value {
    cases()
        .into_iter()
        .find(|case| {
            case.as_object()
                .and_then(|object| {
                    object
                        .properties()
                        .get(&php2rs_compatibility_tools::value::Key::from("name"))
                        .cloned()
                })
                .is_some_and(|n| n.identical(&Value::from(name)))
        })
        .unwrap_or(Value::Null)
}

/// Declares the enums (PHP loads them).
pub fn register() {
    php2rs_rustfony_form::php::register_enum(ANSWER, false, answer_cases);
    php2rs_rustfony_form::php::register_enum(NUMBER, true, number_cases);
    php2rs_rustfony_form::php::register_enum(SUIT, true, suit_cases);
    php2rs_rustfony_form::php::register_enum(
        TRANSLATABLE_TEXT_ALIGN,
        false,
        translatable_text_align_cases,
    );
}
