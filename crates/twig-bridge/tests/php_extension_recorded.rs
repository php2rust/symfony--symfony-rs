//! Templates that call the functions, filters and tests of an
//! application's own extension class, checked against
//! `tests/data/php_extension.json`, recorded by
//! `oracle/recorders/twig_php_extension.php` (`scripts/record.sh
//! twig-php-extension`). The classes here are those of the recorder.
//!
//! Upstream: none

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_twig_bridge::service::{
    ArrayLoaderObject, CallableKind, CallableObject, ContainerRuntimeLoader, EnvironmentObject,
};
use symfony_type_info::class_table;

const EXTENSION: &str = "ShopExtension";
const RUNTIME: &str = "ShopRuntime";

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |text| text.to_string_lossy().into_owned())
}

/// The argument at `index`, else the default of the parameter.
fn argument(arguments: &[Value], index: usize, default: impl Into<Value>) -> Value {
    arguments
        .get(index)
        .cloned()
        .unwrap_or_else(|| default.into())
}

fn total_info() -> MethodInfo {
    MethodInfo::new("total")
        .parameter(ParameterInfo::new("twig").typed("Twig\\Environment"))
        .parameter(ParameterInfo::new("label").typed("string"))
        .parameter(
            ParameterInfo::new("amounts")
                .typed("array")
                .optional(PhpArray::new().into()),
        )
}

fn cheap_info() -> MethodInfo {
    MethodInfo::new("{closure}")
        .parameter(ParameterInfo::new("amount").typed("int"))
        .parameter(ParameterInfo::new("limit").typed("int").optional(10.into()))
}

/// What PHP's reflection knows of the recorder's classes.
fn declare_classes() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let int = |name: &str| ParameterInfo::new(name).typed("int");
        let string = |name: &str| ParameterInfo::new(name).typed("string");
        class_table::declare_class(
            ClassInfo::new(EXTENSION)
                .method(
                    MethodInfo::new("price")
                        .parameter(ParameterInfo::new("context").typed("array"))
                        .parameter(int("amount"))
                        .parameter(string("currency").optional("EUR".into())),
                )
                .method(
                    MethodInfo::new("tax")
                        .parameter(string("country"))
                        .parameter(int("amount").optional(1.into())),
                )
                .method(
                    MethodInfo::new("state")
                        .parameter(string("charset"))
                        .parameter(ParameterInfo::new("isSandboxed").typed("bool"))
                        .parameter(
                            ParameterInfo::new("end")
                                .typed("?string")
                                .optional(Value::Null),
                        ),
                )
                .method(MethodInfo::new("sum").parameter(int("amounts").variadic()))
                .method(MethodInfo::new("broken"))
                .method(
                    MethodInfo::new("loud")
                        .static_()
                        .parameter(string("text"))
                        .parameter(string("end").optional("!".into())),
                ),
        );
        class_table::declare_class(
            ClassInfo::new(RUNTIME).method(
                MethodInfo::new("money")
                    .parameter(int("amount"))
                    .parameter(string("currency").optional("EUR".into()))
                    .parameter(
                        ParameterInfo::new("short")
                            .typed("bool")
                            .optional(false.into()),
                    ),
            ),
        );
        let names = ClassInfo::new("Names").method(
            MethodInfo::new("initials")
                .static_()
                .parameter(string("name"))
                .parameter(string("end").optional(".".into())),
        );
        class_table::declare_class(ClassInfo::new("MoreNames").extends(&names));
        class_table::declare_class(names);
        class_table::declare_static_method("Names", "initials", initials);
        class_table::declare_class(ClassInfo::new("LostRuntime").method(MethodInfo::new("find")));
    });
}

/// `Names::initials()`.
#[expect(clippy::unnecessary_wraps, reason = "the type of a static method")]
fn initials(arguments: &[Value]) -> Result<Value, Thrown> {
    let end = text(&argument(arguments, 1, "."));
    let name = text(&arguments[0]);
    let parts = name.split(' ').map(|part| format!("{}{end}", &part[..1]));
    Ok(parts.collect::<String>().as_str().into())
}

/// `ShopRuntime`.
#[derive(Debug, Default)]
struct ShopRuntime {
    calls: AtomicI64,
}

