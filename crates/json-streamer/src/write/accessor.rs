//! The PHP expressions that `StreamWriterGenerator` writes as the
//! accessors of the write data model, read back and run: the generated
//! stream writer is not run, the data model is (see
//! [`crate::write::stream_writer`]).
//!
//! The expressions are the generator's own:
//!
//! ```text
//! $data | $valueN | $keyN | null
//! <expr>->property
//! $transformers->get('id')->transform(<expr>, ['_current_object' => <expr>] + $options)
//! Class::method(<expr>, ['_current_object' => <expr>] + $options)
//! function(<expr>)
//! ```
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::transformers::{Transformer, Transformers};
use crate::{Error, Result};

const CURRENT_OBJECT: &str = ", ['_current_object' => ";
const OPTIONS_END: &str = "] + $options)";
const TRANSFORMER_GET: &str = "$transformers->get(";
const TRANSFORM: &str = ")->transform(";

/// A parsed accessor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Accessor {
    /// `$data`, `$valueN`, `$keyN`: a variable, by name without `$`.
    Var(String),
    /// `null`.
    Null,
    /// `<expr>->name`.
    Property(Box<Self>, String),
    /// `$transformers->get($id)->transform($value, ['_current_object' =>
    /// $object] + $options)`.
    Service {
        id: String,
        value: Box<Self>,
        object: Box<Self>,
    },
    /// A function or `Class::method` call: with the current object and
    /// the options (a user function), or with the value only.
    Function {
        name: String,
        value: Box<Self>,
        object: Option<Box<Self>>,
    },
}

/// The variables of the running stream writer.
pub(crate) trait Scope {
    /// `$name`.
    fn var(&self, name: &str) -> Value;
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn eat(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(prefix) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, prefix: &str) -> Result<()> {
        if self.eat(prefix) {
            Ok(())
        } else {
            Err(Error::logic(format!(
                "Unexpected accessor \"{}\": \"{prefix}\" expected.",
                self.rest
            )))
        }
    }

    /// `var_export($string, true)`.
    fn quoted(&mut self) -> Result<String> {
        self.expect("'")?;
        let mut out = String::new();
        let mut chars = self.rest.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some((_, n @ ('\\' | '\''))) => out.push(n),
                    Some((_, n)) => {
                        out.push('\\');
                        out.push(n);
                    }
                    None => out.push('\\'),
                },
                '\'' => {
                    self.rest = &self.rest[i + 1..];
                    return Ok(out);
                }
                _ => out.push(c),
            }
        }
        Err(Error::logic("Unterminated string in an accessor."))
    }

    fn name(&mut self, is_name: impl Fn(char) -> bool) -> String {
        let end = self
            .rest
            .char_indices()
            .find(|(_, c)| !is_name(*c))
            .map_or(self.rest.len(), |(i, _)| i);
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        name.to_owned()
    }

    fn expression(&mut self) -> Result<Accessor> {
        let mut accessor = self.primary()?;
        while self.eat("->") {
            let name = self.name(|c| c.is_alphanumeric() || c == '_' || !c.is_ascii());
            accessor = Accessor::Property(Box::new(accessor), name);
        }
        Ok(accessor)
    }

    fn primary(&mut self) -> Result<Accessor> {
        if self.eat(TRANSFORMER_GET) {
            let id = self.quoted()?;
            self.expect(TRANSFORM)?;
            let value = self.expression()?;
            self.expect(CURRENT_OBJECT)?;
            let object = self.expression()?;
            self.expect(OPTIONS_END)?;
            return Ok(Accessor::Service {
                id,
                value: Box::new(value),
                object: Box::new(object),
            });
        }
        if self.eat("$") {
            return Ok(Accessor::Var(
                self.name(|c| c.is_ascii_alphanumeric() || c == '_'),
            ));
        }
        let name = self.name(|c| c.is_alphanumeric() || matches!(c, '_' | '\\' | ':'));
        if name == "null" && !self.rest.starts_with('(') {
            return Ok(Accessor::Null);
        }
        self.expect("(")?;
        let value = Box::new(self.expression()?);
        if self.eat(")") {
            return Ok(Accessor::Function {
                name,
                value,
                object: None,
            });
        }
        self.expect(CURRENT_OBJECT)?;
        let object = self.expression()?;
        self.expect(OPTIONS_END)?;
        Ok(Accessor::Function {
            name,
            value,
            object: Some(Box::new(object)),
        })
    }
}

