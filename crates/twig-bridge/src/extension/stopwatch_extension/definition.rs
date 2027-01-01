//! The compile-time part of Symfony\Bridge\Twig\Extension\StopwatchExtension:
//! the `stopwatch` tag (`StopwatchTokenParser`) and the `StopwatchNode`
//! it makes, as the Twig compiler sees them.
//!
//! This file uses only `twig`, so a build script that compiles templates
//! uses it too. Compiled templates call the runtime functions of
//! [`super`] (`::symfony_twig_bridge::extension::stopwatch_extension::`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge TokenParser/StopwatchTokenParser.php Node/StopwatchNode.php

#![expect(clippy::disallowed_types, reason = "twig shares token parsers (Rc)")]

use std::rc::Rc;

use twig::compiler::Compiler;
use twig::node::expression;
use twig::node::statement::extension_node;
use twig::parser::{EndTest, Parser};
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::{Attr, Error, Node};

/// `StopwatchExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\StopwatchExtension";

/// `StopwatchNode::class`.
const STOPWATCH_NODE: &str = "Symfony\\Bridge\\Twig\\Node\\StopwatchNode";

/// The path of the runtime functions in compiled templates.
const RUNTIME: &str = "::symfony_twig_bridge::extension::stopwatch_extension::";

/// `getTokenParsers()`: the `stopwatch` tag, which times its body when a
/// stopwatch is available (`null !== $this->stopwatch && $this->enabled`).
#[must_use]
pub fn token_parsers(stopwatch_is_available: bool) -> Vec<Rc<dyn TokenParser>> {
    vec![Rc::new(StopwatchTokenParser {
        stopwatch_is_available,
    })]
}

/// `StopwatchTokenParser`: `{% stopwatch 'bar' %}...{% endstopwatch %}`.
#[derive(Debug, Clone, Copy)]
pub struct StopwatchTokenParser {
    /// `$stopwatchIsAvailable`.
    pub stopwatch_is_available: bool,
}

/// `decideStopwatchEnd()`.
fn decide_stopwatch_end(token: &Token) -> bool {
    token.test_name(b"endstopwatch")
}

impl TokenParser for StopwatchTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let lineno = line_of(token);

        // {% stopwatch 'bar' %}
        let name = parser.parse_expression(0)?;

        parser.stream_mut().expect(TokenType::BlockEnd)?;

        // {% endstopwatch %}
        let body = parser.subparse(Some(EndTest::new("stopwatch", decide_stopwatch_end)), true)?;
        parser.stream_mut().expect(TokenType::BlockEnd)?;

        if self.stopwatch_is_available {
            return Ok(stopwatch_node(
                name,
                body,
                expression::local_variable(Attr::Null, lineno)?,
                lineno,
            ));
        }

        Ok(body)
    }

    fn tag(&self) -> &'static str {
        "stopwatch"
    }
}

/// `new StopwatchNode($name, $body, $var, $lineno)`.
#[must_use]
pub fn stopwatch_node(name: Node, body: Node, var: Node, lineno: i64) -> Node {
    extension_node(
        CLASS,
        STOPWATCH_NODE,
        vec![("body", body), ("name", name), ("var", var)],
        Vec::new(),
        lineno,
    )
}

/// `compile()` of the extension's statement nodes: `StopwatchNode`. The
/// name goes in a local variable (the node's `var`), the stopwatch starts
/// the event in the `template` category, the body runs, and the event of
/// that name stops.
///
/// # Errors
///
/// A `LogicException` for a node of another class, and what compiling
/// the children gives.
pub fn compile_statement(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    check_class(node)?;
    compiler.add_debug_info(node);
    let name = compiler.expr(&node.get_node("name")?)?;
    let var = compiler.var_name();
    compiler.write_line(&format!("let {var} = {name};"));
    compiler.write_line(&format!("{RUNTIME}start(env, &{var})?;"));
    compiler.subcompile(&node.get_node("body")?)?;
    compiler.write_line(&format!("{RUNTIME}stop(env, &{var})?;"));
    Ok(())
}

/// A `LogicException` for a node that is not this extension's statement.
///
/// # Errors
///
/// That exception.
pub(super) fn check_class(node: &Node) -> Result<(), Error> {
    if node.attr_bytes("class").as_deref() == Some(STOPWATCH_NODE.as_bytes()) {
        Ok(())
    } else {
        Err(Error::logic(format!(
            "The extension \"{CLASS}\" does not compile this node."
        )))
    }
}
