//! `Twig\TemplateWrapper` of the `twig` service.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use super::EnvironmentObject;

/// `Twig\TemplateWrapper`.
pub const CLASS: &str = "Twig\\TemplateWrapper";

/// A template that an [`EnvironmentObject`] loaded: each thread renders
/// it with its own environment.
#[derive(Debug)]
pub struct TemplateWrapperObject {
    environment: Arc<EnvironmentObject>,
    name: Vec<u8>,
    /// What `createTemplate()` was given, for a template of a string: no
    /// loader has it.
    string: Option<StringTemplate>,
}

/// The arguments of `createTemplate($template, $name)`.
#[derive(Debug)]
pub(super) struct StringTemplate {
    pub(super) template: Vec<u8>,
    pub(super) name: Option<Vec<u8>>,
}

impl TemplateWrapperObject {
    pub(super) const fn new(
        environment: Arc<EnvironmentObject>,
        name: Vec<u8>,
        string: Option<StringTemplate>,
    ) -> Self {
        Self {
            environment,
            name,
            string,
        }
    }

    /// `getTemplateName()`.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `render($context)`.
    ///
    /// # Errors
    ///
    /// What rendering the template throws.
    pub fn render(&self, context: PhpArray) -> Result<Vec<u8>, twig::Error> {
        self.environment.with_environment(|environment| {
            let template = match &self.string {
                Some(string) => {
                    environment.create_template(&string.template, string.name.as_deref())?
                }
                None => environment.load(&self.name)?,
            };
            template.render(environment, context)
        })
    }
}

impl PhpObject for TemplateWrapperObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["render".to_owned(), "getTemplateName".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "render" => {
                let context = match arguments.first() {
                    Some(Value::Array(context)) => context.clone(),
                    _ => PhpArray::new(),
                };
                Some(
                    self.render(context)
                        .map(|output| Value::from(PhpString::from(output)))
                        .map_err(|e| super::thrown(&e)),
                )
            }
            "gettemplatename" => Some(Ok(Value::from(PhpString::from(self.name.clone())))),
            _ => None,
        }
    }
}
