//! Node/GetAttrNodeTest.php at symfony/expression-language v8.1.15. Names
//! and assertions are PHPUnit's. The test's `Obj` class (property `foo`,
//! method `foo()`) is a `MethodObject`.
//!
//! Upstream: symfony/expression-language Tests/Node/GetAttrNodeTest.php

use std::sync::Arc;

use common::{assert_compile, assert_dump, assert_evaluate, c, message, no_functions};
use php_value::object::{ArrayObject, Closure};
use php_value::{PhpArray, Thrown, Value, php_array};
use symfony_expression_language::node::get_attr_node::convert_to_array_access;
use symfony_expression_language::node::{
    ArrayNode, ConstantNode, GetAttrNode, GetAttrType, NameNode, Node,
};
use symfony_expression_language::{Class, Functions, MethodObject};

use crate::common;

fn obj() -> Value {
    MethodObject::new("Obj")
        .property("foo", "bar")
        .method("foo", |_| Ok(Value::from("baz")))
        .into_value()
}

fn get_array_node() -> ArrayNode {
    let mut array = ArrayNode::new();
    array.add_element(c("a"), Some(c("b")));
    array.add_element(c("b"), None);
    array
}

fn name(n: &str) -> Node {
    Node::Name(NameNode::new(n))
}

fn attr(node: Node, attribute: Node, arguments: ArrayNode, kind: GetAttrType) -> Node {
    Node::GetAttr(GetAttrNode::new(node, attribute, arguments, kind))
}

fn attr_null_safe(node: Node, attribute: Node, kind: GetAttrType) -> Node {
    Node::GetAttr(GetAttrNode::with_null_safe(
        node,
        attribute,
        ArrayNode::arguments(),
        kind,
        true,
    ))
}

#[test]
fn testEvaluate() {
    let foo_array = || php_array!["foo" => php_array!["b" => "a", 0 => "b"]];
    let cases: Vec<(Value, Node, PhpArray)> = vec![
        (
            "b".into(),
            attr(name("foo"), c(0), get_array_node(), GetAttrType::Array),
            foo_array(),
        ),
        (
            "a".into(),
            attr(name("foo"), c("b"), get_array_node(), GetAttrType::Array),
            foo_array(),
        ),
        (
            "bar".into(),
            attr(
                name("foo"),
                c("foo"),
                get_array_node(),
                GetAttrType::Property,
            ),
            php_array!["foo" => obj()],
        ),
        (
            "baz".into(),
            attr(name("foo"), c("foo"), get_array_node(), GetAttrType::Method),
            php_array!["foo" => obj()],
        ),
        (
            "a".into(),
            attr(
                name("foo"),
                name("index"),
                get_array_node(),
                GetAttrType::Array,
            ),
            php_array!["foo" => php_array!["b" => "a", 0 => "b"], "index" => "b"],
        ),
        (
            Value::Null,
            attr_null_safe(name("foo"), c(0), GetAttrType::Array),
            php_array!["foo" => Value::Null],
        ),
        // null-safe array access against an \ArrayAccess receiver: helper returns it as-is.
        (
            "v".into(),
            attr_null_safe(name("foo"), c("k"), GetAttrType::Array),
            php_array!["foo" => Value::Object(Arc::new(ArrayObject::new(php_array!["k" => "v"])))],
        ),
        // nested null-safe array access on a present 2D structure.
        (
            "x".into(),
            attr_null_safe(
                attr_null_safe(name("foo"), c(0), GetAttrType::Array),
                c(1),
                GetAttrType::Array,
            ),
            php_array!["foo" => php_array![0 => php_array![0 => "a", 1 => "x"]]],
        ),
    ];
    for (expected, node, variables) in cases {
        assert_evaluate(expected, &node, &variables, &no_functions());
    }
}

#[test]
fn testEvaluateNullSafeArrayOnNonArrayThrows() {
    let node = attr_null_safe(name("foo"), c(0), GetAttrType::Array);
    let error = node
        .evaluate(&Functions::new(), &php_array!["foo" => 42])
        .unwrap_err();
    assert_eq!(error.class(), &Class::RuntimeException);
    assert!(message(&error).contains("Unable to get an item of non-array \"foo\"."));
}

/// A node from before 8.1 has no `is_null_safe` attribute: here a node
/// built without it (`GetAttrNode::new`), which is the same state.
#[test]
fn testUnserializeMissingIsNullSafeDefaultsToFalse() {
    let restored = attr(
        name("foo"),
        c(0),
        ArrayNode::arguments(),
        GetAttrType::Array,
    );
    let Node::GetAttr(get_attr) = &restored else {
        unreachable!()
    };
    assert!(!get_attr.is_null_safe);
    assert_eq!(restored.dump().unwrap(), "foo[0]");
    assert_eq!(
        restored
            .evaluate(
                &Functions::new(),
                &php_array!["foo" => php_array!["b" => "a", 0 => "b"]]
            )
            .unwrap(),
        Value::from("b")
    );
}

