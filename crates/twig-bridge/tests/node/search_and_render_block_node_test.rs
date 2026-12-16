//! Port of Tests/Node/SearchAndRenderBlockNodeTest.php. Templates compile
//! to Rust: a `SearchAndRenderBlockNode` is a call of the runtime's
//! `search_and_render_block()` whose arguments are the view, the block
//! name suffix, the variables, the variables merged at run time, the
//! label expression and whether there is one; the runtime merges what
//! PHP merges in the compiled code. The tests check those arguments for
//! upstream's cases: a constant label goes into the variables array
//! (not when empty or null), an expression label is evaluated at run
//! time, and variables that are not an array literal are merged at run
//! time.
//!
//! Upstream: symfony/twig-bridge Tests/Node/SearchAndRenderBlockNodeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use rstest::{fixture, rstest};
use symfony_twig_bridge::extension::FormExtension;
use symfony_twig_bridge::extension::form_extension::definition::search_and_render_block_node;
use twig::compiler::Compiler;
use twig::node::expression::{array, conditional_ternary, constant, context_variable};
use twig::node::statement::{body, macros, module, print};
use twig::{Attr, Environment, Node, Source};

/// `$this->getVariableGetter('form')`: `($context["form"] ?? null)`.
const FORM: &str = "rt::get(&context, b\"form\")";

#[fixture]
fn environment() -> Environment {
    Environment::new(vec![Rc::new(FormExtension::new(None))]).unwrap()
}

/// The arguments of the `search_and_render_block()` call that `{{ node
/// }}` compiles to.
fn compile(environment: &Environment, node: Node) -> Vec<String> {
    let module = module(
        body(vec![print(node, 0)], 0),
        None,
        Node::empty(0),
        macros(Vec::new()).unwrap(),
        Node::empty(0),
        Node::empty(0),
        &Arc::new(Source::new("", "index")),
    )
    .unwrap();
    let code = Compiler::new(environment).compile(&module).unwrap();
    let call = "::symfony_twig_bridge::extension::form_extension::search_and_render_block(";
    let end = code.find(call).unwrap_or_else(|| panic!("{code}"));
    let start = code[..end].rfind("let mut __a").unwrap();
    code[start..end]
        .split("__a.push(")
        .skip(1)
        .map(|push| {
            let push = push.trim_end();
            push.strip_suffix(");").unwrap_or(push).to_owned()
        })
        .collect()
}

/// The pushed arguments: the view, the suffix, the variables, the
/// variables merged at run time, the label and whether it is an
/// expression.
fn arguments(
    suffix: &str,
    variables: &str,
    runtime_variables: &str,
    label: &str,
    expression: bool,
) -> Vec<String> {
    vec![
        FORM.to_owned(),
        format!("rt::s(b\"{suffix}\")"),
        variables.to_owned(),
        runtime_variables.to_owned(),
        label.to_owned(),
        format!("rt::Value::Bool({expression})"),
    ]
}

/// `new ArrayExpression([...], 0)` of key and value constants.
fn hash(pairs: &[(&str, &str)]) -> Node {
    let mut elements = Vec::new();
    for (key, value) in pairs {
        elements.push(constant(Attr::str(*key), 0));
        elements.push(constant(Attr::str(*value), 0));
    }
    array(elements, 0)
}

/// `new ConditionalTernary(true, null, null, 0)`.
fn null_ternary() -> Node {
    conditional_ternary(
        // if
        constant(true, 0),
        // then
        constant(Attr::Null, 0),
        // else
        constant(Attr::Null, 0),
        0,
    )
}