impl PhpObject for ShopRuntime {
    fn class(&self) -> &'static str {
        RUNTIME
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name != "money" {
            return None;
        }
        let currency = text(&argument(arguments, 1, "EUR"));
        let space = if argument(arguments, 2, false).is_truthy() {
            ""
        } else {
            " "
        };
        let calls = self.calls.fetch_add(1, Ordering::Relaxed) + 1;
        let amount = to_int(&arguments[0]);
        Some(Ok(format!("{amount}{space}{currency}#{calls}")
            .as_str()
            .into()))
    }
}

/// The container of the runtimes, as `FactoryRuntimeLoader` has them.
#[derive(Debug)]
struct Runtimes(Value);

impl PhpObject for Runtimes {
    fn class(&self) -> &'static str {
        "Runtimes"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "has" => Some(Ok((text(&arguments[0]) == RUNTIME).into())),
            "get" => Some(Ok(self.0.clone())),
            _ => None,
        }
    }
}

/// `total()`, which the recorder gives as a closure.
fn total(arguments: &[Value]) -> Result<Value, Thrown> {
    let charset = arguments[0]
        .as_object()
        .and_then(|twig| twig.call_method("getCharset", &[]))
        .unwrap()?;
    let amounts = argument(arguments, 2, PhpArray::new());
    let amounts = amounts.as_array().unwrap();
    let sum: i64 = amounts.values().map(to_int).sum();
    let keys: Vec<String> = amounts.keys().map(|key| text(&key.to_value())).collect();
    let (charset, label) = (text(&charset), text(&arguments[1]));
    Ok(format!("{charset} {label}{sum}{}", keys.join(","))
        .as_str()
        .into())
}

/// `new $class($name, $callable, $options)` in a list.
fn made(kind: CallableKind, callables: &[(&str, Value, PhpArray)]) -> Value {
    let make = |(name, callable, options): &(&str, Value, PhpArray)| {
        let arguments = [(*name).into(), callable.clone(), options.clone().into()];
        CallableObject::construct(kind, &arguments).unwrap()
    };
    Value::Array(PhpArray::list(callables.iter().map(make)))
}

/// `ShopExtension`.
#[derive(Debug, Clone)]
struct ShopExtension;

impl ShopExtension {
    fn functions(&self) -> Value {
        let own = |method: &str| php_array![Value::new_object(self.clone()), method].into();
        let html: Value = php_array!["html"].into();
        let total = Closure::throwing(total).with_reflection(total_info());
        made(
            CallableKind::Function,
            &[
                (
                    "price",
                    own("price"),
                    php_array!["needs_context" => true, "is_safe" => html],
                ),
                (
                    "total",
                    Value::new_object(total),
                    php_array!["needs_environment" => true, "is_variadic" => true],
                ),
                ("tax_*", own("tax"), PhpArray::new()),
                (
                    "state",
                    own("state"),
                    php_array!["needs_charset" => true, "needs_is_sandboxed" => true],
                ),
                ("sum", own("sum"), php_array!["is_variadic" => true]),
                ("broken", own("broken"), PhpArray::new()),
                (
                    "lost",
                    php_array!["LostRuntime", "find"].into(),
                    PhpArray::new(),
                ),
            ],
        )
    }
}