#[test]
fn testCompile() {
    let class = "\\Symfony\\Component\\ExpressionLanguage\\Node\\GetAttrNode";
    let nested = format!(
        "{class}::convertToArrayAccess({class}::convertToArrayAccess($foo, \"foo\")?->offsetGet(0), \"foo?.[0]\")?->offsetGet(1)"
    );
    let single = format!("{class}::convertToArrayAccess($foo, \"foo\")?->offsetGet(0)");
    let cases: Vec<(&str, Node)> = vec![
        (
            "$foo[0]",
            attr(name("foo"), c(0), get_array_node(), GetAttrType::Array),
        ),
        (
            "$foo[\"b\"]",
            attr(name("foo"), c("b"), get_array_node(), GetAttrType::Array),
        ),
        (
            "$foo->foo",
            attr(
                name("foo"),
                c("foo"),
                get_array_node(),
                GetAttrType::Property,
            ),
        ),
        (
            "$foo->foo([\"b\" => \"a\", 0 => \"b\"])",
            attr(name("foo"), c("foo"), get_array_node(), GetAttrType::Method),
        ),
        (
            "$foo[$index]",
            attr(
                name("foo"),
                name("index"),
                get_array_node(),
                GetAttrType::Array,
            ),
        ),
        (
            &single,
            attr_null_safe(name("foo"), c(0), GetAttrType::Array),
        ),
        (
            &nested,
            attr_null_safe(
                attr_null_safe(name("foo"), c(0), GetAttrType::Array),
                c(1),
                GetAttrType::Array,
            ),
        ),
    ];
    for (expected, node) in cases {
        assert_compile(expected, &node, &no_functions());
    }
}

#[test]
fn testDump() {
    let cases: Vec<(&str, Node)> = vec![
        (
            "foo[0]",
            attr(name("foo"), c(0), get_array_node(), GetAttrType::Array),
        ),
        (
            "foo[\"b\"]",
            attr(name("foo"), c("b"), get_array_node(), GetAttrType::Array),
        ),
        (
            "foo.foo",
            attr(
                name("foo"),
                name("foo"),
                get_array_node(),
                GetAttrType::Property,
            ),
        ),
        (
            "foo.foo({\"b\": \"a\", 0: \"b\"})",
            attr(
                name("foo"),
                name("foo"),
                get_array_node(),
                GetAttrType::Method,
            ),
        ),
        (
            "foo[index]",
            attr(
                name("foo"),
                name("index"),
                get_array_node(),
                GetAttrType::Array,
            ),
        ),
        (
            "foo?.foo()",
            attr(
                name("foo"),
                Node::Constant(ConstantNode::with("foo", true, true)),
                ArrayNode::arguments(),
                GetAttrType::Method,
            ),
        ),
        (
            "foo?.[0]",
            attr_null_safe(name("foo"), c(0), GetAttrType::Array),
        ),
        (
            "(null)?.foo",
            Node::GetAttr(GetAttrNode::new(
                c(Value::Null),
                ConstantNode::with("foo", true, true),
                ArrayNode::arguments(),
                GetAttrType::Property,
            )),
        ),
        (
            "(\"foo\")[0]",
            attr(c("foo"), c(0), ArrayNode::arguments(), GetAttrType::Array),
        ),
        (
            "[\"a\"][0]",
            attr(
                c(php_array![0 => "a"]),
                c(0),
                ArrayNode::arguments(),
                GetAttrType::Array,
            ),
        ),
    ];
    for (expected, node) in cases {
        assert_dump(expected, &node);
    }
}

/// What compiled code gets before `??`: every value that is not an object
/// is read as `$value[$key] ?? null`, and the result cannot be written.
#[test]
fn convert_to_array_access_before_null_coalescing() {
    let read = |value: Value, key: Value| {
        let Value::Object(items) = convert_to_array_access(&value, b"foo", true).unwrap() else {
            panic!("no object for {value:?}")
        };
        items.offset_get(&key).unwrap().unwrap()
    };
    assert_eq!(read(php_array!["a" => 1].into(), "a".into()), 1.into());
    assert_eq!(read(php_array![].into(), "a".into()), Value::Null);
    assert_eq!(read("foo".into(), 0.into()), "f".into());
    assert_eq!(read(42.into(), 0.into()), Value::Null);
    assert_eq!(
        convert_to_array_access(&Value::Null, b"foo", true).unwrap(),
        Value::Null
    );
    let object = php_value::object::StdClass::object(php_array![]);
    let error = convert_to_array_access(&object, b"foo", true).unwrap_err();
    assert_eq!(
        message(&error),
        "Unable to get an item of non-array \"foo\"."
    );
    let Value::Object(items) = convert_to_array_access(&42.into(), b"foo", true).unwrap() else {
        unreachable!()
    };
    let error = items.offset_unset(&0.into()).unwrap().unwrap_err();
    assert_eq!(error.class, "BadMethodCallException");
}

/// Not an upstream test: what a closure called with `__invoke()` throws.
#[test]
fn an_invoked_closure_can_throw() {
    let closure =
        Closure::throwing_object(|_| Err(Thrown::new("DomainException", "from the closure", 0)));
    let node = attr(
        name("foo"),
        c("__invoke"),
        ArrayNode::arguments(),
        GetAttrType::Method,
    );

    let error = node
        .evaluate(&no_functions(), &php_array!["foo" => closure])
        .unwrap_err();

    assert_eq!(
        ("DomainException", "from the closure".to_owned()),
        (error.class().name(), message(&error))
    );
}
