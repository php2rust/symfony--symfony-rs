//! The `trans` and `trans_default_domain` tags of a template that is read
//! at run time (`twig::interpreter`): what
//! [`super::definition::compile_statement`] compiles.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use twig::interpreter::{Expression, Interpreter, Statement};
use twig::{Error, Node};

use super::definition::{StatementNode, TransCall};

/// `TransNode` and `TransDefaultDomainNode`.
pub(super) fn statement(
    interpreter: &mut Interpreter<'_>,
    node: &Node,
) -> Result<Statement, Error> {
    match StatementNode::of(node)? {
        StatementNode::Trans => trans(interpreter, node),
        StatementNode::DefaultDomain => Ok(Statement::nothing()),
    }
}

/// `TransNode`.
fn trans(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let call = TransCall::of(node)?;
    let message = interpreter.expression(&call.message)?;
    let defaults = interpreter.expression(&call.defaults)?;
    let vars = call
        .vars
        .map(|vars| interpreter.expression(&vars))
        .transpose()?;
    let domain = interpreter.expression(&call.domain)?;
    let mut optional = |child: Option<Node>| match child {
        Some(child) => interpreter.expression(&child),
        None => Ok(Expression::constant(Value::Null)),
    };
    let locale = optional(call.locale)?;
    let count = optional(call.count)?;
    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        let message = message.eval(frame)?;
        let defaults = defaults.eval(frame)?;
        let vars = vars.as_ref().map(|vars| vars.eval(frame)).transpose()?;
        let domain = domain.eval(frame)?;
        let locale = locale.eval(frame)?;
        let count = count.eval(frame)?;
        super::trans_node(
            frame.env, frame.out, message, defaults, vars, domain, locale, count,
        )
    }))
}
