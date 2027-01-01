//! Translators, catalogues and loaders as the code of an application uses
//! them, called by name on PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_translation::dependency_injection::services::translator_bag_value;
use php2rs_rustfony_translation::dependency_injection::translator_object::call_translator_method;
use php2rs_rustfony_translation::loader::LoaderObject;
use php2rs_rustfony_translation::{
    ArrayLoader, MessageCatalogue, MessageCatalogueObject, Translator, TranslatorSubclass,
};
use rstest::rstest;

type Case = Result<Value, Thrown>;

static RECORDED: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap());

fn recorded(name: &str) -> Outcome {
    let mut cases = RECORDED.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    match outcome(&case["outcome"]).unwrap() {
        // where PHP called the method from
        Outcome::Throws { class, message } => Outcome::Throws {
            class,
            message: message.split(", called in").next().unwrap().to_owned(),
        },
        value @ Outcome::Value(_) => value,
    }
}

/// `GreetingLoader` of the recorder.
#[derive(Debug)]
struct GreetingLoader;

impl PhpObject for GreetingLoader {
    fn class(&self) -> &'static str {
        "GreetingLoader"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Translation\\Loader\\LoaderInterface"
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        assert_eq!(name, "load");
        let [resource, locale, domain] = [0, 1, 2].map(|i| arguments[i].to_php_string().unwrap());
        if resource.as_bytes() == b"refused" {
            return Some(Err(Thrown::new(
                "DomainException",
                "The resource is refused.",
                7,
            )));
        }
        let text = format!("{resource} ({locale})");
        let messages = php_array![domain => php_array!["greeting" => text]];
        Some(Ok(MessageCatalogueObject::value(MessageCatalogue::new(
            locale, messages,
        ))))
    }
}

/// `Message` of the recorder.
#[derive(Debug)]
struct Message;

