//! The `parameter_bag` service, called by the names of its methods, as PHP
//! code does. The results are those of PHP 8.5 with Symfony 8.2.2.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use php2rs_rustfony_dependency_injection::{Container, ContainerBuilder, ParameterBag};
use rstest::{fixture, rstest};

#[fixture]
fn bag() -> Arc<ContainerBagObject> {
    let parameters = php_array![
        "foo" => "value",
        "n" => 5,
        "list" => php_array!["a" => 1],
        "nested" => "<%foo%>",
        "loop" => "%loop%",
        "percent" => "100%"
    ];
    let parameters = ParameterBag::frozen(parameters, Vec::new(), Vec::new());
    ContainerBagObject::new(Container::new(Some(parameters)))
}

#[rstest]
#[case::parameter("resolveValue", "%foo%", "value")]
#[case::parameters_in_a_text("resolveValue", "a %foo% b %n%", "a value b 5")]
#[case::array("resolveValue", php_array!["%foo%" => "%list%", 3 => true], php_array!["value" => php_array!["a" => 1], 3 => true])]
#[case::nested("resolveValue", "%nested%", "<value>")]
#[case::escaped("resolveValue", "100%% of %foo%", "100%% of value")]
#[case::percent_sign("resolveValue", "%percent%", "100%")]
#[case::resolve_string("resolveString", "%n%", 5)]
#[case::escape("escapeValue", php_array![0 => "50%", "a" => "%foo%"], php_array![0 => "50%%", "a" => "%%foo%%"])]
#[case::unescape("unescapeValue", "50%% %foo%", "50% %foo%")]
#[case::is_resolved("isResolved", Value::Null, false)]
#[case::has("has", "foo", true)]
fn a_method_by_name(
    bag: Arc<ContainerBagObject>,
    #[case] method: &str,
    #[case] argument: impl Into<Value>,
    #[case] expected: impl Into<Value>,
) {
    let result = bag.call_method(method, &[argument.into()]);
    let result = result.expect("a method").expect("a value");
    assert!(result.identical(&expected.into()), "{result:?}");
}

#[rstest]
#[case::circular(
    "resolveValue",
    "%loop%",
    "ParameterCircularReferenceException",
    "Circular reference detected for parameter \"loop\" (\"loop\" > \"loop\")."
)]
#[case::missing(
    "resolveValue",
    "%missing%",
    "ParameterNotFoundException",
    "You have requested a non-existent parameter \"missing\"."
)]
#[case::array_in_a_text(
    "resolveValue",
    "x%list%",
    "RuntimeException",
    "A string value must be composed of strings and/or numbers, but found parameter \"list\" of type \"array\" inside string value \"x%list%\"."
)]
#[case::clear(
    "clear",
    "",
    "LogicException",
    "Impossible to call clear() on a frozen ParameterBag."
)]
#[case::set(
    "set",
    "a",
    "LogicException",
    "Impossible to call set() on a frozen ParameterBag."
)]
fn a_method_that_throws(
    bag: Arc<ContainerBagObject>,
    #[case] method: &str,
    #[case] argument: &str,
    #[case] class: &str,
    #[case] message: &str,
) {
    let result = bag.call_method(method, &[argument.into()]);
    let thrown = result.expect("a method").expect_err("an exception");
    let class = format!("Symfony\\Component\\DependencyInjection\\Exception\\{class}");
    assert_eq!(
        (thrown.class, thrown.message.to_string_lossy().into_owned()),
        (class, message.to_owned())
    );
}

#[rstest]
fn an_unknown_method(bag: Arc<ContainerBagObject>) {
    assert!(bag.call_method("getNothing", &[]).is_none());
}

#[rstest]
fn all_gives_the_parameters_of_a_compiled_builder() {
    let mut builder = ContainerBuilder::new();
    builder.set_parameter("foo", "value").expect("a parameter");
    builder.compile(false).expect("a container");
    let bag = ContainerBagObject::new(Arc::new(std::sync::Mutex::new(builder)));
    let all = bag
        .call_method("all", &[])
        .expect("a method")
        .expect("a value");
    assert!(
        all.identical(&php_array!["foo" => "value"].into()),
        "{all:?}"
    );
}
