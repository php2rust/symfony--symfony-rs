//! An application's own extension class and the Twig callables that it
//! makes, as PHP objects, checked against `tests/data/objects_by_name.json`,
//! recorded by `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use symfony_twig_bridge::service::{
    ArrayLoaderObject, CallableKind, CallableObject, EnvironmentObject,
};
use twig::TwigCallable;
use twig::node::Node;

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The result of a call, as the recorder writes it.
fn told(result: Result<Value, Thrown>) -> Outcome {
    match result {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

const CLASS: &str = "PriceExtension";

/// `PriceExtension` of the recorder. `compiler` is an answer of
/// `getTokenParsers()`, which the recorder's class does not have.
#[derive(Debug, Default)]
struct PriceExtension {
    compiler: Option<Value>,
}

/// `new $class($name, $callable, $options)` in a list.
fn made(kind: CallableKind, callables: &[(&str, Value, PhpArray)]) -> Value {
    let make = |(name, callable, options): &(&str, Value, PhpArray)| {
        let arguments = [(*name).into(), callable.clone(), options.clone().into()];
        CallableObject::construct(kind, &arguments).unwrap()
    };
    Value::Array(PhpArray::list(callables.iter().map(make)))
}

impl PhpObject for PriceExtension {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CLASS,
            "Twig\\Extension\\ExtensionInterface",
            "Twig\\Extension\\GlobalsInterface",
        ]
        .contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        let price: Value = php_array![CLASS, "price"].into();
        let html: Value = php_array!["html"].into();
        Some(Ok(match name {
            "getFunctions" => made(
                CallableKind::Function,
                &[
                    (
                        "price",
                        price.clone(),
                        php_array!["is_safe" => html, "needs_context" => true],
                    ),
                    (
                        "total",
                        price,
                        php_array!["needs_environment" => true, "is_variadic" => true],
                    ),
                ],
            ),
            "getFilters" => {
                let js: Value = php_array!["js"].into();
                let options = php_array!["pre_escape" => "html", "preserves_safety" => js];
                made(CallableKind::Filter, &[("money", price, options)])
            }
            "getTests" => {
                let options = php_array!["needs_context" => true];
                made(CallableKind::Test, &[("cheap", "is_int".into(), options)])
            }
            "getGlobals" => php_array!["currency" => "EUR"].into(),
            "getTokenParsers" => self.compiler.clone()?,
            _ => return None,
        }))
    }
}

/// An environment with `extension`.
fn environment(extension: PriceExtension) -> Arc<EnvironmentObject> {
    let loader = Value::new_object(ArrayLoaderObject::new(&[]));
    let twig = EnvironmentObject::new(loader, PhpArray::new());
    let added = twig.call_method("addExtension", &[Value::new_object(extension)]);
    added.unwrap().unwrap();
    twig
}

#[fixture]
fn shop() -> Arc<EnvironmentObject> {
    environment(PriceExtension::default())
}

fn bytes(text: impl AsRef<[u8]>) -> Value {
    Value::String(PhpString::from(text.as_ref().to_vec()))
}

fn texts(list: Option<Vec<Vec<u8>>>) -> Value {
    list.map_or(Value::Null, |list| {
        Value::Array(PhpArray::list(list.into_iter().map(bytes)))
    })
}

#[rstest]
#[case::with_a_method("function", "price")]
#[case::with_a_closure("function_with_a_closure", "total")]
fn an_environment_has_the_functions(
    shop: Arc<EnvironmentObject>,
    #[case] name: &str,
    #[case] function: &str,
) {
    let told_of = |function: &TwigCallable| {
        php_array![
            bytes(function.name()),
            function.get_needs_context(),
            function.get_needs_environment(),
            function.is_variadic(),
            texts(function.get_safe(&Node::nodes(Vec::new(), 1))),
        ]
    };

    let function = shop.with_environment(|twig| twig.function(function.as_bytes()));

    let answer = told_of(&function.unwrap().unwrap());
    assert_eq!(told(Ok(answer.into())), recorded(name));
}

#[rstest]
fn an_environment_has_the_filters(shop: Arc<EnvironmentObject>) {
    let filter = shop.with_environment(|twig| twig.filter(b"money"));

    let filter = filter.unwrap().unwrap();
    let answer = php_array![
        bytes(filter.name()),
        filter.get_pre_escape().map_or(Value::Null, bytes),
        texts(Some(filter.get_preserves_safety())),
    ];
    assert_eq!(told(Ok(answer.into())), recorded("filter"));
}