#[rstest]
fn testCompileWidget(environment: Environment) {
    let arguments_node = Node::list(vec![context_variable(b"form", 0)], 0);

    let node = search_and_render_block_node("form_widget", &arguments_node, 0);

    assert_eq!(
        arguments(
            "widget",
            "rt::Value::Null",
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

/// The compiled `['foo' => 'bar']` (and further pairs).
fn compiled_hash(pairs: &[(&str, &str)]) -> String {
    let mut code = "rt::ArrayBuilder::new()".to_owned();
    for (key, value) in pairs {
        write!(code, ".key(&rt::s(b\"{key}\"), rt::s(b\"{value}\"))?").unwrap();
    }
    code.push_str(".done()");
    code
}

/// The compiled `(true) ? (null) : (null)`.
const COMPILED_NULL_TERNARY: &str =
    "(if rt::truthy(&rt::Value::Bool(true)) { rt::Value::Null } else { rt::Value::Null })";

#[rstest]
fn testCompileWidgetWithVariables(environment: Environment) {
    let arguments_node = Node::list(
        vec![context_variable(b"form", 0), hash(&[("foo", "bar")])],
        0,
    );

    let node = search_and_render_block_node("form_widget", &arguments_node, 0);

    assert_eq!(
        arguments(
            "widget",
            &compiled_hash(&[("foo", "bar")]),
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithLabel(environment: Environment) {
    let arguments_node = Node::list(
        vec![
            context_variable(b"form", 0),
            constant(Attr::str("my label"), 0),
        ],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    assert_eq!(
        arguments(
            "label",
            &compiled_hash(&[("label", "my label")]),
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithNullLabel(environment: Environment) {
    let arguments_node = Node::list(
        vec![context_variable(b"form", 0), constant(Attr::Null, 0)],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    // "label" => null must not be included in the output!
    // Otherwise the default label is overwritten with null.
    assert_eq!(
        arguments(
            "label",
            "rt::Value::Null",
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithEmptyStringLabel(environment: Environment) {
    let arguments_node = Node::list(
        vec![context_variable(b"form", 0), constant(Attr::str(""), 0)],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    // "label" => null must not be included in the output!
    // Otherwise the default label is overwritten with null.
    assert_eq!(
        arguments(
            "label",
            "rt::Value::Null",
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithDefaultLabel(environment: Environment) {
    let arguments_node = Node::list(vec![context_variable(b"form", 0)], 0);

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    assert_eq!(
        arguments(
            "label",
            "rt::Value::Null",
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithAttributes(environment: Environment) {
    let arguments_node = Node::list(
        vec![
            context_variable(b"form", 0),
            constant(Attr::Null, 0),
            hash(&[("foo", "bar")]),
        ],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    // "label" => null must not be included in the output!
    // Otherwise the default label is overwritten with null.
    // https://github.com/symfony/symfony/issues/5029
    assert_eq!(
        arguments(
            "label",
            &compiled_hash(&[("foo", "bar")]),
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithLabelAndAttributes(environment: Environment) {
    let arguments_node = Node::list(
        vec![
            context_variable(b"form", 0),
            constant(Attr::str("value in argument"), 0),
            hash(&[("foo", "bar"), ("label", "value in attributes")]),
        ],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    assert_eq!(
        arguments(
            "label",
            &compiled_hash(&[("foo", "bar"), ("label", "value in argument")]),
            "rt::Value::Null",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithLabelAndAttributesInVariable(environment: Environment) {
    let arguments_node = Node::list(
        vec![
            context_variable(b"form", 0),
            constant(Attr::str("value in argument"), 0),
            context_variable(b"attributes", 0),
        ],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    assert_eq!(
        arguments(
            "label",
            &compiled_hash(&[("label", "value in argument")]),
            "rt::get(&context, b\"attributes\")",
            "rt::Value::Null",
            false
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithLabelThatEvaluatesToNull(environment: Environment) {
    let arguments_node = Node::list(vec![context_variable(b"form", 0), null_ternary()], 0);

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    // "label" => null must not be included in the output!
    // Otherwise the default label is overwritten with null.
    // https://github.com/symfony/symfony/issues/5029
    assert_eq!(
        arguments(
            "label",
            "rt::Value::Null",
            "rt::Value::Null",
            COMPILED_NULL_TERNARY,
            true
        ),
        compile(&environment, node)
    );
}

#[rstest]
fn testCompileLabelWithLabelThatEvaluatesToNullAndAttributes(environment: Environment) {
    let arguments_node = Node::list(
        vec![
            context_variable(b"form", 0),
            null_ternary(),
            hash(&[("foo", "bar"), ("label", "value in attributes")]),
        ],
        0,
    );

    let node = search_and_render_block_node("form_label", &arguments_node, 0);

    // "label" => null must not be included in the output!
    // Otherwise the default label is overwritten with null.
    // https://github.com/symfony/symfony/issues/5029
    assert_eq!(
        arguments(
            "label",
            &compiled_hash(&[("foo", "bar"), ("label", "value in attributes")]),
            "rt::Value::Null",
            COMPILED_NULL_TERNARY,
            true
        ),
        compile(&environment, node)
    );
}
