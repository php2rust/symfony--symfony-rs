//! Port of Symfony\Component\ExpressionLanguage\Node\GetAttrNode.php.
//!
//! Objects are php-value objects: a property is read with
//! `PhpObject::try_property()`, or else with the object's `__get()`. One
//! that code outside the class cannot read gives null (PHP throws an
//! `Error`). A method is called when the object is a
//! [`crate::object::MethodObject`] that has it, `__invoke` of a
//! `Closure`, or a method that `PhpObject::methods()` lists (called with
//! `PhpObject::call_method()`); an `ArrayAccess` is php-value's
//! `ArrayObject` or an object with `PhpObject::offset_get()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language Node/GetAttrNode.php

use php2rs_compatibility_tools::value::object::{ArrayObject, Closure};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::{ArrayNode, Flag, Node};
use crate::compiler::Compiler;
use crate::exception::Exception;
use crate::expression_function::Functions;
use crate::object::MethodObject;
use crate::php;
use crate::syntax_error::Error;

/// How a [`GetAttrNode`] reaches its attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetAttrType {
    /// `PROPERTY_CALL` (1): `a.b`.
    Property,
    /// `METHOD_CALL` (2): `a.b()`.
    Method,
    /// `ARRAY_CALL` (3): `a[b]`.
    Array,
}

impl GetAttrType {
    /// The constant's value.
    pub fn value(self) -> i64 {
        match self {
            Self::Property => 1,
            Self::Method => 2,
            Self::Array => 3,
        }
    }
}

/// `a.b`, `a.b()`, `a[b]`, and their null-safe forms.
#[derive(Debug, Clone, PartialEq)]
pub struct GetAttrNode {
    pub node: Box<Node>,
    pub attribute: Box<Node>,
    /// An `ArrayNode` (or `ArgumentsNode`).
    pub arguments: Box<Node>,
    pub kind: GetAttrType,
    pub is_null_coalesce: Flag,
    /// `?.[]`; only kept for [`GetAttrType::Array`]. Property and method
    /// calls are null-safe through their `ConstantNode`.
    pub is_null_safe: bool,
}

/// The class `convertToArrayAccess()` belongs to, as compiled code
/// names it.
pub const CLASS: &str = "Symfony\\Component\\ExpressionLanguage\\Node\\GetAttrNode";

/// `$object->$name`.
fn read_property(object: &Object, name: &PhpString) -> Result<Value, Error> {
    if let Some(value) = object.try_property(name.as_bytes())? {
        return Ok(value);
    }
    let has_magic_get = object
        .methods()
        .iter()
        .any(|method| method.eq_ignore_ascii_case("__get"));
    let is_null = object
        .public_properties()
        .get_bytes(name.as_bytes())
        .is_some();
    if is_null || !has_magic_get {
        return Ok(Value::Null);
    }
    let value = object.call_method("__get", &[Value::String(name.clone())]);
    Ok(value.transpose()?.unwrap_or(Value::Null))
}

impl GetAttrNode {
    /// `new GetAttrNode($node, $attribute, $arguments, $type)`.
    pub fn new(
        node: impl Into<Node>,
        attribute: impl Into<Node>,
        arguments: ArrayNode,
        kind: GetAttrType,
    ) -> Self {
        Self::with_null_safe(node, attribute, arguments, kind, false)
    }

    /// `new GetAttrNode($node, $attribute, $arguments, $type,
    /// $isNullSafe)`.
    pub fn with_null_safe(
        node: impl Into<Node>,
        attribute: impl Into<Node>,
        arguments: ArrayNode,
        kind: GetAttrType,
        is_null_safe: bool,
    ) -> Self {
        Self {
            node: Box::new(node.into()),
            attribute: Box::new(attribute.into()),
            arguments: Box::new(Node::Array(arguments)),
            kind,
            is_null_coalesce: Flag::new(false),
            is_null_safe: kind == GetAttrType::Array && is_null_safe,
        }
    }

