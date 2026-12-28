//! Port of Symfony\Bridge\Twig\Attribute\Template.php: the controller
//! attribute that renders the controller's result with a template.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Attribute/Template.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `Symfony\Bridge\Twig\Attribute\Template`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Attribute\\Template";

/// `#[Template($template, $vars, $stream, $block)]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Template {
    /// The name of the template to render.
    #[expect(clippy::struct_field_names, reason = "upstream's property name")]
    pub template: String,
    /// The controller method arguments to pass to the template.
    pub vars: Option<Vec<String>>,
    /// Enables streaming the template.
    pub stream: bool,
    /// The name of the block to use in the template.
    pub block: Option<String>,
}

impl Template {
    /// `new Template($template)`.
    #[must_use]
    pub fn new(template: &str) -> Self {
        Self {
            template: template.to_owned(),
            ..Self::default()
        }
    }

    /// The attribute object.
    #[must_use]
    pub fn value(self) -> Value {
        Value::new_object(TemplateObject(self))
    }
}

/// The attribute as a PHP object.
#[derive(Debug)]
pub struct TemplateObject(pub Template);

impl TemplateObject {
    /// The attribute in `value`, if it holds one.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Template> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.0)
    }
}

impl PhpObject for TemplateObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("template", Value::from(self.0.template.as_str()));
        properties.insert(
            "vars",
            self.0.vars.as_ref().map_or(Value::Null, |vars| {
                Value::Array(PhpArray::list(vars.iter().map(|v| Value::from(v.as_str()))))
            }),
        );
        properties.insert("stream", Value::Bool(self.0.stream));
        properties.insert(
            "block",
            self.0
                .block
                .as_ref()
                .map_or(Value::Null, |block| Value::from(block.as_str())),
        );
        properties
    }
}
