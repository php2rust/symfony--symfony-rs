//! The `form_theme` tag of a template that is read at run time
//! (`twig::interpreter`): what [`super::definition::compile_statement`]
//! compiles.
//!
//! Upstream: none

use twig::interpreter::{Interpreter, Statement};
use twig::{Error, Node};

use super::definition::check_class;

/// `FormThemeNode`.
pub(super) fn statement(
    interpreter: &mut Interpreter<'_>,
    node: &Node,
) -> Result<Statement, Error> {
    check_class(node)?;
    let line = interpreter.debug_info(node);
    let form = interpreter.expression(&node.get_node("form")?)?;
    let resources = interpreter.expression(&node.get_node("resources")?)?;
    let use_default_themes = !node.attr_true("only");
    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        let form = form.eval(frame)?;
        let resources = resources.eval(frame)?;
        super::set_theme(frame.env, &form, resources, use_default_themes)
    }))
}
