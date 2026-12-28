//! `TranslationExtension` without a translator, against PHP
//! (`tests/data/translation.json`, `scripts/record.sh
//! twig-bridge-translation`): `trans()` on messages, parameters, counts
//! (plural forms), translatable messages and the arguments upstream
//! refuses, and `createTranslatable()`. Upstream's `TranslationExtensionTest`
//! needs the `trans` tag and symfony/translation's `Translator`, not
//! ported yet.
//!
//! Upstream: none

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use serde_json::{Value as Json, json};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_twig_bridge::extension::TranslationExtension;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/translation.json")).expect("translation.json")
});

const PLURAL: &str = "{0} no apples|{1} one apple|]1,Inf[ %count% apples";

fn text(s: &PhpString) -> Json {
    Json::from(s.to_string_lossy().into_owned())
}

fn outcome(result: Result<Json, twig::Error>) -> Json {
    match result {
        Ok(value) => json!(["returns", value]),
        Err(e) => json!([
            "throws",
            e.class(),
            String::from_utf8_lossy(e.message()).into_owned()
        ]),
    }
}

fn trans(
    message: &Value,
    arguments: &Value,
    domain: Option<&str>,
    locale: Option<&str>,
    count: Option<i64>,
) -> Json {
    let extension = TranslationExtension::new(None);
    outcome(
        extension
            .trans(message, arguments, domain, locale, count)
            .map(|s| text(&s)),
    )
}

fn translatable(message: &str, parameters: PhpArray) -> Value {
    TranslatableMessage::new(message, parameters, None).value()
}

fn none() -> Value {
    Value::Array(PhpArray::new())
}

fn name(value: &str) -> Value {
    Value::Array(php_array!["%name%" => value])
}

fn check(case: &str, actual: &Json) {
    assert_eq!(&DATA[case], actual, "{case}");
}

#[test]
fn message() {
    check(
        "message",
        &trans(&Value::from("Hello"), &none(), None, None, None),
    );
}

#[test]
fn parameters() {
    check(
        "parameters",
        &trans(
            &Value::from("Hello %name%"),
            &name("Fabien"),
            None,
            None,
            None,
        ),
    );
}

#[test]
fn domain_and_locale() {
    check(
        "domain_and_locale",
        &trans(
            &Value::from("Hello %name%"),
            &name("Fabien"),
            Some("messages"),
            Some("fr"),
            None,
        ),
    );
}

#[test]
fn counts() {
    for count in [0, 1, 5] {
        check(
            &format!("count_{count}"),
            &trans(&Value::from(PLURAL), &none(), None, None, Some(count)),
        );
    }
}

#[test]
fn count_parameter_wins() {
    check(
        "count_parameter_wins",
        &trans(
            &Value::from(PLURAL),
            &Value::Array(php_array!["%count%" => 3]),
            None,
            None,
            Some(7),
        ),
    );
}

#[test]
fn plural_without_count() {
    check(
        "plural_without_count",
        &trans(
            &Value::from(PLURAL),
            &Value::Array(php_array!["%count%" => 2]),
            None,
            None,
            None,
        ),
    );
}

#[test]
fn russian_plural() {
    check(
        "russian_plural",
        &trans(
            &Value::from("%count% яблоко|%count% яблока|%count% яблок"),
            &none(),
            None,
            Some("ru"),
            Some(22),
        ),
    );
}

#[test]
fn empty_and_null() {
    check("empty", &trans(&Value::from(""), &none(), None, None, None));
    check("null", &trans(&Value::Null, &none(), None, None, None));
}

#[test]
fn stringable() {
    let message = StringableObject::object("Stringable@anonymous", "Hello %name%");
    check(
        "stringable",
        &trans(&message, &name("Rust"), None, None, None),
    );
}

#[test]
fn string_arguments() {
    check(
        "string_arguments",
        &trans(&Value::from("Hello"), &Value::from("fr"), None, None, None),
    );
}

#[test]
fn translatables() {
    let hello = || translatable("Hello %name%", php_array!["%name%" => "Fabien"]);
    check("translatable", &trans(&hello(), &none(), None, None, None));
    check(
        "translatable_locale",
        &trans(&hello(), &Value::from("fr"), None, None, None),
    );
    let nested = translatable(
        "Hello %name%",
        php_array!["%name%" => translatable("dear %who%", php_array!["%who%" => "Fabien"])],
    );
    check(
        "translatable_nested",
        &trans(&nested, &none(), None, None, None),
    );
    check(
        "translatable_empty",
        &trans(
            &translatable("", PhpArray::new()),
            &none(),
            None,
            None,
            None,
        ),
    );
    check(
        "translatable_array_arguments",
        &trans(
            &translatable("Hello", PhpArray::new()),
            &name("Fabien"),
            None,
            None,
            None,
        ),
    );
    check(
        "translatable_empty_arguments",
        &trans(
            &translatable("Hello", PhpArray::new()),
            &none(),
            None,
            None,
            None,
        ),
    );
}

fn created(message: &TranslatableMessage) -> Json {
    let parameters = if message.get_parameters().is_empty() {
        json!([])
    } else {
        let map: serde_json::Map<String, Json> = message
            .get_parameters()
            .iter()
            .map(|(k, v)| {
                (
                    String::from_utf8_lossy(&k.bytes()).into_owned(),
                    Json::from(
                        v.to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    ),
                )
            })
            .collect();
        Json::Object(map)
    };
    json!(["returns", {
        "message": text(message.get_message()),
        "parameters": parameters,
        "domain": message.get_domain(),
    }])
}

#[test]
fn create_translatable() {
    let extension = TranslationExtension::new(None);
    check(
        "create_translatable",
        &created(&extension.create_translatable(
            PhpString::from("Hello %name%"),
            php_array!["%name%" => "Fabien"],
            Some("admin"),
        )),
    );
    check(
        "create_translatable_defaults",
        &created(&extension.create_translatable(PhpString::from("Hello"), PhpArray::new(), None)),
    );
}