    /// `$this->nodes['attribute']->isNullSafe`.
    fn attribute_is_null_safe(&self) -> bool {
        self.attribute.as_constant().is_some_and(|c| c.is_null_safe)
    }

    /// `$this->nodes['attribute']->attributes['value']` as a name.
    fn attribute_name(&self) -> Result<Vec<u8>, Error> {
        match self.attribute.constant_value() {
            Value::Null => Err(Error::type_error(
                "Symfony\\Component\\ExpressionLanguage\\Compiler::raw(): Argument #1 ($string) must be of type string, null given",
            )),
            value => Ok(php::to_string(&value)?.as_bytes().to_vec()),
        }
    }

    pub(crate) fn compile(&self, compiler: &mut Compiler) -> Result<(), Error> {
        let null_safe = self.attribute_is_null_safe() || self.is_null_safe;
        let arrow = if null_safe { "?->" } else { "->" };
        match self.kind {
            GetAttrType::Property => {
                let name = self.attribute_name()?;
                compiler.compile(&self.node)?.raw(arrow).raw_bytes(&name);
            }
            GetAttrType::Method => {
                let name = self.attribute_name()?;
                compiler
                    .compile(&self.node)?
                    .raw(arrow)
                    .raw_bytes(&name)
                    .raw("(")
                    .compile(&self.arguments)?
                    .raw(")");
            }
            GetAttrType::Array => {
                if null_safe {
                    let dump = self.node.dump()?;
                    let coalesce = self.is_null_coalesce.get();
                    compiler
                        .raw("\\")
                        .raw(CLASS)
                        .raw("::convertToArrayAccess(")
                        .raw(if coalesce { "(" } else { "" })
                        .compile(&self.node)?
                        .raw(if coalesce { ") ?? null, " } else { ", " })
                        .string(dump.as_bytes())
                        .raw(if coalesce {
                            ", true)?->offsetGet("
                        } else {
                            ")?->offsetGet("
                        })
                        .compile(&self.attribute)?
                        .raw(")");
                } else {
                    compiler
                        .compile(&self.node)?
                        .raw("[")
                        .compile(&self.attribute)?
                        .raw("]");
                }
            }
        }
        Ok(())
    }

    fn property_error(&self, what: &str, kind: &str) -> Error {
        let attribute = self.attribute.dump();
        let node = self.node.dump();
        match (attribute, node) {
            (Ok(a), Ok(n)) => {
                let mut text = format!("Unable to {what} \"").into_bytes();
                text.extend_from_slice(a.as_bytes());
                text.extend_from_slice(format!("\" of {kind} \"").as_bytes());
                text.extend_from_slice(n.as_bytes());
                text.extend_from_slice(b"\".");
                Error::runtime(text)
            }
            (Err(e), _) | (_, Err(e)) => e,
        }
    }

    pub(crate) fn evaluate(
        &self,
        functions: &Functions,
        values: &PhpArray,
    ) -> Result<Value, Error> {
        self.evaluate_chain(functions, values, &mut false)
    }