impl PhpObject for ShopExtension {
    fn class(&self) -> &'static str {
        EXTENSION
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [EXTENSION, "Twig\\Extension\\ExtensionInterface"].contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let given = |index: usize| text(&arguments[index]);
        let answer: Value = match name {
            "getFunctions" => self.functions(),
            "getFilters" => made(
                CallableKind::Filter,
                &[
                    (
                        "money",
                        php_array![RUNTIME, "money"].into(),
                        PhpArray::new(),
                    ),
                    (
                        "loud",
                        php_array![EXTENSION, "loud"].into(),
                        PhpArray::new(),
                    ),
                    ("louder", "ShopExtension::loud".into(), PhpArray::new()),
                    (
                        "initials",
                        php_array!["Names", "initials"].into(),
                        PhpArray::new(),
                    ),
                    (
                        "more_initials",
                        "MoreNames::initials".into(),
                        PhpArray::new(),
                    ),
                ],
            ),
            "getTests" => {
                let cheap = Closure::new(|arguments| {
                    (to_int(&arguments[0]) < to_int(&argument(arguments, 1, 10))).into()
                });
                let cheap = Value::new_object(cheap.with_reflection(cheap_info()));
                made(CallableKind::Test, &[("cheap", cheap, PhpArray::new())])
            }
            "price" => {
                let x = arguments[0].as_array()?.get(&"x".into()).map(text);
                let currency = text(&argument(arguments, 2, "EUR"));
                format!("<b>{} {currency}</b>{}", given(1), x.unwrap_or_default())
                    .as_str()
                    .into()
            }
            "tax" => format!("{}:{}", given(0), text(&argument(arguments, 1, 1)))
                .as_str()
                .into(),
            "state" => {
                let end = text(&argument(arguments, 2, Value::Null));
                format!("{}{}{end}", given(0), arguments[1].is_truthy())
                    .as_str()
                    .into()
            }
            "sum" => arguments.iter().map(to_int).sum::<i64>().into(),
            "broken" => return Some(Err(Thrown::new("RangeException", "No price", 0))),
            "loud" => {
                let end = text(&argument(arguments, 1, "!"));
                format!("{}{end}", given(0).to_ascii_uppercase())
                    .as_str()
                    .into()
            }
            _ => return None,
        };
        Some(Ok(answer))
    }
}

/// An environment with the extension and its runtime.
#[fixture]
fn twig() -> Arc<EnvironmentObject> {
    declare_classes();
    let loader = Value::new_object(ArrayLoaderObject::new(&[]));
    let twig = EnvironmentObject::new(loader, PhpArray::new());
    let runtimes = Runtimes(Value::new_object(ShopRuntime::default()));
    let runtimes = ContainerRuntimeLoader::value(Value::new_object(runtimes));
    for (method, service) in [
        ("addExtension", Value::new_object(ShopExtension)),
        ("addRuntimeLoader", runtimes),
    ] {
        twig.call_method(method, &[service]).unwrap().unwrap();
    }
    twig
}

/// The message without the hash in the name of a template made from a
/// string.
fn without_hash(message: &str) -> String {
    match message.split_once(" (string template ") {
        Some((before, after)) => {
            let after = after.split_once(')').map_or("", |(_, after)| after);
            format!("{before}{after}")
        }
        None => message.to_owned(),
    }
}

/// What the recorder writes for a template.
fn rendered(twig: &EnvironmentObject, template: &str) -> Json {
    let context = php_array!["x" => "<i>"];
    let output = twig.with_environment(|twig| {
        twig.create_template(template.as_bytes(), Some(b"page"))?
            .render(twig, context)
    });
    match output {
        Ok(output) => json!({"output": String::from_utf8(output).unwrap()}),
        Err(error) => json!({
            "class": error.class(),
            "message": without_hash(&String::from_utf8_lossy(error.message())),
            "previous": error.previous().map(::twig::Error::class),
        }),
    }
}

#[rstest]
#[case::context("a_method_with_the_context")]
#[case::environment("a_closure_with_the_environment")]
#[case::named("a_closure_with_a_named_argument")]
#[case::dynamic("a_dynamic_name")]
#[case::charset("the_charset_and_the_sandbox")]
#[case::variadic("a_php_variadic")]
#[case::runtime("a_runtime")]
#[case::static_method("a_static_method")]
#[case::other_static_method("a_static_method_of_another_class")]
#[case::twig_test("a_test")]
#[case::arrow("in_an_arrow_function")]
#[case::exception("an_exception")]
#[case::no_runtime("no_runtime")]
#[case::unknown("an_unknown_argument")]
#[case::missing("a_missing_argument")]
fn a_template_calls_the_extension_as_in_php(twig: Arc<EnvironmentObject>, #[case] name: &str) {
    let cases: Json = serde_json::from_str(include_str!("data/php_extension.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let mut case = cases.find(|case| case["name"] == name).cloned().unwrap();
    let template = case["template"].as_str().unwrap().to_owned();
    let recorded = case.as_object_mut().unwrap();
    recorded.retain(|key, _| key != "name" && key != "template");

    assert_eq!(rendered(&twig, &template), case);
}
