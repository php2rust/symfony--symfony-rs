//! Port of Symfony\Component\ExpressionLanguage\SerializedParsedExpression.php:
//! an expression with its nodes in PHP's `serialize()` form.
//!
//! `getNodes()` unserializes the nodes each time, as upstream does. The
//! node objects come back as the [`Node`] enum: each node class is
//! rebuilt from its `$nodes` and `$attributes` arrays (and the
//! `ConstantNode` and `ArrayNode` properties). Upstream allows every
//! class; here only the node classes and `stdClass` are built. A form
//! that is not a node gives PHP's `TypeError` on the return type; a node
//! whose properties do not fit its class (PHP would build it and fail
//! later) gives a `LogicException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language SerializedParsedExpression.php

use std::fmt;

use php_value::constants::Registry;
use php_value::serialize::{Classes, unserialize};
use php_value::{Key, PhpArray, PhpString, Value};

use crate::expression::Expression;
use crate::node::{
    ArrayNode, BinaryNode, ConditionalNode, ConstantNode, Flag, FunctionNode, GetAttrNode,
    GetAttrType, NAMESPACE, NameNode, Node, NullCoalesceNode, NullCoalescedNameNode, UnaryNode,
};
use crate::syntax_error::{Class, Error};

/// The class PHP names in the return type error.
pub const CLASS: &str = "Symfony\\Component\\ExpressionLanguage\\SerializedParsedExpression";

/// The node classes, without the namespace.
const NODE_CLASSES: [&str; 13] = [
    "Node",
    "ArgumentsNode",
    "ArrayNode",
    "BinaryNode",
    "ConditionalNode",
    "ConstantNode",
    "FunctionNode",
    "GetAttrNode",
    "NameNode",
    "NullCoalesceNode",
    "NullCoalescedNameNode",
    "UnaryNode",
    "stdClass",
];

/// An expression and its serialized nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedParsedExpression {
    expression: Expression,
    nodes: PhpString,
}

impl SerializedParsedExpression {
    /// `new SerializedParsedExpression($expression, $nodes)`. The
    /// serialized form must come from a trusted source, as upstream says.
    pub fn new(expression: impl Into<PhpString>, nodes: impl Into<PhpString>) -> Self {
        Self {
            expression: Expression::new(expression),
            nodes: nodes.into(),
        }
    }

    /// The expression (`SerializedParsedExpression` extends
    /// `ParsedExpression`, which extends `Expression`).
    pub const fn expression(&self) -> &Expression {
        &self.expression
    }

    /// `getNodes()`: `unserialize($this->nodes, ['allowed_classes' =>
    /// true])`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the form does not unserialize to a node; a
    /// `LogicException` when a node's properties do not fit its class.
    pub fn nodes(&self) -> Result<Node, Error> {
        let mut classes = Classes::new();
        for class in NODE_CLASSES {
            if class == "stdClass" {
                classes.allow(class);
            } else {
                classes.allow(&format!("{NAMESPACE}{class}"));
            }
        }
        let value = unserialize(self.nodes.as_bytes(), &classes, &Registry::empty())
            .unwrap_or(Value::Bool(false));
        if node_class(&value).is_none() {
            return Err(Error::new(
                Class::TypeError,
                format!(
                    "{CLASS}::getNodes(): Return value must be of type {NAMESPACE}Node, {} returned",
                    returned_type(&value)
                ),
            ));
        }
        node(&value)
    }
}

impl fmt::Display for SerializedParsedExpression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.expression.fmt(f)
    }
}

/// `get_debug_type()` as the return type error prints it; an
/// incomplete class by the name it had.
fn returned_type(value: &Value) -> String {
    match value {
        Value::Bool(false) => "false".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Object(object) if object.class() == "__PHP_Incomplete_Class" => {
            match object
                .properties()
                .get(&Key::from("__PHP_Incomplete_Class_Name"))
            {
                Some(Value::String(name)) => name.to_string_lossy().into_owned(),
                _ => value.debug_type(),
            }
        }
        _ => value.debug_type(),
    }
}

/// The node class of a value, without the namespace.
fn node_class(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    let short = object.class().strip_prefix(NAMESPACE)?;
    NODE_CLASSES[..12]
        .contains(&short)
        .then(|| short.to_owned())
}

/// The error for a node whose properties do not fit its class.
fn malformed(class: &str) -> Error {
    Error::new(
        Class::LogicException,
        format!(
            "The serialized {NAMESPACE}{class} cannot be rebuilt: its properties do not fit the class."
        ),
    )
}

/// A property, by its name or by PHP's mangled name for a protected or
/// private one.
fn property(properties: &PhpArray, owner: &str, name: &str) -> Option<Value> {
    [
        name.to_owned(),
        format!("\0*\0{name}"),
        format!("\0{NAMESPACE}{owner}\0{name}"),
    ]
    .iter()
    .find_map(|key| properties.get(&Key::from(key.as_str())).cloned())
}

/// An array property (`$nodes`, `$attributes`).
fn array(properties: &PhpArray, name: &str, class: &str) -> Result<PhpArray, Error> {
    match property(properties, "Node", name) {
        Some(Value::Array(array)) => Ok(array),
        None => Ok(PhpArray::new()),
        Some(_) => Err(malformed(class)),
    }
}

