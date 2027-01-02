//! The resolver as a PHP object, checked against `tests/data/object.json`,
//! recorded by `oracle/recorders/options_resolver_object.php`
//! (`scripts/record.sh options-resolver`). Each case here makes the same
//! calls as the recorder's case of the same name.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::reflection::{MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array, request_objects};
use php2rs_rustfony_options_resolver::OptionsResolver;
use php2rs_rustfony_options_resolver::object::{lazy_default, resolver_value};
use rstest::rstest;

type Case = Result<Value, Thrown>;

/// `$object->$method(...$arguments)`, in a chain.
trait Calls: Sized {
    fn call(self, method: &str, arguments: &[Value]) -> Case;
}

impl Calls for Value {
    fn call(self, method: &str, arguments: &[Value]) -> Case {
        self.as_object()
            .unwrap()
            .call_method(method, arguments)
            .unwrap()
    }
}

impl Calls for Case {
    fn call(self, method: &str, arguments: &[Value]) -> Case {
        self?.call(method, arguments)
    }
}

fn resolver() -> Value {
    resolver_value(&OptionsResolver::new())
}

/// `$options[$name]`.
fn option(options: &Value, name: &str) -> Case {
    options
        .as_object()
        .unwrap()
        .offset_get(&name.into())
        .unwrap()
}

fn int(value: &Value) -> i64 {
    value.to_php_string().unwrap().to_string().parse().unwrap()
}

fn list<const N: usize>(values: [&str; N]) -> Value {
    PhpArray::list(values.map(Value::from)).into()
}

fn the_setters_give_the_same_object() -> Case {
    let resolver = resolver();
    let last = resolver
        .clone()
        .call("setDefault", &["a".into(), 1.into()])
        .call("setRequired", &["b".into()])
        .call("setDefined", &[list(["c", "d"])])
        .call("setAllowedTypes", &["a".into(), list(["null", "int"])])
        .call("setInfo", &["a".into(), "text".into()])?;
    Ok(resolver.identical(&last).into())
}

fn a_lazy_default_reads_another_option() -> Case {
    let lazy = Closure::throwing(|args| Ok((int(&option(&args[0], "a")?) * 10).into()));
    resolver()
        .call(
            "setDefaults",
            &[php_array!["a" => 2, "b" => lazy_default(lazy, false)].into()],
        )
        .call("resolve", &[php_array!["a" => 4].into()])
}

fn a_lazy_default_gets_the_previous_value() -> Case {
    let lazy = Closure::new(|args| format!("{}y", args[1].to_php_string().unwrap()).into());
    resolver()
        .call("setDefault", &["a".into(), "x".into()])
        .call("setDefault", &["a".into(), lazy_default(lazy, true)])
        .call("resolve", &[])
}

/// A closure that declares its parameters.
fn declared(
    types: &[Option<&str>],
    body: impl Fn(&[Value]) -> Case + Send + Sync + 'static,
) -> Value {
    let function = types
        .iter()
        .fold(MethodInfo::new("{closure}"), |function, ty| {
            let parameter = ParameterInfo::new("o");
            function.parameter(match ty {
                Some(ty) => parameter.typed(ty),
                None => parameter,
            })
        });
    Value::new_object(Closure::throwing(body).with_reflection(function))
}

const OPTIONS: &str = r"Symfony\Component\OptionsResolver\Options";

fn with_declared(ty: &str, given: &[Value]) -> Case {
    let lazy = declared(&[Some(ty)], |args| {
        Ok((int(&option(&args[0], "a")?) * 10).into())
    });
    resolver()
        .call("setDefaults", &[php_array!["a" => 2, "b" => lazy].into()])
        .call("resolve", given)
}

fn a_declared_closure_gets_the_previous_value() -> Case {
    let lazy = declared(&[Some(OPTIONS), None], |args| {
        Ok(format!("{}y", args[1].to_php_string().unwrap()).into())
    });
    resolver()
        .call("setDefault", &["a".into(), "x".into()])
        .call("setDefault", &["a".into(), lazy])
        .call("resolve", &[])
}

