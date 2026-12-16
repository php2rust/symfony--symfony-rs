//! Port of Tests/Node/TransNodeTest.php. Templates compile to Rust, so
//! `testCompileStrict` checks the Rust statement a `TransNode` compiles
//! to in a strict environment: the message with `%%` unescaped, the
//! `%var%` placeholder read without the strict check, the `with`
//! variable read with it, and the `messages` domain.
//!
//! Upstream: symfony/twig-bridge Tests/Node/TransNodeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use symfony_twig_bridge::extension::TranslationExtension;
use symfony_twig_bridge::extension::translation_extension::definition::trans_node;
use twig::compiler::Compiler;
use twig::extension::Extension;
use twig::node::expression::context_variable;
use twig::node::statement::{body, macros, module, text};
use twig::{Environment, EnvironmentOptions, Node, Source};

/// The Rust code of a module whose body is `node`.
fn compile(env: &Environment, node: Node) -> String {
    let module = module(
        body(vec![node], 0),
        None,
        Node::empty(0),
        macros(Vec::new()).unwrap(),
        Node::empty(0),
        Node::empty(0),
        &Arc::new(Source::new("", "index")),
    )
    .unwrap();
    Compiler::new(env).compile(&module).unwrap()
}

#[test]
fn testCompileStrict() {
    let body = text(b"trans %var%", 0);
    let vars = context_variable(b"foo", 0);
    let node = trans_node(body, None, None, Some(vars), None, 0);

    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(TranslationExtension::new(None))];
    let env = Environment::with_options(
        extensions,
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();

    let code = compile(&env, node);
    let start = code
        .find("::symfony_twig_bridge::extension::translation_extension::trans_node(")
        .unwrap_or_else(|| panic!("{code}"));
    let statement = &code[start..];
    let statement = &statement[..statement.find(";\n").unwrap()];
    assert_eq!(
        statement,
        concat!(
            "::symfony_twig_bridge::extension::translation_extension::trans_node(env, out, ",
            "rt::s(b\"trans %var%\"), ",
            "rt::ArrayBuilder::new().key(&rt::s(b\"%var%\"), rt::get(&context, b\"var\"))?.done(), ",
            "Some(rt::get_strict(&context, b\"foo\", 0, this)?), ",
            "rt::s(b\"messages\"), rt::Value::Null, rt::Value::Null)?"
        )
    );
}