/// A child node by its key in `$nodes`.
fn child(nodes: &PhpArray, key: &str, class: &str) -> Result<Node, Error> {
    nodes
        .get(&Key::from(key))
        .map_or_else(|| Err(malformed(class)), node)
}

/// A string attribute.
fn string(attributes: &PhpArray, key: &str, class: &str) -> Result<PhpString, Error> {
    match attributes.get(&Key::from(key)) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(malformed(class)),
    }
}

/// A bool attribute or property (missing is `false`).
fn flag(value: Option<&Value>, class: &str) -> Result<bool, Error> {
    match value {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(malformed(class)),
    }
}

/// Rebuilds one node object.
fn node(value: &Value) -> Result<Node, Error> {
    let Some(class) = node_class(value) else {
        return Err(Error::new(
            Class::LogicException,
            format!(
                "The serialized nodes hold {} where a node must be.",
                returned_type(value)
            ),
        ));
    };
    let class = class.as_str();
    let properties = value
        .as_object()
        .map_or_else(PhpArray::new, |o| o.properties());
    let nodes = array(&properties, "nodes", class)?;
    let attributes = array(&properties, "attributes", class)?;
    Ok(match class {
        "Node" => Node::Node(
            nodes
                .iter()
                .map(|(_, v)| node(v))
                .collect::<Result<_, _>>()?,
        ),
        "ArrayNode" | "ArgumentsNode" => {
            let Some(Value::Int(index)) = property(&properties, "ArrayNode", "index") else {
                return Err(malformed(class));
            };
            let children = nodes
                .iter()
                .map(|(_, v)| node(v))
                .collect::<Result<Vec<_>, _>>()?;
            if children.len() % 2 != 0 {
                return Err(malformed(class));
            }
            Node::Array(ArrayNode::from_parts(
                children,
                index,
                class == "ArgumentsNode",
            ))
        }
        "ConstantNode" => Node::Constant(ConstantNode::with(
            attributes
                .get(&Key::from("value"))
                .cloned()
                .unwrap_or(Value::Null),
            flag(
                property(&properties, "ConstantNode", "isIdentifier").as_ref(),
                class,
            )?,
            flag(
                property(&properties, "ConstantNode", "isNullSafe").as_ref(),
                class,
            )?,
        )),
        "NameNode" => Node::Name(NameNode::new(string(&attributes, "name", class)?)),
        "NullCoalescedNameNode" => Node::NullCoalescedName(NullCoalescedNameNode::new(string(
            &attributes,
            "name",
            class,
        )?)),
        "UnaryNode" => Node::Unary(UnaryNode::new(
            string(&attributes, "operator", class)?
                .to_string_lossy()
                .into_owned(),
            child(&nodes, "node", class)?,
        )),
        "BinaryNode" => Node::Binary(BinaryNode::new(
            string(&attributes, "operator", class)?
                .to_string_lossy()
                .into_owned(),
            child(&nodes, "left", class)?,
            child(&nodes, "right", class)?,
        )),
        "ConditionalNode" => {
            let expr1 = child(&nodes, "expr1", class)?;
            let expr3 = child(&nodes, "expr3", class)?;
            let same = matches!(
                (nodes.get(&Key::from("expr1")), nodes.get(&Key::from("expr2"))),
                (Some(a), Some(b)) if a.identical(b)
            );
            Node::Conditional(if same {
                ConditionalNode::short(expr1, expr3)
            } else {
                ConditionalNode::new(expr1, child(&nodes, "expr2", class)?, expr3)
            })
        }
        "NullCoalesceNode" => Node::NullCoalesce(NullCoalesceNode::new(
            child(&nodes, "expr1", class)?,
            child(&nodes, "expr2", class)?,
        )),
        "FunctionNode" => Node::Function(FunctionNode::new(
            string(&attributes, "name", class)?,
            child(&nodes, "arguments", class)?,
        )),
        "GetAttrNode" => get_attr(&nodes, &attributes)?,
        _ => return Err(malformed(class)),
    })
}

/// Rebuilds a `GetAttrNode`, with the attributes that `evaluate()`
/// changes.
fn get_attr(nodes: &PhpArray, attributes: &PhpArray) -> Result<Node, Error> {
    const CLASS: &str = "GetAttrNode";
    let kind = match attributes.get(&Key::from("type")) {
        Some(Value::Int(1)) => GetAttrType::Property,
        Some(Value::Int(2)) => GetAttrType::Method,
        Some(Value::Int(3)) => GetAttrType::Array,
        _ => return Err(malformed(CLASS)),
    };
    let Node::Array(arguments) = child(nodes, "arguments", CLASS)? else {
        return Err(malformed(CLASS));
    };
    let mut get_attr = GetAttrNode::with_null_safe(
        child(nodes, "node", CLASS)?,
        child(nodes, "attribute", CLASS)?,
        arguments,
        kind,
        flag(attributes.get(&Key::from("is_null_safe")), CLASS)?,
    );
    get_attr.is_null_coalesce =
        Flag::new(flag(attributes.get(&Key::from("is_null_coalesce")), CLASS)?);
    get_attr.is_short_circuited = Flag::new(flag(
        attributes.get(&Key::from("is_short_circuited")),
        CLASS,
    )?);
    Ok(Node::GetAttr(get_attr))
}