    /// Evaluates the chain of accesses this node ends, sharing whether a
    /// null-safe operator short-circuited it.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn evaluate_chain(
        &self,
        functions: &Functions,
        values: &PhpArray,
        is_short_circuited: &mut bool,
    ) -> Result<Value, Error> {
        let null_safe = self.is_null_safe;
        let coalesce = self.is_null_coalesce.get();
        let value = match &*self.node {
            Node::GetAttr(node) => node.evaluate_chain(functions, values, is_short_circuited)?,
            node => node.evaluate(functions, values)?,
        };

        match self.kind {
            GetAttrType::Property => {
                if value.is_null() && (self.attribute_is_null_safe() || coalesce) {
                    *is_short_circuited = true;
                    return Ok(Value::Null);
                }
                if value.is_null() && *is_short_circuited {
                    return Ok(Value::Null);
                }
                if !matches!(value, Value::Object(_)) && !coalesce {
                    return Err(self.property_error("get property", "non-object"));
                }
                let property = php::to_string(&self.attribute.constant_value())?;
                match &value {
                    Value::Object(object) => read_property(object, &property),
                    _ => Ok(Value::Null),
                }
            }
            GetAttrType::Method => {
                if value.is_null() && self.attribute_is_null_safe() {
                    *is_short_circuited = true;
                    return Ok(Value::Null);
                }
                if value.is_null() && *is_short_circuited {
                    return Ok(Value::Null);
                }
                let Value::Object(o) = &value else {
                    return Err(self.property_error("call method", "non-object"));
                };
                let name = php::to_string(&self.attribute.constant_value())?;
                let name = name.as_bytes();
                let call = |arguments: &[Value]| -> Option<Result<Value, Error>> {
                    if let Some(object) = o.downcast_ref::<MethodObject>() {
                        return object.call(name, arguments);
                    }
                    if let Some(closure) = o.downcast_ref::<Closure>()
                        && name.eq_ignore_ascii_case(b"__invoke")
                    {
                        return Some(closure.call(arguments).map_err(Error::from));
                    }
                    let name = std::str::from_utf8(name).ok()?;
                    o.call_method(name, arguments)
                        .map(|result| result.map_err(Error::from))
                };
                let callable = o
                    .downcast_ref::<MethodObject>()
                    .is_some_and(|m| m.has_method(name))
                    || (o.downcast_ref::<Closure>().is_some()
                        && name.eq_ignore_ascii_case(b"__invoke"))
                    || o.methods()
                        .iter()
                        .any(|method| method.as_bytes().eq_ignore_ascii_case(name));
                if !callable {
                    let mut text = b"Unable to call method \"".to_vec();
                    text.extend_from_slice(name);
                    text.extend_from_slice(b"\" of object \"");
                    text.extend_from_slice(value.debug_type().as_bytes());
                    text.extend_from_slice(b"\".");
                    return Err(Error::runtime(text));
                }
                let arguments = match self.arguments.evaluate(functions, values)? {
                    Value::Array(a) => a.values().cloned().collect::<Vec<_>>(),
                    _ => Vec::new(),
                };
                call(&arguments).unwrap_or(Ok(Value::Null))
            }
            GetAttrType::Array => {
                if value.is_null() && (null_safe || *is_short_circuited) {
                    *is_short_circuited = true;
                    return Ok(Value::Null);
                }
                if !has_items(&value, coalesce) {
                    return Err(non_array(self.node.dump()?.as_bytes()));
                }
                let key = self.attribute.evaluate(functions, values)?;
                if coalesce {
                    return item_or_null(&value, &key);
                }
                match &value {
                    Value::Array(a) => {
                        let key = php::read_key(&key, "array")?;
                        Ok(a.get(&key).cloned().unwrap_or(Value::Null))
                    }
                    Value::Object(o) => match o.downcast_ref::<ArrayObject>() {
                        Some(ao) => {
                            let key = php::read_key(&key, "ArrayObject")?;
                            Ok(ao.storage().get(&key).cloned().unwrap_or(Value::Null))
                        }
                        None => o
                            .offset_get(&key)
                            .map_or(Ok(Value::Null), |item| item.map_err(Error::from)),
                    },
                    _ => Ok(Value::Null),
                }
            }
        }
    }

    pub(crate) fn dump_into(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let null_safe = self.attribute_is_null_safe();
        // A scalar literal must be enclosed in parentheses before accessing its attributes or items
        let is_scalar =
            matches!(self.node.as_constant(), Some(c) if !matches!(c.value, Value::Array(_)));
        if is_scalar {
            out.push(b'(');
        }
        self.node.dump_into(out)?;
        if is_scalar {
            out.push(b')');
        }
        match self.kind {
            GetAttrType::Property => {
                out.extend_from_slice(if null_safe { b"?." } else { b"." });
                self.attribute.dump_into(out)?;
            }
            GetAttrType::Method => {
                out.extend_from_slice(if null_safe { b"?." } else { b"." });
                self.attribute.dump_into(out)?;
                out.push(b'(');
                self.arguments.dump_into(out)?;
                out.push(b')');
            }
            GetAttrType::Array => {
                out.extend_from_slice(if self.is_null_safe { b"?.[" } else { b"[" });
                self.attribute.dump_into(out)?;
                out.push(b']');
            }
        }
        Ok(())
    }
}

