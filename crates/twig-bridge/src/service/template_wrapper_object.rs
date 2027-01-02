//! `Twig\TemplateWrapper` of the `twig` service.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::Environment;
use twig::template::TemplateWrapper;

use super::{EnvironmentObject, SourceObject};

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
        self.with_template(|environment, template| template.render(environment, context))
    }

    /// Calls `action` with the environment of this thread and its template.
    fn with_template<R>(
        &self,
        action: impl FnOnce(&Environment, &TemplateWrapper) -> Result<R, twig::Error>,
    ) -> Result<R, twig::Error> {
        self.environment.with_environment(|environment| {
            let template = match &self.string {
                Some(string) => {
                    environment.create_template(&string.template, string.name.as_deref())?
                }
                None => environment.load(&self.name)?,
            };
            action(environment, &template)
        })
    }
}

/// The methods [`TemplateWrapperObject`] answers.
const METHODS: [&str; 7] = [
    "render",
    "hasBlock",
    "getBlockNames",
    "renderBlock",
    "getSourceContext",
    "getTemplateName",
    "getDefaultEscapeStrategy",
];

fn text(text: impl Into<Vec<u8>>) -> Value {
    Value::from(PhpString::from(text.into()))
}

impl PhpObject for TemplateWrapperObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let context = |index: usize| match arguments.get(index) {
            Some(Value::Array(context)) => context.clone(),
            _ => PhpArray::new(),
        };
        let block = || {
            let name = arguments.first().and_then(Value::to_php_string);
            name.unwrap_or_default()
        };
        let result = match name.to_ascii_lowercase().as_str() {
            "render" => self.render(context(0)).map(text),
            "hasblock" => self
                .with_template(|environment, template| {
                    template.has_block(environment, block().as_bytes(), context(1))
                })
                .map(Value::Bool),
            "getblocknames" => self
                .with_template(|environment, template| {
                    template.block_names(environment, context(0))
                })
                .map(|names| PhpArray::list(names.into_iter().map(text)).into()),
            "renderblock" => self
                .with_template(|environment, template| {
                    template.render_block(environment, block().as_bytes(), context(1))
                })
                .map(text),
            "getsourcecontext" => self.with_template(|environment, template| {
                let template = template.unwrap_template(environment)?;
                Ok(SourceObject::value(template.source_context()))
            }),
            "gettemplatename" => Ok(text(self.name.clone())),
            "getdefaultescapestrategy" => self
                .with_template(|environment, template| {
                    template.default_escape_strategy(environment)
                })
                .map(|strategy| strategy.map_or(Value::Bool(false), text)),
            _ => return None,
        };
        Some(result.map_err(|error| super::thrown(&error)))
    }
}
