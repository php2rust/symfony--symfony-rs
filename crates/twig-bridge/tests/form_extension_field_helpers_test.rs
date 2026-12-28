//! Port of Tests/Extension/FormExtensionFieldHelpersTest.php, with the
//! `StubTranslator` fixture (Tests/Extension/Fixtures/StubTranslator.php).
//!
//! `getFieldChoices()` gives an array keyed by the labels here (upstream
//! yields the pairs from a generator); the labels of these choices are
//! distinct, so the pairs are the same.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/FormExtensionFieldHelpersTest.php Tests/Extension/Fixtures/StubTranslator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::extension::core::types::{choice_type, form_type, text_type};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_error::FormError;
use symfony_form::form_view::FormViewRef;
use symfony_form::forms;
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface, strtr};
use symfony_twig_bridge::extension::FormExtension;

/// `StubTranslator`: `[trans]{id with the parameters replaced}[/trans]`.
#[derive(Debug)]
pub struct StubTranslator;

impl TranslatorInterface for StubTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut translated = PhpArray::new();
        for (key, value) in parameters.iter() {
            let value = match TranslatableMessage::of(value) {
                Some(translatable) => Value::String(translatable.trans(self, locale)?),
                None => value.clone(),
            };
            translated.insert(key.clone(), value);
        }

        let mut out = b"[trans]".to_vec();
        out.extend_from_slice(strtr(id.unwrap_or_default(), &translated)?.as_bytes());
        out.extend_from_slice(b"[/trans]");
        Ok(PhpString::from(out))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

struct Fixture {
    raw_extension: FormExtension,
    translator_extension: FormExtension,
    view: FormViewRef,
}

#[expect(clippy::too_many_lines, reason = "upstream's setUp(), one form")]
fn set_up() -> Fixture {
    let raw_extension = FormExtension::new(None);
    let translator_extension = FormExtension::new(Some(Arc::new(StubTranslator)));

    let data = php_array![
        "username" => "tgalopin",
        "choice_multiple" => php_array!["sugar", "salt"],
    ];

    let builder = forms::create_form_factory()
        .create_named_builder(
            "register",
            form_type::CLASS,
            Value::from(data),
            PhpArray::new(),
        )
        .unwrap();
    let add = |name: &str, type_: &str, options: PhpArray| {
        builder
            .add(BuilderChild::from(name), Some(type_), options)
            .unwrap();
    };
    add(
        "username",
        text_type::CLASS,
        php_array![
            "label" => "base.username",
            "label_translation_parameters" => php_array!["%label_brand%" => "Symfony"],
            "help" => "base.username_help",
            "help_translation_parameters" => php_array!["%help_brand%" => "Symfony"],
            "translation_domain" => "forms",
        ],
    );
    add(
        "choice_flat",
        choice_type::CLASS,
        php_array![
            "choices" => php_array![
                "base.yes" => "yes",
                "base.no" => "no",
            ],
            "choice_translation_domain" => "forms",
        ],
    );
    add(
        "choice_grouped",
        choice_type::CLASS,
        php_array![
            "choices" => php_array![
                "base.europe" => php_array![
                    "base.fr" => "fr",
                    "base.de" => "de",
                ],
                "base.asia" => php_array![
                    "base.cn" => "cn",
                    "base.jp" => "jp",
                ],
            ],
            "choice_translation_domain" => "forms",
            "label_format" => "label format for field \"%name%\" with id \"%id%\"",
        ],
    );
    add(
        "choice_multiple",
        choice_type::CLASS,
        php_array![
            "choices" => php_array![
                "base.sugar" => "sugar",
                "base.salt" => "salt",
            ],
            "multiple" => true,
            "expanded" => true,
            "label" => false,
        ],
    );
    add(
        "parametrized_choice_label",
        choice_type::CLASS,
        php_array![
            "choices" => php_array![
                php2rs_compatibility_tools::value::object::StdClass::object(php_array!["value" => "yes", "label" => "parametrized.%yes%"]),
                php2rs_compatibility_tools::value::object::StdClass::object(php_array!["value" => "no", "label" => "parametrized.%no%"]),
            ],
            "choice_value" => "value",
            "choice_label" => "label",
            "choice_translation_domain" => "forms",
            "choice_translation_parameters" => php_array![
                php_array!["%yes%" => "YES"],
                php_array!["%no%" => "NO"],
            ],
        ],
    );
    add(
        "translatable_choice_label",
        choice_type::CLASS,
        php_array![
            "choices" => php_array!["yes", "no"],
            "choice_label" => Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or_default();
                Ok(TranslatableMessage::new(
                    "parametrized.%value%",
                    php_array!["%value%" => choice],
                    Some("forms"),
                )
                .value())
            })
            .to_value(),
        ],
    );
    let form = builder.get_form().unwrap();

    form.get("username")
        .unwrap()
        .add_error(FormError::message("username.max_length"))
        .unwrap();

    let view = form.create_view(None).unwrap();
    Fixture {
        raw_extension,
        translator_extension,
        view,
    }
}

