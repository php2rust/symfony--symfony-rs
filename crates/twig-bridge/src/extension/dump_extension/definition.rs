//! The compile-time part of Symfony\Bridge\Twig\Extension\DumpExtension:
//! the `dump` tag (`DumpTokenParser`) and the `DumpNode` it makes, as the
//! Twig compiler sees them.
//!
//! This file uses only `twig`, so a build script that compiles templates
//! uses it too. Compiled templates call the runtime functions of
//! [`super`] (`::symfony_twig_bridge::extension::dump_extension::`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge TokenParser/DumpTokenParser.php Node/DumpNode.php

#![expect(clippy::disallowed_types, reason = "twig shares token parsers (Rc)")]

use std::rc::Rc;

use twig::compiler::{Compiler, byte_lit};
use twig::node::statement::extension_node;
use twig::parser::Parser;
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::{Error, Node};

/// `DumpExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\DumpExtension";

/// `DumpNode::class`.
const DUMP_NODE: &str = "Symfony\\Bridge\\Twig\\Node\\DumpNode";

/// The path of the runtime functions in compiled templates.
const RUNTIME: &str = "::symfony_twig_bridge::extension::dump_extension::";

/// `getTokenParsers()`: the `dump` tag.
#[must_use]
pub fn token_parsers() -> Vec<Rc<dyn TokenParser>> {
    vec![Rc::new(DumpTokenParser)]
}

/// `DumpTokenParser`: `{% dump %}`, `{% dump foo %}` and
/// `{% dump foo, bar %}`.
#[derive(Debug, Clone, Copy)]
pub struct DumpTokenParser;

impl TokenParser for DumpTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let lineno = line_of(token);
        let values = if parser.stream_mut().test(TokenType::BlockEnd) {
            None
        } else {
            Some(parse_multitarget_expression(parser, lineno)?)
        };
        parser.stream_mut().expect(TokenType::BlockEnd)?;

        Ok(dump_node(values, lineno))
    }

    fn tag(&self) -> &'static str {
        "dump"
    }
}

/// `parseMultitargetExpression()`: the expressions, separated by commas.
fn parse_multitarget_expression(parser: &mut Parser<'_>, lineno: i64) -> Result<Node, Error> {
    let mut targets = Vec::new();
    loop {
        targets.push(parser.parse_expression(0)?);
        if parser
            .stream_mut()
            .next_if_value(TokenType::Punctuation, b",")?
            .is_none()
        {
            break;
        }
    }

    Ok(Node::list(targets, lineno))
}

/// `new DumpNode($varPrefix, $values, $lineno)`. The compiled code has no
/// local variables, so the node has no variable prefix.
#[must_use]
pub fn dump_node(values: Option<Node>, lineno: i64) -> Node {
    let children = values.map(|values| vec![("values", values)]);
    extension_node(
        CLASS,
        DUMP_NODE,
        children.unwrap_or_default(),
        Vec::new(),
        lineno,
    )
}

/// `compile()` of the extension's statement nodes: `DumpNode`. In debug
/// mode, the context without its templates (no values), the value (one
/// value) or the array of the values (keyed by name for a variable) goes
/// to `VarDumper::dump()`.
///
/// # Errors
///
/// A `LogicException` for a node of another class, and what compiling
/// the values gives.
pub fn compile_statement(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    check_class(node)?;
    compiler.write_line("if env.is_debug() {");
    compiler.indent();

    match node.node("values") {
        None => {
            compiler.add_debug_info(node);
            compiler.write_line(&format!("{RUNTIME}dump_context(&context)?;"));
        }
        Some(values) => {
            let values: Vec<Node> = values.children().into_iter().map(|(_, n)| n).collect();
            compiler.add_debug_info(node);
            let value = if let [value] = values.as_slice() {
                compiler.expr(value)?
            } else {
                let mut elements = Vec::with_capacity(values.len());
                for value in &values {
                    let code = compiler.expr(value)?;
                    elements.push(match value.attr_bytes("name") {
                        Some(name) => format!(".key(&rt::s({}), {code})?", byte_lit(&name)),
                        None => format!(".push({code})"),
                    });
                }
                format!("rt::ArrayBuilder::new(){}.done()", elements.concat())
            };
            compiler.write_line(&format!("{RUNTIME}dump_value(&{value})?;"));
        }
    }

    compiler.outdent();
    compiler.write_line("}");
    Ok(())
}

/// A `LogicException` for a node that is not this extension's statement.
///
/// # Errors
///
/// That exception.
pub(super) fn check_class(node: &Node) -> Result<(), Error> {
    if node.attr_bytes("class").as_deref() == Some(DUMP_NODE.as_bytes()) {
        Ok(())
    } else {
        Err(Error::logic(format!(
            "The extension \"{CLASS}\" does not compile this node."
        )))
    }
}
