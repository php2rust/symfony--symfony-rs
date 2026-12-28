//! Port of Symfony\Component\Mailer\RemoteTemplate.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer RemoteTemplate.php

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};

/// The reference and variables of a template hosted by a mail provider
/// (`final class RemoteTemplate`).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteTemplate {
    reference: String,
    variables: PhpArray,
}

impl RemoteTemplate {
    /// `RemoteTemplate::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\RemoteTemplate";

    /// `new RemoteTemplate($reference, $variables)`: the provider's
    /// reference of the template (an id, a uuid, a name or an alias) and
    /// the variables it renders the template with.
    pub fn new(reference: impl Into<String>, variables: PhpArray) -> Self {
        Self {
            reference: reference.into(),
            variables,
        }
    }

    /// `getReference()`.
    pub fn get_reference(&self) -> &str {
        &self.reference
    }

    /// `getVariables()`.
    pub fn get_variables(&self) -> &PhpArray {
        &self.variables
    }

    /// The object that `unserialize()` makes of the private properties.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the signature of the class table's constructors"
    )]
    pub(crate) fn from_properties(properties: PhpArray) -> Result<Object, Thrown> {
        let property = |name: &str| {
            properties
                .get(&Key::from(private_name(name).as_str()))
                .or_else(|| properties.get(&Key::from(name)))
        };
        let type_error = |name: &str, ty: &str, value: &Value| {
            Thrown::new(
                "TypeError",
                format!(
                    "Cannot assign {} to property {}::${name} of type {ty}",
                    value.value_name(),
                    Self::CLASS
                ),
                0,
            )
        };
        let reference = match property("reference") {
            Some(Value::String(reference)) => reference.to_string_lossy().into_owned(),
            Some(other) => return Err(type_error("reference", "string", other)),
            None => String::new(),
        };
        let variables = match property("variables") {
            Some(Value::Array(variables)) => variables.clone(),
            Some(other) => return Err(type_error("variables", "array", other)),
            None => PhpArray::new(),
        };
        Ok(php2rs_compatibility_tools::value::value::new_object(
            Self::new(reference, variables),
        ))
    }
}

/// The name of a private property in the serialized form.
fn private_name(name: &str) -> String {
    format!("\0{}\0{name}", RemoteTemplate::CLASS)
}

impl PhpObject for RemoteTemplate {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private_name("reference").as_str(),
            Value::from(self.reference.as_str()),
        );
        properties.insert(
            private_name("variables").as_str(),
            Value::Array(self.variables.clone()),
        );
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "getReference", "getVariables"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getreference" => Some(Ok(Value::from(self.reference.as_str()))),
            "getvariables" => Some(Ok(Value::Array(self.variables.clone()))),
            _ => None,
        }
    }
}
