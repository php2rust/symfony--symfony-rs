//! The `dump` tag of a template that is read at run time
//! (`twig::interpreter`): what [`super::definition::compile_statement`]
//! compiles.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use twig::interpreter::{Interpreter, Statement};
use twig::{Error, Node};

use super::definition::check_class;

/// `DumpNode`.
pub(super) fn statement(
    interpreter: &mut Interpreter<'_>,
    node: &Node,
) -> Result<Statement, Error> {
    check_class(node)?;
    let line = interpreter.debug_info(node);
    let Some(values) = node.node("values") else {
        return Ok(Statement::new(move |frame| {
            if !frame.env.is_debug() {
                return Ok(());
            }
            frame.set_line(line);
            super::dump_context(&frame.context)
        }));
    };
    let mut elements = Vec::new();
    for (_, value) in values.children() {
        elements.push((value.attr_bytes("name"), interpreter.expression(&value)?));
    }
    Ok(Statement::new(move |frame| {
        if !frame.env.is_debug() {
            return Ok(());
        }
        frame.set_line(line);
        if let [(_, value)] = elements.as_slice() {
            return super::dump_value(&value.eval(frame)?);
        }
        let mut array = PhpArray::new();
        for (name, value) in &elements {
            let value = value.eval(frame)?;
            match name {
                Some(name) => {
                    array.insert(PhpString::from(name.clone()), value);
                }
                None => {
                    array.push(value).map_err(|e| Error::logic(e.to_string()))?;
                }
            }
        }
        super::dump_value(&Value::Array(array))
    }))
}
