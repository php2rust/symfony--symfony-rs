//! The `stopwatch` tag of a template that is read at run time
//! (`twig::interpreter`): what [`super::definition::compile_statement`]
//! compiles.
//!
//! Upstream: none

use twig::interpreter::{Flow, Interpreter, Statement};
use twig::{Error, Node};

use super::definition::check_class;

/// `StopwatchNode`.
pub(super) fn statement(
    interpreter: &mut Interpreter<'_>,
    node: &Node,
) -> Result<Statement, Error> {
    check_class(node)?;
    let line = interpreter.debug_info(node);
    let name = interpreter.expression(&node.get_node("name")?)?;
    let body = interpreter.statement(&node.get_node("body")?)?;
    Ok(Statement::with_flow(move |frame| {
        frame.set_line(line);
        let name = name.eval(frame)?;
        super::start(frame.env, &name)?;
        let flow = body.run(frame)?;
        if flow == Flow::Next {
            super::stop(frame.env, &name)?;
        }
        Ok(flow)
    }))
}