impl Fixture {
    fn child(&self, name: &str) -> FormViewRef {
        self.view.offset_get(name).unwrap()
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// `foreach ($choices as $label => $value)`: the label and value pairs.
fn pairs(choices: &PhpArray) -> Vec<(String, Value)> {
    choices
        .iter()
        .map(|(key, value)| {
            (
                String::from_utf8_lossy(&key.bytes()).into_owned(),
                value.clone(),
            )
        })
        .collect()
}

/// The pairs of a list of choices that are not grouped.
fn flat(choices: &PhpArray) -> Vec<(String, String)> {
    pairs(choices)
        .into_iter()
        .map(|(label, value)| (label, text(&value)))
        .collect()
}

/// The pairs of grouped choices: each group's label and pairs.
fn grouped(choices: &PhpArray) -> Vec<(String, Vec<(String, String)>)> {
    pairs(choices)
        .into_iter()
        .map(|(label, group)| {
            let Value::Array(group) = group else {
                panic!("a group, got {group:?}");
            };
            (label, flat(&group))
        })
        .collect()
}

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(label, value)| ((*label).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn testFieldName() {
    let f = set_up();
    assert!(!f.child("username").is_rendered());
    assert_eq!(
        "register[username]",
        text(&f.raw_extension.get_field_name(&f.child("username")))
    );
    assert!(f.child("username").is_rendered());
}

#[test]
fn testFieldId() {
    let f = set_up();
    assert_eq!(
        "register_username",
        text(&f.raw_extension.get_field_id(&f.child("username")))
    );
    assert_eq!(
        "register_choice_multiple",
        text(&f.raw_extension.get_field_id(&f.child("choice_multiple")))
    );
}

#[test]
fn testFieldValue() {
    let f = set_up();
    assert_eq!(
        "tgalopin",
        text(&f.raw_extension.get_field_value(&f.child("username")))
    );
    assert!(
        f.raw_extension
            .get_field_value(&f.child("choice_multiple"))
            .identical(&Value::from(php_array!["sugar", "salt"]))
    );
}

#[test]
fn testFieldLabel() {
    let f = set_up();
    assert_eq!(
        "base.username",
        text(
            &f.raw_extension
                .get_field_label(&f.child("username"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldTranslatedLabel() {
    let f = set_up();
    assert_eq!(
        "[trans]base.username[/trans]",
        text(
            &f.translator_extension
                .get_field_label(&f.child("username"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldLabelFromFormat() {
    let f = set_up();
    assert_eq!(
        "label format for field \"choice_grouped\" with id \"register_choice_grouped\"",
        text(
            &f.raw_extension
                .get_field_label(&f.child("choice_grouped"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldLabelFallsBackToName() {
    let f = set_up();
    assert_eq!(
        "Choice flat",
        text(
            &f.raw_extension
                .get_field_label(&f.child("choice_flat"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldLabelReturnsNullWhenLabelIsDisabled() {
    let f = set_up();
    assert_eq!(
        Value::Null,
        f.raw_extension
            .get_field_label(&f.child("choice_multiple"))
            .unwrap()
    );
}

#[test]
fn testFieldHelp() {
    let f = set_up();
    assert_eq!(
        "base.username_help",
        text(
            &f.raw_extension
                .get_field_help(&f.child("username"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldTranslatedHelp() {
    let f = set_up();
    assert_eq!(
        "[trans]base.username_help[/trans]",
        text(
            &f.translator_extension
                .get_field_help(&f.child("username"))
                .unwrap()
        )
    );
}

#[test]
fn testFieldErrors() {
    let f = set_up();
    let errors = f.raw_extension.get_field_errors(&f.child("username"));
    assert_eq!(vec!["username.max_length".to_owned()], errors);
}

#[test]
fn testFieldTranslatedErrors() {
    let f = set_up();
    let errors = f
        .translator_extension
        .get_field_errors(&f.child("username"));
    assert_eq!(vec!["username.max_length".to_owned()], errors);
}

#[test]
fn testFieldChoicesFlat() {
    let f = set_up();
    let choices = f
        .raw_extension
        .get_field_choices(&f.child("choice_flat"))
        .unwrap();

    assert_eq!(
        owned(&[("base.yes", "yes"), ("base.no", "no")]),
        flat(&choices)
    );
}

#[test]
fn testFieldTranslatedChoicesFlat() {
    let f = set_up();
    let choices = f
        .translator_extension
        .get_field_choices(&f.child("choice_flat"))
        .unwrap();

    assert_eq!(
        owned(&[
            ("[trans]base.yes[/trans]", "yes"),
            ("[trans]base.no[/trans]", "no")
        ]),
        flat(&choices)
    );
}

#[test]
fn testFieldChoicesGrouped() {
    let f = set_up();
    let choices = f
        .raw_extension
        .get_field_choices(&f.child("choice_grouped"))
        .unwrap();

    assert_eq!(
        vec![
            (
                "base.europe".to_owned(),
                owned(&[("base.fr", "fr"), ("base.de", "de")])
            ),
            (
                "base.asia".to_owned(),
                owned(&[("base.cn", "cn"), ("base.jp", "jp")])
            ),
        ],
        grouped(&choices)
    );
}

#[test]
fn testFieldTranslatedChoicesGrouped() {
    let f = set_up();
    let choices = f
        .translator_extension
        .get_field_choices(&f.child("choice_grouped"))
        .unwrap();

    assert_eq!(
        vec![
            (
                "[trans]base.europe[/trans]".to_owned(),
                owned(&[
                    ("[trans]base.fr[/trans]", "fr"),
                    ("[trans]base.de[/trans]", "de")
                ])
            ),
            (
                "[trans]base.asia[/trans]".to_owned(),
                owned(&[
                    ("[trans]base.cn[/trans]", "cn"),
                    ("[trans]base.jp[/trans]", "jp")
                ])
            ),
        ],
        grouped(&choices)
    );
}

#[test]
fn testFieldChoicesMultiple() {
    let f = set_up();
    let choices = f
        .raw_extension
        .get_field_choices(&f.child("choice_multiple"))
        .unwrap();

    assert_eq!(
        owned(&[("base.sugar", "sugar"), ("base.salt", "salt")]),
        flat(&choices)
    );
}

#[test]
fn testFieldTranslatedChoicesMultiple() {
    let f = set_up();
    let choices = f
        .translator_extension
        .get_field_choices(&f.child("choice_multiple"))
        .unwrap();

    assert_eq!(
        owned(&[
            ("[trans]base.sugar[/trans]", "sugar"),
            ("[trans]base.salt[/trans]", "salt")
        ]),
        flat(&choices)
    );
}

#[test]
fn testChoiceParametrizedLabel() {
    let f = set_up();
    let choices = f
        .translator_extension
        .get_field_choices(&f.child("parametrized_choice_label"))
        .unwrap();

    assert_eq!(
        owned(&[
            ("[trans]parametrized.YES[/trans]", "yes"),
            ("[trans]parametrized.NO[/trans]", "no")
        ]),
        flat(&choices)
    );
}

#[test]
fn testChoiceTranslatableLabel() {
    let f = set_up();
    let choices = f
        .translator_extension
        .get_field_choices(&f.child("translatable_choice_label"))
        .unwrap();

    assert_eq!(
        owned(&[
            ("[trans]parametrized.yes[/trans]", "yes"),
            ("[trans]parametrized.no[/trans]", "no")
        ]),
        flat(&choices)
    );
}