impl Accessor {
    /// Reads an accessor that the generator wrote.
    ///
    /// # Errors
    ///
    /// `LogicException` for any other text.
    pub(crate) fn parse(source: &str) -> Result<Self> {
        let mut parser = Parser { rest: source };
        let accessor = parser.expression()?;
        if parser.rest.is_empty() {
            Ok(accessor)
        } else {
            Err(Error::logic(format!(
                "Unexpected accessor end \"{}\".",
                parser.rest
            )))
        }
    }

    /// Runs the expression.
    ///
    /// # Errors
    ///
    /// What a property read or a transformer throws.
    pub(crate) fn evaluate(
        &self,
        scope: &dyn Scope,
        transformers: &dyn Transformers,
        options: &PhpArray,
    ) -> Result<Value> {
        match self {
            Self::Var(name) => Ok(scope.var(name)),
            Self::Null => Ok(Value::Null),
            Self::Property(object, name) => {
                let object = object.evaluate(scope, transformers, options)?;
                read_property(&object, name)
            }
            Self::Service { id, value, object } => {
                let value = value.evaluate(scope, transformers, options)?;
                let options =
                    with_current_object(object.evaluate(scope, transformers, options)?, options);
                match transformers.get(id) {
                    Some(Transformer::Property(t)) => t.transform(&value, &options),
                    Some(Transformer::ValueObject(t)) => t.transform(&value, &options),
                    Some(Transformer::Other(class)) => {
                        Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                            "Error",
                            format!("Call to undefined method {class}::transform()"),
                            0,
                        )))
                    }
                    None => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                        "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                        format!("You have requested a non-existent service \"{id}\"."),
                        0,
                    ))),
                }
            }
            Self::Function {
                name,
                value,
                object,
            } => {
                let mut arguments = vec![value.evaluate(scope, transformers, options)?];
                if let Some(object) = object {
                    let object = object.evaluate(scope, transformers, options)?;
                    arguments.push(Value::Array(with_current_object(object, options)));
                }
                symfony_php_classes::call(&Value::string(name.as_str()), &arguments)
                    .map_err(Error::php)
            }
        }
    }
}

/// `['_current_object' => $object] + $options`.
fn with_current_object(object: Value, options: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    out.insert("_current_object", object);
    for (key, value) in options.iter() {
        if !out.contains_key(key) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// `zend_zval_value_name()`: the type name in PHP's warnings, with
/// `true` and `false` for booleans.
fn value_name(value: &Value) -> String {
    match value {
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        other => other.debug_type(),
    }
}

/// `$object->name` from global scope; a warning and `null` on a value
/// that is not an object, as PHP reads it.
pub(crate) fn read_property(object: &Value, name: &str) -> Result<Value> {
    match object {
        Value::Object(object) => {
            php2rs_compatibility_tools::value::reflection::engine::read_property(object, name)
                .map_err(Error::php)
        }
        other => {
            php2rs_compatibility_tools::value::error_handler::trigger(
                php2rs_compatibility_tools::value::error_handler::ErrorLevel::Warning,
                format!(
                    "Attempt to read property \"{name}\" on {}",
                    value_name(other)
                ),
            )
            .map_err(Error::php)?;
            Ok(Value::Null)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Accessor;

    #[expect(
        clippy::unnecessary_box_returns,
        reason = "the nodes of an accessor hold their operands boxed"
    )]
    fn var(name: &str) -> Box<Accessor> {
        Box::new(Accessor::Var(name.to_owned()))
    }

    #[test]
    fn reads_the_generator_accessors() {
        assert_eq!(
            Accessor::Property(var("data"), "id".to_owned()),
            Accessor::parse("$data->id").unwrap()
        );
        assert_eq!(
            Accessor::Service {
                id: "App\\T'x".to_owned(),
                value: Box::new(Accessor::Property(var("value1"), "a".to_owned())),
                object: var("value1"),
            },
            Accessor::parse(
                "$transformers->get('App\\\\T\\'x')->transform($value1->a, ['_current_object' => $value1] + $options)"
            )
            .unwrap()
        );
        assert_eq!(
            Accessor::Function {
                name: "strtoupper".to_owned(),
                value: Box::new(Accessor::Function {
                    name: "App\\D::concat".to_owned(),
                    value: Box::new(Accessor::Null),
                    object: Some(var("data")),
                }),
                object: None,
            },
            Accessor::parse(
                "strtoupper(App\\D::concat(null, ['_current_object' => $data] + $options))"
            )
            .unwrap()
        );
    }
}
