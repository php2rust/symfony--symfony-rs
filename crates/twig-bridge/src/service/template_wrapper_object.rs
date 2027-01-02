//! `Twig\TemplateWrapper` of the `twig` service, and the `Twig\Template`
//! that its `unwrap()` gives.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use twig::Environment;
use twig::template::{Blocks, Template, TemplateWrapper};

use super::{EnvironmentObject, SourceObject};

/// `Twig\TemplateWrapper`.
pub const CLASS: &str = "Twig\\TemplateWrapper";

/// `Twig\Template`.
pub const TEMPLATE_CLASS: &str = "Twig\\Template";

/// A template that an [`EnvironmentObject`] loaded: each thread renders
/// it with its own environment.
#[derive(Debug, Clone)]
pub struct TemplateWrapperObject {
    environment: Arc<EnvironmentObject>,
    name: Vec<u8>,
    /// What `createTemplate()` was given, for a template of a string: no
    /// loader has it.
    string: Option<StringTemplate>,
}

/// The arguments of `createTemplate($template, $name)`.
#[derive(Debug, Clone)]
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

    /// `isOwnedBy($env)`.
    #[must_use]
    pub fn is_owned_by(&self, environment: &Value) -> bool {
        EnvironmentObject::of(environment)
            .is_some_and(|environment| Arc::ptr_eq(&environment, &self.environment))
    }

    /// `unwrap($env)`.
    fn unwrap(&self, environment: Option<&Value>) -> Result<Value, twig::Error> {
        match environment {
            None | Some(Value::Null) => trigger_deprecation(
                b"twig/twig",
                b"3.30",
                b"Calling \"Twig\\TemplateWrapper::unwrap()\" without arguments is deprecated, pass the Twig environment instead.",
            ),
            Some(environment) if !self.is_owned_by(environment) => {
                let message = format!(
                    "A \"{CLASS}\" can only be used with the \"Twig\\Environment\" that created it."
                );
                return Err(twig::Error::runtime(message, -1, None));
            }
            Some(_) => {}
        }
        Ok(Value::new_object(TemplateObject(self.clone())))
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
const METHODS: [&str; 9] = [
    "render",
    "hasBlock",
    "getBlockNames",
    "renderBlock",
    "getSourceContext",
    "getTemplateName",
    "getDefaultEscapeStrategy",
    "isOwnedBy",
    "unwrap",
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
            "isownedby" => Ok(arguments
                .first()
                .is_some_and(|environment| self.is_owned_by(environment))
                .into()),
            "unwrap" => self.unwrap(arguments.first()),
            _ => return None,
        };
        Some(result.map_err(|error| super::thrown(&error)))
    }
}

/// `Twig\Template`: the template of a [`TemplateWrapperObject`]. Its blocks
/// do not get the globals of the environment. In PHP it has a class of its
/// own (`__TwigTemplate_...`).
#[derive(Debug)]
struct TemplateObject(TemplateWrapperObject);

impl TemplateObject {
    fn with_template<R>(
        &self,
        action: impl FnOnce(&Environment, &Template) -> Result<R, twig::Error>,
    ) -> Result<R, twig::Error> {
        self.0.with_template(|environment, template| {
            action(environment, &*template.unwrap_template(environment)?)
        })
    }
}

/// The methods that a [`TemplateObject`] has with the arguments of its
/// wrapper.
const SHARED: [&str; 5] = [
    "render",
    "getSourceContext",
    "getTemplateName",
    "getDefaultEscapeStrategy",
    "isOwnedBy",
];

/// The methods of its own.
const OWN: [&str; 5] = [
    "hasBlock",
    "getBlockNames",
    "renderBlock",
    "isTraitable",
    "unwrap",
];

impl PhpObject for TemplateObject {
    fn class(&self) -> &str {
        TEMPLATE_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let methods = SHARED.iter().chain(&OWN);
        methods.map(|&method| method.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if SHARED
            .iter()
            .any(|shared| shared.eq_ignore_ascii_case(name))
        {
            return self.0.call_method(name, arguments);
        }
        let context = |index: usize| {
            let context = arguments.get(index).and_then(Value::as_array);
            context.cloned().unwrap_or_default()
        };
        let block = arguments.first().and_then(Value::to_php_string);
        let block = block.unwrap_or_default();
        let none = Blocks::new();
        let result = match name.to_ascii_lowercase().as_str() {
            "hasblock" => self
                .with_template(|environment, template| {
                    template.has_block(environment, block.as_bytes(), &context(1), &none)
                })
                .map(Value::Bool),
            "getblocknames" => self
                .with_template(|environment, template| {
                    template.block_names(environment, &context(0), &none)
                })
                .map(|names| PhpArray::list(names.into_iter().map(text)).into()),
            "renderblock" => self
                .with_template(|environment, template| {
                    template.render_block(environment, block.as_bytes(), context(1), &none, true)
                })
                .map(text),
            "istraitable" => self
                .with_template(|_, template| Ok(template.is_traitable()))
                .map(Value::Bool),
            "unwrap" => Ok(Value::new_object(Self(self.0.clone()))),
            _ => return None,
        };
        Some(result.map_err(|error| super::thrown(&error)))
    }
}
