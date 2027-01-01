//! `default_value()` takes the Rust values that a configuration gives.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_config::definition::DefaultValue;
use php2rs_rustfony_config::definition::builder::VariableNodeDefinition;
use rstest::rstest;

#[rstest]
#[case::text("text", Value::from("text"))]
#[case::string(String::from("text"), Value::from("text"))]
#[case::integer(64_i64, Value::from(64_i64))]
#[case::float(1.5, Value::from(1.5))]
#[case::boolean(true, Value::from(true))]
#[case::array(PhpArray::new(), Value::from(PhpArray::new()))]
fn a_rust_value_is_the_default(#[case] default: impl Into<DefaultValue>, #[case] expected: Value) {
    let definition = VariableNodeDefinition::<()>::new("node");
    definition.default_value(default).unwrap();

    let node = definition.get_node(true).unwrap();
    assert_eq!(node.get_default_value().unwrap(), expected);
}