/// Whether the option is the closure itself.
fn stays_a_closure(ty: Option<&str>) -> Case {
    let closure = declared(&[ty], |_| Ok(1.into()));
    let options = resolver()
        .call("setDefault", &["a".into(), closure])
        .call("resolve", &[])?;
    let value = options.as_array().unwrap().get(&"a".into()).cloned();
    Ok(value
        .unwrap()
        .as_object()
        .is_some_and(|object| object.class() == Closure::CLASS)
        .into())
}

fn a_closure_checks_the_value() -> Case {
    let check = Closure::object(|args| (int(&args[0]) > 1).into());
    resolver()
        .call("setDefault", &["a".into(), 2.into()])
        .call("setAllowedValues", &["a".into(), check])
        .call("resolve", &[php_array!["a" => 1].into()])
}

fn values_and_closures_are_allowed() -> Case {
    let check = Closure::object(|args| args[0].identical(&3.into()).into());
    resolver()
        .call("setDefined", &["a".into()])
        .call(
            "setAllowedValues",
            &["a".into(), PhpArray::list(["x".into(), check]).into()],
        )
        .call("resolve", &[php_array!["a" => 3].into()])
}

fn a_normalizer_gets_options_and_value() -> Case {
    let normalizer = Closure::throwing_object(|args| {
        let count = args[0].as_object().unwrap().php_count().unwrap()?;
        Ok((int(&args[1]) + int(&option(&args[0], "b")?) + count).into())
    });
    resolver()
        .call("setDefaults", &[php_array!["a" => 1, "b" => 5].into()])
        .call("setNormalizer", &["a".into(), normalizer])
        .call("resolve", &[])
}

fn throwing_normalizer() -> Case {
    let normalizer =
        Closure::throwing_object(|_| Err(Thrown::new("DomainException", "from the closure", 7)));
    resolver()
        .call("setDefault", &["a".into(), 1.into()])
        .call("setNormalizer", &["a".into(), normalizer])
        .call("resolve", &[])
}

fn nested_options() -> Case {
    let nested = Closure::throwing_object(|args| {
        let value = format!("{}/child", option(&args[1], "p")?.to_php_string().unwrap());
        args[0]
            .clone()
            .call("setDefault", &["q".into(), value.into()])
    });
    resolver()
        .call("setDefault", &["p".into(), "parent".into()])
        .call("setOptions", &["n".into(), nested])
        .call("resolve", &[])
}

fn the_configurator() -> Case {
    let resolver = resolver();
    resolver
        .clone()
        .call("define", &["a".into()])
        .call("default", &["5".into()])
        .call("allowedTypes", &["string".into(), "int".into()])
        .call("allowedValues", &["5".into(), 6.into()])
        .call("normalize", &[Closure::object(|args| int(&args[1]).into())])
        .call("info", &["text".into()])
        .call("define", &["b".into()])
        .call("required", &[])
        .call("default", &[true.into()])?;
    Ok(PhpArray::list([
        resolver.clone().call("resolve", &[])?,
        resolver.clone().call("getInfo", &["a".into()])?,
        resolver.call("isRequired", &["b".into()])?,
    ])
    .into())
}

fn the_lists_of_names() -> Case {
    let resolver = resolver()
        .call("setRequired", &[list(["a", "b"])])
        .call("setDefault", &["b".into(), 1.into()])
        .call("setDefined", &["c".into()])?;
    let results: Result<Vec<Value>, Thrown> = [
        ("getRequiredOptions", ""),
        ("getMissingOptions", ""),
        ("getDefinedOptions", ""),
        ("hasDefault", "b"),
        ("isRequired", "c"),
        ("isDefined", "c"),
        ("getInfo", "a"),
    ]
    .into_iter()
    .map(|(method, name)| resolver.clone().call(method, &[name.into()]))
    .collect();
    Ok(PhpArray::list(results?).into())
}

