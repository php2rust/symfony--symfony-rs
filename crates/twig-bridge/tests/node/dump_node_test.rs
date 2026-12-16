//! Port of Tests/Node/DumpNodeTest.php. Templates compile to Rust, so the
//! tests check the Rust statement a `DumpNode` compiles to: in debug
//! mode, `VarDumper::dump()` of the context without its templates, of
//! the one value, or of the array of the values keyed by name.
//! `testIndented` is n/a: the Rust compiler has no start indentation
//! (`$compiler->compile($node, 1)`).
//!
//! Upstream: symfony/twig-bridge Tests/Node/DumpNodeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use symfony_twig_bridge::extension::DumpExtension;
use symfony_twig_bridge::extension::dump_extension::definition::dump_node;
use symfony_var_dumper::VarCloner;
use twig::compiler::Compiler;
use twig::node::expression::context_variable;
use twig::node::statement::{body, macros, module};
use twig::{Environment, Node, Source};

/// The Rust code of a module whose body is `node`, from `if
/// env.is_debug() {` to its end, without the indentation of the method.
fn compile(node: Node) -> String {
    let env = Environment::new(vec![Rc::new(DumpExtension::new(
        Box::new(VarCloner::default()),
        None,
    ))])
    .unwrap();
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
    let code = Compiler::new(&env).compile(&module).unwrap();
    let start = code
        .find("if env.is_debug() {")
        .unwrap_or_else(|| panic!("{code}"));
    let indent = code[..start].len() - code[..start].trim_end_matches(' ').len();
    let end = code[start..]
        .find(&format!("\n{}}}\n", " ".repeat(indent)))
        .unwrap_or_else(|| panic!("{code}"));
    let mut block = String::new();
    for line in code[start - indent..start + end + indent + 3].lines() {
        block.push_str(&line[indent..]);
        block.push('\n');
    }
    block
}

/// `\Symfony\Component\VarDumper\VarDumper::dump(...)` in compiled
/// templates.
const DUMP: &str = "::symfony_twig_bridge::extension::dump_extension::dump_";

#[test]
fn testNoVar() {
    let node = dump_node(None, 7);

    // `// line 7` and the dump of the context without its templates
    let expected = format!(
        "if env.is_debug() {{\n    __line = rt::line(7);\n    {DUMP}context(&context)?;\n}}\n"
    );

    assert_eq!(expected, compile(node));
}

#[test]
fn testOneVar() {
    let vars = Node::list(vec![context_variable(b"foo", 7)], 0);

    let node = dump_node(Some(vars), 7);

    // `%foo%` is `($context["foo"] ?? null)`: `rt::get(&context, b"foo")`
    let expected = format!(
        "if env.is_debug() {{\n    __line = rt::line(7);\n    {DUMP}value(&rt::get(&context, b\"foo\"))?;\n}}\n"
    );

    assert_eq!(expected, compile(node));
}

#[test]
fn testMultiVars() {
    let vars = Node::list(
        vec![context_variable(b"foo", 7), context_variable(b"bar", 7)],
        0,
    );
    let node = dump_node(Some(vars), 7);

    let expected = format!(
        concat!(
            "if env.is_debug() {{\n",
            "    __line = rt::line(7);\n",
            "    {}value(&rt::ArrayBuilder::new()",
            ".key(&rt::s(b\"foo\"), rt::get(&context, b\"foo\"))?",
            ".key(&rt::s(b\"bar\"), rt::get(&context, b\"bar\"))?",
            ".done())?;\n",
            "}}\n"
        ),
        DUMP
    );

    assert_eq!(expected, compile(node));
}
