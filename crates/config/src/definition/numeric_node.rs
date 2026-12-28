//! Port of Symfony\Component\Config\Definition\NumericNode.php: a
//! `ScalarNode` with an optional minimum and maximum, checked when the
//! value is finalized (with PHP's loose `<` and `>`, and the value printed
//! as `sprintf('%s')` prints it). A numeric value is never empty.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/NumericNode.php

use php2rs_compatibility_tools::value::{Number, Value};

use crate::definition::base_node::{DEFAULT_PATH_SEPARATOR, Kind, Node, ScalarKind};
use crate::definition::exception::{Class, Error};
use crate::definition::scalar_node::scalar;
use crate::definition::variable_node::{self, VariableData};
use crate::php::{self, Msg};

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\NumericNode";

/// `NumericNode`'s properties.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct NumericData {
    pub(crate) min: Option<Number>,
    pub(crate) max: Option<Number>,
}

/// `new NumericNode($name, $parent, $min, $max, $pathSeparator)`.
pub struct NumericNode;

impl NumericNode {
    pub fn new(
        name: impl AsRef<[u8]>,
        parent: Option<&Node>,
        min: Option<Number>,
        max: Option<Number>,
    ) -> Result<Node, Error> {
        Self::with_separator(name, parent, min, max, DEFAULT_PATH_SEPARATOR.as_bytes())
    }

    pub fn with_separator(
        name: impl AsRef<[u8]>,
        parent: Option<&Node>,
        min: Option<Number>,
        max: Option<Number>,
        separator: &[u8],
    ) -> Result<Node, Error> {
        scalar(
            name.as_ref(),
            parent,
            separator,
            ScalarKind::Numeric(NumericData { min, max }),
        )
    }
}

pub(crate) fn number_value(n: Number) -> Value {
    match n {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    }
}

impl Node {
    fn numeric(&self, method: &str) -> Result<NumericData, Error> {
        match self.kind() {
            Kind::Variable {
                scalar: Some(ScalarKind::Numeric(n) | ScalarKind::Integer(n) | ScalarKind::Float(n)),
                ..
            } => Ok(n),
            _ => Err(crate::definition::base_node::undefined_method(
                &self.class(),
                method,
            )),
        }
    }

    /// `getMin()`.
    pub fn get_min(&self) -> Result<Option<Number>, Error> {
        Ok(self.numeric("getMin")?.min)
    }

    /// `getMax()`.
    pub fn get_max(&self) -> Result<Option<Number>, Error> {
        Ok(self.numeric("getMax")?.max)
    }
}

/// `NumericNode`'s `finalizeValue()`.
pub(crate) fn finalize_value(
    node: &Node,
    data: &VariableData,
    numeric: &NumericData,
    value: Value,
) -> Result<Value, Error> {
    let value = variable_node::finalize_value(node, data, value)?;
    if value.is_null() || node.is_handling_placeholder() {
        return Ok(value);
    }
    // Upstream checks min, then max; the max message wins when both fail.
    let message = if let Some(max) = numeric.max.map(number_value)
        && php::greater(&value, &max)
    {
        Some(
            Msg::new("The value ")
                .b(&php::to_bytes(&value))
                .s(" is too big for path \"")
                .b(&node.get_path())
                .s("\". Should be less than or equal to ")
                .b(&php::to_bytes(&max)),
        )
    } else if let Some(min) = numeric.min.map(number_value)
        && php::less(&value, &min)
    {
        Some(
            Msg::new("The value ")
                .b(&php::to_bytes(&value))
                .s(" is too small for path \"")
                .b(&node.get_path())
                .s("\". Should be greater than or equal to ")
                .b(&php::to_bytes(&min)),
        )
    } else if (numeric.min.is_some() || numeric.max.is_some())
        && matches!(value, Value::Float(f) if f.is_nan())
    {
        Some(
            Msg::new("The value NAN is not allowed for path \"")
                .b(&node.get_path())
                .s("\". Should be a number"),
        )
    } else {
        None
    };
    if let Some(message) = message {
        return Err(node.config_error(Class::InvalidConfiguration, message, false));
    }
    Ok(value)
}