fn a_missing_option() -> Case {
    resolver()
        .call("setRequired", &["a".into()])
        .call("resolve", &[PhpArray::new().into()])
}

fn an_undefined_option() -> Case {
    resolver()
        .call("setDefault", &["a".into(), 1.into()])
        .call("resolve", &[php_array!["b" => 1].into()])
}

fn access_outside_of_resolve() -> Case {
    option(
        &resolver().call("setDefault", &["a".into(), 1.into()])?,
        "a",
    )
}

fn recorded(name: &str) -> Outcome {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("data/object.json")).unwrap();
    let case = cases.iter().find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

#[rstest]
#[case::the_setters_give_the_same_object(
    "the_setters_give_the_same_object",
    the_setters_give_the_same_object()
)]
#[case::a_lazy_default_reads_another_option(
    "a_lazy_default_reads_another_option",
    a_lazy_default_reads_another_option()
)]
#[case::a_lazy_default_gets_the_previous_value(
    "a_lazy_default_gets_the_previous_value",
    a_lazy_default_gets_the_previous_value()
)]
#[case::a_declared_closure_is_lazy(
    "a_declared_closure_is_lazy",
    with_declared(OPTIONS, &[php_array!["a" => 4].into()])
)]
#[case::a_declared_closure_with_a_nullable_type_is_lazy(
    "a_declared_closure_with_a_nullable_type_is_lazy",
    with_declared(&format!("?{OPTIONS}"), &[])
)]
#[case::a_declared_closure_gets_the_previous_value(
    "a_declared_closure_gets_the_previous_value",
    a_declared_closure_gets_the_previous_value()
)]
#[case::a_declared_closure_of_a_union_is_a_value(
    "a_declared_closure_of_a_union_is_a_value",
    stays_a_closure(Some(&format!("{OPTIONS}|array")))
)]
#[case::a_declared_closure_without_a_type_is_a_value(
    "a_declared_closure_without_a_type_is_a_value",
    stays_a_closure(None)
)]
#[case::a_closure_checks_the_value("a_closure_checks_the_value", a_closure_checks_the_value())]
#[case::values_and_closures_are_allowed(
    "values_and_closures_are_allowed",
    values_and_closures_are_allowed()
)]
#[case::a_normalizer_gets_options_and_value(
    "a_normalizer_gets_options_and_value",
    a_normalizer_gets_options_and_value()
)]
#[case::the_exception_of_a_closure_is_kept(
    "the_exception_of_a_closure_is_kept",
    throwing_normalizer()
)]
#[case::nested_options("nested_options", nested_options())]
#[case::the_configurator("the_configurator", the_configurator())]
#[case::the_lists_of_names("the_lists_of_names", the_lists_of_names())]
#[case::a_missing_option("a_missing_option", a_missing_option())]
#[case::an_undefined_option("an_undefined_option", an_undefined_option())]
#[case::access_outside_of_resolve("access_outside_of_resolve", access_outside_of_resolve())]
fn the_object_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}

#[test]
fn the_exception_of_a_closure_keeps_its_code() {
    assert_eq!(throwing_normalizer().unwrap_err().code, 7);
}

/// A closure among the options that holds `$options`: the two refer to each
/// other, and PHP frees them at the end of the request.
#[test]
fn a_closure_that_holds_its_options_is_freed_with_the_request() {
    let held = Arc::new(());
    let inner = Arc::clone(&held);
    request_objects::start();
    let lazy = Closure::new(move |args| {
        let (options, held) = (args[0].clone(), Arc::clone(&inner));
        Value::new_object(Closure::new(move |_| {
            let _ = &held;
            options.clone()
        }))
    });
    let options = [("entry_options", lazy_default(lazy, false))];
    resolver()
        .call("setDefaults", &[PhpArray::from_iter(options).into()])
        .call("resolve", &[])
        .unwrap();
    let during = Arc::strong_count(&held);
    request_objects::free();
    assert_eq!((during, Arc::strong_count(&held)), (3, 1));
}