#[rstest]
fn an_environment_has_the_tests(shop: Arc<EnvironmentObject>) {
    let test = shop.with_environment(|twig| twig.test(b"cheap"));

    let test = test.unwrap().unwrap();
    let answer = php_array![bytes(test.name()), test.get_needs_context()];
    assert_eq!(told(Ok(answer.into())), recorded("test"));
}

#[rstest]
fn an_environment_knows_the_class(shop: Arc<EnvironmentObject>) {
    let answer = shop.call_method("hasExtension", &[CLASS.into()]);

    assert_eq!(told(answer.unwrap()), recorded("has_extension"));
}

#[rstest]
fn an_environment_gives_the_object(shop: Arc<EnvironmentObject>) {
    let extension = shop.call_method("getExtension", &[CLASS.into()]);

    let class = extension
        .unwrap()
        .unwrap()
        .as_object()
        .unwrap()
        .class()
        .to_owned();
    assert_eq!(told(Ok(class.as_str().into())), recorded("extension"));
}

#[rstest]
fn an_environment_has_the_globals(shop: Arc<EnvironmentObject>) {
    let globals = shop.call_method("getGlobals", &[]).unwrap().unwrap();

    let currency = globals.as_array().unwrap().get(&"currency".into()).cloned();
    assert_eq!(told(Ok(currency.unwrap())), recorded("global"));
}

/// `$context + $this->getGlobals()`.
#[rstest]
#[case::a_global("name", "EUR")]
#[case::a_value_of_the_context("currency", "USD")]
fn the_globals_go_into_a_context(
    shop: Arc<EnvironmentObject>,
    #[case] name: &str,
    #[case] expected: &str,
) {
    let context = php_array![name => "USD"];
    let merged = shop
        .call_method("mergeGlobals", &[context.into()])
        .unwrap()
        .unwrap();

    let currency = merged.as_array().unwrap().get(&"currency".into()).cloned();
    assert_eq!(currency, Some(expected.into()));
}

#[rstest]
#[case::function(
    "own_function",
    CallableKind::Function,
    "a",
    "strlen".into(),
    php_array!["needs_charset" => true, "is_variadic" => true]
)]
#[case::filter(
    "own_filter",
    CallableKind::Filter,
    "b",
    Value::Null,
    php_array!["needs_is_sandboxed" => true, "needs_environment" => true]
)]
#[case::twig_test(
    "own_test",
    CallableKind::Test,
    "c",
    Value::Null,
    php_array!["needs_charset" => true, "always_allowed_in_sandbox" => true]
)]
fn a_callable_answers_as_in_php(
    #[case] name: &str,
    #[case] kind: CallableKind,
    #[case] callable: &str,
    #[case] php: Value,
    #[case] options: PhpArray,
) {
    let callable = CallableObject::construct(kind, &[callable.into(), php, options.into()]);
    let callable = callable.unwrap();
    let getters = [
        "getName",
        "getType",
        "getCallable",
        "needsCharset",
        "needsEnvironment",
        "needsContext",
        "needsIsSandboxed",
        "isAlwaysAllowedInSandbox",
        "isVariadic",
        "__toString",
    ];

    let answers = getters.map(|getter| callable.as_object().unwrap().call_method(getter, &[]));

    let answers = answers.into_iter().map(|answer| answer.unwrap().unwrap());
    assert_eq!(
        told(Ok(Value::Array(PhpArray::list(answers)))),
        recorded(name)
    );
}

#[rstest]
fn a_wrong_option_is_refused() {
    let options = php_array!["deprecation_info" => "old"];

    let filter = CallableObject::construct(
        CallableKind::Filter,
        &["a".into(), Value::Null, options.into()],
    );

    assert_eq!(told(filter), recorded("wrong_deprecation_info"));
}

/// Rust only: a tag is code of the compiler.
#[rstest]
fn an_extension_with_a_tag_is_refused() {
    let parsers = php_array![Value::new_object(PriceExtension::default())];
    let compiler = Some(parsers.into());

    let built = environment(PriceExtension { compiler }).environment();

    assert_eq!(
        built.err().unwrap().message(),
        b"PriceExtension::getTokenParsers() gives code of the compiler, which has no Rust counterpart."
    );
}