/// Whether `$value[$key]` can be read: `is_array($value)`, an
/// `\ArrayAccess`, and before `??` any value that is not an object.
fn has_items(value: &Value, is_null_coalesce: bool) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(o) => {
            o.downcast_ref::<ArrayObject>().is_some() || o.instance_of("ArrayAccess")
        }
        _ => is_null_coalesce,
    }
}

fn non_array(node_dump: &[u8]) -> Error {
    let mut text = b"Unable to get an item of non-array \"".to_vec();
    text.extend_from_slice(node_dump);
    text.extend_from_slice(b"\".");
    Error::runtime(text)
}

/// `$value[$key] ?? null`.
fn item_or_null(value: &Value, key: &Value) -> Result<Value, Error> {
    let item = |items: &PhpArray| -> Result<Value, Error> {
        Ok(items
            .get(&php::isset_key(key)?)
            .cloned()
            .unwrap_or(Value::Null))
    };
    match value {
        Value::Array(items) => item(items),
        Value::String(s) => Ok(php::string_offset_or_null(s.as_bytes(), key)),
        Value::Object(o) => {
            if let Some(object) = o.downcast_ref::<ArrayObject>() {
                return item(&object.storage());
            }
            if !o.offset_exists(key).transpose()?.unwrap_or(false) {
                return Ok(Value::Null);
            }
            Ok(o.offset_get(key).transpose()?.unwrap_or(Value::Null))
        }
        _ => Ok(Value::Null),
    }
}

/// `GetAttrNode::convertToArrayAccess($value, $nodeDump,
/// $isNullCoalesce)`, which compiled null-safe array accesses call:
/// `null` stays `null`, an array becomes an `ArrayObject`, an
/// `\ArrayAccess` is kept; anything else throws. Before `??` the result
/// reads any value that is not an object as `$value[$key] ?? null`.
pub fn convert_to_array_access(
    value: &Value,
    node_dump: &[u8],
    is_null_coalesce: bool,
) -> Result<Value, Error> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    if !has_items(value, is_null_coalesce) {
        return Err(non_array(node_dump));
    }
    if is_null_coalesce {
        return Ok(Value::new_object(NullCoalescedItems(value.clone())));
    }
    Ok(match value {
        Value::Array(items) => Value::new_object(ArrayObject::new(items.clone())),
        _ => value.clone(),
    })
}

/// The anonymous class of `convertToArrayAccess()`.
#[derive(Debug)]
struct NullCoalescedItems(Value);

impl PhpObject for NullCoalescedItems {
    fn class(&self) -> &'static str {
        "ArrayAccess@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("ArrayAccess")
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let item = item_or_null(&self.0, offset);
        Some(
            item.map(|item| !item.is_null())
                .map_err(|error| thrown(&error)),
        )
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(item_or_null(&self.0, offset).map_err(|error| thrown(&error)))
    }

    fn offset_set(&self, _: Option<&Value>, _: Value) -> Option<Result<(), Thrown>> {
        Some(Err(not_supported()))
    }

    fn offset_unset(&self, _: &Value) -> Option<Result<(), Thrown>> {
        Some(Err(not_supported()))
    }
}

fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class().name(), error.message().clone(), 0)
}

fn not_supported() -> Thrown {
    Thrown::new(
        Exception::BadMethodCallException.name(),
        "Not supported.",
        0,
    )
}