impl PhpObject for Message {
    fn class(&self) -> &'static str {
        "Message"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The rule of `ShopTranslator` of the recorder.
struct ShopRule;

impl TranslatorSubclass for ShopRule {
    fn compute_fallback_locales(
        &self,
        locale: &str,
        mut computed: Vec<String>,
    ) -> Result<Vec<String>, Thrown> {
        if locale == "fr" {
            computed.insert(0, "shop_fr".to_owned());
        }
        Ok(computed)
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| panic!("{} has no method {method}", object.class()))
}

fn array_loader() -> Value {
    LoaderObject::value(
        "Symfony\\Component\\Translation\\Loader\\ArrayLoader",
        Arc::new(ArrayLoader),
    )
}

/// `$make()` of the recorder, as the value a container holds.
fn make(subclass: Option<Arc<dyn TranslatorSubclass>>) -> Value {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    let translator = Arc::new(match subclass {
        Some(subclass) => translator.with_subclass(subclass),
        None => translator,
    });
    let called = Arc::clone(&translator);
    let value = translator_bag_value(
        &["Symfony\\Component\\Translation\\Translator"],
        translator,
        Arc::new(move |name, arguments| call_translator_method(&called, name, arguments)),
    );
    let greeting = Value::new_object(GreetingLoader);
    for (method, arguments) in [
        ("setFallbackLocales", php_array![php_array!["en"]]),
        ("addLoader", php_array!["array", array_loader()]),
        ("addLoader", php_array!["greeting", greeting]),
        (
            "addResource",
            php_array!["array", php_array!["a" => "a (en)", "b" => "b (en)"], "en"],
        ),
        (
            "addResource",
            php_array!["array", php_array!["a" => "a (fr)"], "fr"],
        ),
        (
            "addResource",
            php_array!["array", php_array!["price" => "prix"], "fr", "shop"],
        ),
    ] {
        let arguments: Vec<Value> = arguments.values().cloned().collect();
        call(&value, method, &arguments).unwrap();
    }
    value
}

fn trans(translator: &Value, id: &str, locale: &str) -> Case {
    let arguments = [
        id.into(),
        PhpArray::new().into(),
        Value::Null,
        locale.into(),
    ];
    call(translator, "trans", &arguments)
}

fn list(values: impl IntoIterator<Item = Case>) -> Case {
    let values: Vec<Value> = values.into_iter().collect::<Result<_, _>>()?;
    Ok(PhpArray::list(values).into())
}

fn a_loader_of_the_application() -> Case {
    let translator = make(None);
    let resource = ["greeting".into(), "hello".into(), "de".into()];
    call(&translator, "addResource", &resource)?;
    list([
        trans(&translator, "greeting", "de"),
        trans(&translator, "a", "de"),
    ])
}

fn a_loader_that_throws() -> Case {
    let translator = make(None);
    let resource = ["greeting".into(), "refused".into(), "de".into()];
    call(&translator, "addResource", &resource)?;
    trans(&translator, "greeting", "de")
}

fn a_loader_that_is_none() -> Case {
    let arguments = ["x".into(), Value::new_object(Message)];
    call(&make(None), "addLoader", &arguments)
}

fn a_loader_by_name() -> Case {
    let resource = php_array!["a" => php_array!["b" => "text"]];
    let catalogue = call(&array_loader(), "load", &[resource.into(), "en".into()])?;
    list([
        call(&catalogue, "getLocale", &[]),
        call(&catalogue, "all", &[]),
    ])
}

fn the_catalogues() -> Case {
    let translator = make(None);
    let french = call(&translator, "getCatalogue", &["fr".into()])?;
    let fallback = call(&french, "getFallbackCatalogue", &[])?;
    let default = call(&translator, "getCatalogue", &[])?;
    let mut seen = vec![
        call(&french, "getLocale", &[]),
        call(&french, "getDomains", &[]),
        call(&french, "all", &["messages".into()]),
        call(&french, "all", &[]),
        call(&fallback, "getLocale", &[]),
        call(&fallback, "getFallbackCatalogue", &[]),
        call(&default, "getLocale", &[]),
    ];
    call(&french, "set", &["c".into(), "c (new)".into()])?;
    seen.push(trans(&translator, "c", "fr"));
    let catalogues = call(&translator, "getCatalogues", &[])?;
    for catalogue in catalogues.as_array().unwrap().values() {
        seen.push(call(catalogue, "getLocale", &[]));
    }
    list(seen)
}

fn a_catalogue() -> Case {
    let catalogue = call(&make(None), "getCatalogue", &["fr".into()])?;
    let on = |method: &str, arguments: PhpArray| {
        let arguments: Vec<Value> = arguments.values().cloned().collect();
        call(&catalogue, method, &arguments)
    };
    on(
        "add",
        php_array![php_array!["x" => "x1", "y" => "y1"], "other"],
    )?;
    on("replace", php_array![php_array!["z" => "z1"], "shop"])?;
    let resource = php_array!["n" => "n1"];
    let other = [resource.into(), "fr".into(), "new".into()];
    let other = call(&array_loader(), "load", &other)?;
    on("addCatalogue", php_array![other])?;
    on("setMetadata", php_array!["k", "v", "other"])?;
    on(
        "setCatalogueMetadata",
        php_array!["file", php_array!["x"], "other"],
    )?;
    let seen = [
        on("has", php_array!["b"]),
        on("defines", php_array!["b"]),
        on("get", php_array!["b"]),
        on("get", php_array!["none"]),
        on("get", php_array!["price", "shop"]),
        on("get", php_array!["x", "other"]),
        on("all", php_array!["shop"]),
        on("getDomains", php_array![]),
        on("getMetadata", php_array!["k", "other"]),
        on("getMetadata", php_array!["", "other"]),
        on("getMetadata", php_array!["k"]),
        on("getCatalogueMetadata", php_array!["file", "other"]),
    ];
    on("deleteMetadata", php_array!["k", "other"])?;
    on("deleteCatalogueMetadata", php_array!["file", "other"])?;
    let deleted = [
        on("getMetadata", php_array!["k", "other"]),
        on("getCatalogueMetadata", php_array!["file", "other"]),
    ];
    list(seen.into_iter().chain(deleted))
}

fn a_catalogue_of_another_locale() -> Case {
    let translator = make(None);
    let english = call(&translator, "getCatalogue", &["en".into()])?;
    let french = call(&translator, "getCatalogue", &["fr".into()])?;
    call(&french, "addCatalogue", &[english])
}

fn a_fallback_catalogue_of_the_same_locale() -> Case {
    let catalogue = call(&make(None), "getCatalogue", &["fr".into()])?;
    call(
        &catalogue,
        "addFallbackCatalogue",
        std::slice::from_ref(&catalogue),
    )
}

fn an_own_rule_for_fallback_locales() -> Case {
    let translator = make(Some(Arc::new(ShopRule)));
    let resource = php_array!["b" => "b (shop)"];
    let resource = ["array".into(), resource.into(), "shop_fr".into()];
    call(&translator, "addResource", &resource)?;
    let french = call(&translator, "getCatalogue", &["fr".into()])?;
    let fallback = call(&french, "getFallbackCatalogue", &[])?;
    let next = call(&fallback, "getFallbackCatalogue", &[])?;
    list([
        trans(&translator, "b", "fr"),
        trans(&translator, "a", "fr"),
        call(&fallback, "getLocale", &[]),
        call(&next, "getLocale", &[]),
    ])
}

#[rstest]
#[case::a_loader_of_the_application("a_loader_of_the_application", a_loader_of_the_application())]
#[case::a_loader_that_throws("a_loader_that_throws", a_loader_that_throws())]
#[case::a_loader_that_is_none("a_loader_that_is_none", a_loader_that_is_none())]
#[case::a_loader_by_name("a_loader_by_name", a_loader_by_name())]
#[case::the_catalogues("the_catalogues", the_catalogues())]
#[case::a_catalogue("a_catalogue", a_catalogue())]
#[case::a_catalogue_of_another_locale(
    "a_catalogue_of_another_locale",
    a_catalogue_of_another_locale()
)]
#[case::a_fallback_catalogue_of_the_same_locale(
    "a_fallback_catalogue_of_the_same_locale",
    a_fallback_catalogue_of_the_same_locale()
)]
#[case::an_own_rule_for_fallback_locales(
    "an_own_rule_for_fallback_locales",
    an_own_rule_for_fallback_locales()
)]
fn the_translator_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}
