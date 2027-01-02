//! Port of Symfony\Bridge\Twig\Extension\FormExtension.php: the form
//! functions, filters, tests and the `form_theme` tag, and the field
//! helpers (`field_name()`...).
//!
//! What the compiler sees is in [`definition`]; this module has the
//! extension object and the Rust functions compiled templates call. The
//! form renderer is the environment's runtime of class
//! `Symfony\Component\Form\FormRenderer`: a
//! `FormRenderer<TwigRendererEngine>` ([`FormRendererRuntime`]).
//!
//! `field_choices()` returns an array keyed by the labels, where
//! upstream yields them from a generator: two choices with the same
//! label are one entry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/FormExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares runtimes, token parsers and extensions (Rc)"
)]

pub mod definition;
mod interpreted;

use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

pub use definition::CLASS;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use symfony_form::flow::form_flow_cursor::FormFlowCursor;
use symfony_form::form_error_iterator::{ErrorItem, errors_of};
use symfony_form::form_renderer::{FormRenderer, humanize as humanize_text};
use symfony_form::form_view::{FormViewRef, view_object, view_of};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use twig::compiler::Compiler;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::interpreter::{Interpreter, Statement};
use twig::runtime::{Call, R};
use twig::token_parser::TokenParser;
use twig::{Environment, Node, TwigCallable, named_functions};

use crate::form::{EngineError, TwigRendererEngine};
use crate::{php, php_strings};

/// `FormRenderer::class`: the runtime the form functions use.
pub const FORM_RENDERER: &str = "Symfony\\Component\\Form\\FormRenderer";

/// The form renderer of a Twig environment.
pub type FormRendererRuntime = FormRenderer<TwigRendererEngine>;

const SEARCH_AND_RENDER_BLOCK: &str =
    "Symfony\\Component\\Form\\FormRenderer::searchAndRenderBlock";
const RENDER_BLOCK: &str = "Symfony\\Component\\Form\\FormRenderer::renderBlock";
const SET_THEME: &str = "Symfony\\Component\\Form\\FormRenderer::setTheme";

/// `FormExtension`.
pub struct FormExtension {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for FormExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormExtension")
            .field("translator", &self.translator.is_some())
            .finish()
    }
}

impl FormExtension {
    /// `FormExtension::class`.
    pub const CLASS: &str = CLASS;

    /// `new FormExtension($translator)`.
    #[must_use]
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }

    /// `getFieldName($view)`.
    #[must_use]
    pub fn get_field_name(&self, view: &FormViewRef) -> Value {
        let _ = self;
        view.set_rendered();

        view.var("full_name")
    }

    /// `getFieldId($view)`.
    #[must_use]
    pub fn get_field_id(&self, view: &FormViewRef) -> Value {
        let _ = self;
        view.var("id")
    }

    /// `getFieldValue($view)`.
    #[must_use]
    pub fn get_field_value(&self, view: &FormViewRef) -> Value {
        let _ = self;
        view.var("value")
    }

    /// `getFieldLabel($view)`.
    ///
    /// # Errors
    ///
    /// What the translator throws.
    pub fn get_field_label(&self, view: &FormViewRef) -> Result<Value, Error> {
        let mut label = view.var("label");
        if matches!(label, Value::Bool(false)) {
            return Ok(Value::Null);
        }

        let label_format = view.var("label_format");
        if !label.is_truthy() && label_format.is_truthy() {
            let format = php::string(&label_format, "str_replace", 3, "subject")?;
            let id = view.var("id").to_php_string().unwrap_or_default();
            let name = view.var("name").to_php_string().unwrap_or_default();
            label = Value::from(PhpString::from(
                format
                    .to_string_lossy()
                    .replace("%id%", &id.to_string_lossy())
                    .replace("%name%", &name.to_string_lossy()),
            ));
        } else if !label.is_truthy() {
            let name = view.var("name").to_php_string().unwrap_or_default();
            label = Value::from(humanize_text(&name.to_string_lossy()));
        }

        self.create_field_translation(
            &label,
            &parameters(&view.var("label_translation_parameters")),
            &view.var("translation_domain"),
        )
    }

    /// `getFieldHelp($view)`.
    ///
    /// # Errors
    ///
    /// What the translator throws.
    pub fn get_field_help(&self, view: &FormViewRef) -> Result<Value, Error> {
        self.create_field_translation(
            &view.var("help"),
            &parameters(&view.var("help_translation_parameters")),
            &view.var("translation_domain"),
        )
    }

    /// `getFieldErrors($view)`: the messages of the view's errors.
    #[must_use]
    pub fn get_field_errors(&self, view: &FormViewRef) -> Vec<String> {
        let _ = self;
        errors_of(&view.var("errors")).map_or_else(Vec::new, |errors| {
            errors
                .iter()
                .filter_map(|item| match item {
                    ErrorItem::Error(error) => Some(error.get_message().to_owned()),
                    ErrorItem::Iterator(_) => None,
                })
                .collect()
        })
    }

    /// `getFieldChoices($view)`.
    ///
    /// # Errors
    ///
    /// What the translator throws.
    pub fn get_field_choices(&self, view: &FormViewRef) -> Result<PhpArray, Error> {
        self.create_field_choices_list(&view.var("choices"), &view.var("choice_translation_domain"))
    }

    /// `$view->vars['cursor'] ?? null`: the cursor of a flow's view.
    fn form_flow_cursor(view: &FormViewRef) -> Option<FormFlowCursor> {
        FormFlowCursor::of(&view.var("cursor"))
    }

    /// `getFormFlowTotalSteps($view)`.
    #[must_use]
    pub fn get_form_flow_total_steps(&self, view: &FormViewRef) -> Option<usize> {
        let _ = self;
        Self::form_flow_cursor(view).map(|cursor| cursor.get_total_steps())
    }

    /// `getFormFlowSteps($view)`.
    #[must_use]
    pub fn get_form_flow_steps(&self, view: &FormViewRef) -> Option<Vec<String>> {
        let _ = self;
        Self::form_flow_cursor(view).map(|cursor| cursor.get_steps().to_vec())
    }

    /// `getFormFlowCurrentStep($view)`.
    #[must_use]
    pub fn get_form_flow_current_step(&self, view: &FormViewRef) -> Option<String> {
        let _ = self;
        Self::form_flow_cursor(view).map(|cursor| cursor.get_current_step().to_owned())
    }

    /// `getFormFlowStepIndex($view)`.
    #[must_use]
    pub fn get_form_flow_step_index(&self, view: &FormViewRef) -> Option<usize> {
        let _ = self;
        Self::form_flow_cursor(view).map(|cursor| cursor.get_step_index())
    }

    /// `getFormFlowNextStep($view)`.
    #[must_use]
    pub fn get_form_flow_next_step(&self, view: &FormViewRef) -> Option<String> {
        let _ = self;
        Self::form_flow_cursor(view).and_then(|cursor| cursor.get_next_step())
    }

    /// `getFormFlowPreviousStep($view)`.
    #[must_use]
    pub fn get_form_flow_previous_step(&self, view: &FormViewRef) -> Option<String> {
        let _ = self;
        Self::form_flow_cursor(view).and_then(|cursor| cursor.get_previous_step())
    }

    /// `getFormFlowFirstStep($view)`.
    ///
    /// # Errors
    ///
    /// When the flow has no steps.
    pub fn get_form_flow_first_step(&self, view: &FormViewRef) -> Result<Option<String>, Error> {
        let _ = self;
        Self::form_flow_cursor(view)
            .map(|cursor| {
                let step = cursor.get_first_step().map_err(EngineError::from)?;
                Ok(step.to_owned())
            })
            .transpose()
    }

    /// `getFormFlowLastStep($view)`.
    ///
    /// # Errors
    ///
    /// When the flow has no steps.
    pub fn get_form_flow_last_step(&self, view: &FormViewRef) -> Result<Option<String>, Error> {
        let _ = self;
        Self::form_flow_cursor(view)
            .map(|cursor| {
                let step = cursor.get_last_step().map_err(EngineError::from)?;
                Ok(step.to_owned())
            })
            .transpose()
    }

    /// `isFormFlowFirstStep($view)`.
    ///
    /// # Errors
    ///
    /// When the flow has no steps.
    pub fn is_form_flow_first_step(&self, view: &FormViewRef) -> Result<bool, Error> {
        let _ = self;
        Self::form_flow_cursor(view).map_or(Ok(false), |cursor| {
            Ok(cursor.is_first_step().map_err(EngineError::from)?)
        })
    }

    /// `isFormFlowLastStep($view)`.
    #[must_use]
    pub fn is_form_flow_last_step(&self, view: &FormViewRef) -> bool {
        let _ = self;
        Self::form_flow_cursor(view).is_some_and(|cursor| cursor.is_last_step())
    }

    /// `canFormFlowMoveBack($view)`.
    ///
    /// # Errors
    ///
    /// When the flow has no steps.
    pub fn can_form_flow_move_back(&self, view: &FormViewRef) -> Result<bool, Error> {
        let _ = self;
        Self::form_flow_cursor(view).map_or(Ok(false), |cursor| {
            Ok(cursor.can_move_back().map_err(EngineError::from)?)
        })
    }

    /// `canFormFlowMoveNext($view)`.
    #[must_use]
    pub fn can_form_flow_move_next(&self, view: &FormViewRef) -> bool {
        let _ = self;
        Self::form_flow_cursor(view).is_some_and(|cursor| cursor.can_move_next())
    }

    /// `createFieldChoicesList($choices, $translationDomain)`.
    fn create_field_choices_list(
        &self,
        choices: &Value,
        translation_domain: &Value,
    ) -> Result<PhpArray, Error> {
        let mut list = PhpArray::new();
        for choice in iterate(choices)? {
            let Some(object) = choice.as_object() else {
                continue;
            };
            if let Some(group) = object.downcast_ref::<ChoiceGroupView>() {
                let translatable_label = self.create_field_translation(
                    &group.label,
                    &PhpArray::new(),
                    translation_domain,
                )?;
                let nested = self.create_field_choices_list(
                    &Value::from(group.choices.clone()),
                    translation_domain,
                )?;
                list.insert(array_key(&translatable_label), Value::from(nested));

                continue;
            }

            let Some(choice) = object.downcast_ref::<ChoiceView>() else {
                continue;
            };
            let translatable_label = self.create_field_translation(
                &choice.label,
                &choice.label_translation_parameters,
                translation_domain,
            )?;
            list.insert(
                array_key(&translatable_label),
                Value::String(choice.value.clone()),
            );
        }
        Ok(list)
    }

    /// `createFieldTranslation($value, $parameters, $domain)`.
    fn create_field_translation(
        &self,
        value: &Value,
        parameters: &PhpArray,
        domain: &Value,
    ) -> Result<Value, Error> {
        let translator = match &self.translator {
            Some(translator) if value.is_truthy() && !matches!(domain, Value::Bool(false)) => {
                translator
            }
            _ => {
                return Ok(match value {
                    Value::Null => Value::Null,
                    other => {
                        Value::String(php::string(other, "createFieldTranslation", 1, "value")?)
                    }
                });
            }
        };
        if let Some(translatable) = TranslatableMessage::of(value) {
            return Ok(Value::String(
                translatable.trans(translator.as_ref(), None)?,
            ));
        }

        let message = php::string(value, "createFieldTranslation", 1, "value")?;
        let domain = match domain {
            Value::Null => None,
            other => Some(
                php::string(other, "createFieldTranslation", 3, "domain")?
                    .to_string_lossy()
                    .into_owned(),
            ),
        };
        Ok(Value::String(translator.trans(
            Some(message.as_bytes()),
            parameters,
            domain.as_deref(),
            None,
        )?))
    }
}

/// `$value ?: []` for translation parameters.
fn parameters(value: &Value) -> PhpArray {
    match value {
        Value::Array(parameters) => parameters.clone(),
        _ => PhpArray::new(),
    }
}

/// A label as an array key (`yield $label => ...`).
fn array_key(label: &Value) -> Key {
    Key::from_bytes(label.to_php_string().unwrap_or_default().as_bytes())
}

/// The values of an iterable.
fn iterate(value: &Value) -> Result<Vec<Value>, Error> {
    match value {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => match object.traverse() {
            Some(items) => Ok(items?.into_iter().map(|(_, v)| v).collect()),
            None => Ok(Vec::new()),
        },
        _ => Ok(Vec::new()),
    }
}

impl Default for FormExtension {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Extension for FormExtension {
    fn name(&self) -> &str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::form_extension",
            crate::extension::form_extension,
            [
                search_and_render_block,
                render_block_form,
                render_block_form_start,
                render_block_form_end,
                csrf_token,
                form_parent,
                humanize,
                form_encode_currency,
                is_selected_choice,
                is_root_form,
                field_name,
                field_id,
                field_value,
                field_label,
                field_help,
                field_errors,
                field_choices,
                form_flow_total_steps,
                form_flow_steps,
                form_flow_step_index,
                form_flow_current_step,
                form_flow_next_step,
                form_flow_previous_step,
                form_flow_first_step,
                form_flow_last_step,
                form_flow_is_first_step,
                form_flow_is_last_step,
                form_flow_can_move_next,
                form_flow_can_move_back
            ]
        )
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        definition::token_parsers()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        definition::tests()
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        definition::compile_statement(compiler, node)
    }

    fn interpret_statement(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Statement, Error> {
        interpreted::statement(interpreter, node)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The form renderer runtime of an environment.
///
/// # Errors
///
/// What loading the runtime throws.
pub fn renderer(env: &Environment) -> Result<Rc<FormRendererRuntime>, Error> {
    env.runtime_of::<FormRendererRuntime>(FORM_RENDERER)
}

fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&FormExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension = crate::service::extension_of::<FormExtension>(call.env, CLASS)?;
    let extension = &*extension;
    f(extension)
}

/// A `FormView $view` parameter.
fn view_argument(
    value: Option<&Value>,
    method: &str,
    position: usize,
    name: &str,
) -> Result<FormViewRef, Error> {
    let value = value.unwrap_or(&Value::Null);
    view_of(value).ok_or_else(|| {
        php::type_error(
            method,
            position,
            name,
            "Symfony\\Component\\Form\\FormView",
            value,
        )
    })
}

/// An `array $variables = []` parameter (`null`: not given).
fn variables_argument(
    value: Option<&Value>,
    method: &str,
    position: usize,
) -> Result<PhpArray, Error> {
    match value {
        None | Some(Value::Null) => Ok(PhpArray::new()),
        Some(value) => php::array(value, method, position, "variables"),
    }
}

/// What a `SearchAndRenderBlockNode` compiles to: `searchAndRenderBlock()`
/// of the view and the suffix, with the variables, plus the variables
/// given at run time, plus `['label' => $label]` for a label expression
/// that is not empty.
///
/// # Errors
///
/// The `TypeError`s of the arguments, and what rendering throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn search_and_render_block(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let view = view_argument(arguments.first(), SEARCH_AND_RENDER_BLOCK, 1, "view")?;
    let suffix = arguments
        .get(1)
        .and_then(Value::to_php_string)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut variables = variables_argument(arguments.get(2), SEARCH_AND_RENDER_BLOCK, 3)?;
    if let Some(runtime_variables) = arguments.get(3).filter(|v| !matches!(v, Value::Null)) {
        let runtime_variables =
            php::array(runtime_variables, SEARCH_AND_RENDER_BLOCK, 3, "variables")?;
        variables.union(&runtime_variables);
    }
    if arguments.get(5).is_some_and(Value::is_truthy) {
        let label = arguments.get(4).cloned().unwrap_or_default();
        if !twig::runtime::core::test_empty_value(call.env, &label)? {
            let mut with_label = PhpArray::new();
            with_label.insert(Key::from_bytes(b"label"), label);
            variables.union(&with_label);
        }
    }
    let html = renderer(call.env)?.search_and_render_block(&view, &suffix, variables)?;
    Ok(Value::from(html))
}

fn render_block(call: &Call<'_>, arguments: &[Value], block_name: &str) -> R {
    let view = view_argument(arguments.first(), RENDER_BLOCK, 1, "view")?;
    let variables = variables_argument(arguments.get(1), RENDER_BLOCK, 3)?;
    let html = renderer(call.env)?.render_block(&view, block_name, variables)?;
    Ok(Value::from(html))
}

/// The `form()` function.
///
/// # Errors
///
/// The `TypeError`s of the arguments, and what rendering throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_block_form(call: &Call<'_>, arguments: Vec<Value>) -> R {
    render_block(call, &arguments, "form")
}

/// The `form_start()` function.
///
/// # Errors
///
/// The `TypeError`s of the arguments, and what rendering throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_block_form_start(call: &Call<'_>, arguments: Vec<Value>) -> R {
    render_block(call, &arguments, "form_start")
}

/// The `form_end()` function.
///
/// # Errors
///
/// The `TypeError`s of the arguments, and what rendering throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_block_form_end(call: &Call<'_>, arguments: Vec<Value>) -> R {
    render_block(call, &arguments, "form_end")
}

/// `FormThemeNode`: `setTheme($form, $resources, $useDefaultThemes)`.
///
/// # Errors
///
/// A `TypeError` for a value that is not a view, and what the engine
/// throws.
pub fn set_theme(
    env: &Environment,
    form: &Value,
    resources: Value,
    use_default_themes: bool,
) -> Result<(), Error> {
    let view = view_argument(Some(form), SET_THEME, 1, "view")?;
    renderer(env)?.set_theme(&view, resources, use_default_themes)?;
    Ok(())
}

/// The `csrf_token()` function: `renderCsrfToken($tokenId)`.
///
/// # Errors
///
/// The renderer's `BadMethodCallException` (no CSRF token manager).
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn csrf_token(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let token_id = php::string(
        arguments.first().unwrap_or(&Value::Null),
        "Symfony\\Component\\Form\\FormRenderer::renderCsrfToken",
        1,
        "tokenId",
    )?;
    let token = renderer(call.env)?
        .render_csrf_token(&token_id.to_string_lossy())
        .map_err(EngineError::from)?;
    Ok(Value::from(token))
}

/// The `form_parent()` function: `twig_get_form_parent($formView)`.
///
/// # Errors
///
/// A `TypeError` for a value that is not a view.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn form_parent(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let view = view_argument(
        arguments.first(),
        "Symfony\\Bridge\\Twig\\Extension\\twig_get_form_parent",
        1,
        "formView",
    )?;
    Ok(view
        .parent()
        .map_or(Value::Null, |parent| view_object(&parent)))
}

macro_rules! field_function {
    ($(#[$doc:meta] $name:ident => $method:literal, |$extension:ident, $view:ident| $body:expr;)*) => {
        $(
            #[$doc]
            ///
            /// # Errors
            ///
            /// A `TypeError` for a value that is not a view, and what the
            /// translator throws.
            pub fn $name(call: &Call<'_>, arguments: Vec<Value>) -> R {
                let $view = view_argument(
                    arguments.first(),
                    concat!("Symfony\\Bridge\\Twig\\Extension\\FormExtension::", $method),
                    1,
                    "view",
                )?;
                with_extension(call, |$extension| $body)
            }
        )*
    };
}

field_function! {
    /// The `field_name()` function.
    field_name => "getFieldName", |extension, view| Ok(extension.get_field_name(&view));
    /// The `field_id()` function.
    field_id => "getFieldId", |extension, view| Ok(extension.get_field_id(&view));
    /// The `field_value()` function.
    field_value => "getFieldValue", |extension, view| Ok(extension.get_field_value(&view));
    /// The `field_label()` function.
    field_label => "getFieldLabel", |extension, view| extension.get_field_label(&view);
    /// The `field_help()` function.
    field_help => "getFieldHelp", |extension, view| extension.get_field_help(&view);
    /// The `field_errors()` function.
    field_errors => "getFieldErrors", |extension, view| Ok(Value::from(PhpArray::list(
        extension.get_field_errors(&view).into_iter().map(Value::from),
    )));
    /// The `field_choices()` function.
    field_choices => "getFieldChoices", |extension, view| extension.get_field_choices(&view).map(Value::from);
    /// The `form_flow_total_steps()` function.
    form_flow_total_steps => "getFormFlowTotalSteps", |extension, view| Ok(optional_count(extension.get_form_flow_total_steps(&view)));
    /// The `form_flow_steps()` function.
    form_flow_steps => "getFormFlowSteps", |extension, view| Ok(extension.get_form_flow_steps(&view).map_or(Value::Null, |steps| {
        Value::from(PhpArray::list(steps.into_iter().map(Value::from)))
    }));
    /// The `form_flow_step_index()` function.
    form_flow_step_index => "getFormFlowStepIndex", |extension, view| Ok(optional_count(extension.get_form_flow_step_index(&view)));
    /// The `form_flow_current_step()` function.
    form_flow_current_step => "getFormFlowCurrentStep", |extension, view| Ok(optional_step(extension.get_form_flow_current_step(&view)));
    /// The `form_flow_next_step()` function.
    form_flow_next_step => "getFormFlowNextStep", |extension, view| Ok(optional_step(extension.get_form_flow_next_step(&view)));
    /// The `form_flow_previous_step()` function.
    form_flow_previous_step => "getFormFlowPreviousStep", |extension, view| Ok(optional_step(extension.get_form_flow_previous_step(&view)));
    /// The `form_flow_first_step()` function.
    form_flow_first_step => "getFormFlowFirstStep", |extension, view| extension.get_form_flow_first_step(&view).map(optional_step);
    /// The `form_flow_last_step()` function.
    form_flow_last_step => "getFormFlowLastStep", |extension, view| extension.get_form_flow_last_step(&view).map(optional_step);
    /// The `form_flow_is_first_step()` function.
    form_flow_is_first_step => "isFormFlowFirstStep", |extension, view| extension.is_form_flow_first_step(&view).map(Value::Bool);
    /// The `form_flow_is_last_step()` function.
    form_flow_is_last_step => "isFormFlowLastStep", |extension, view| Ok(Value::Bool(extension.is_form_flow_last_step(&view)));
    /// The `form_flow_can_move_next()` function.
    form_flow_can_move_next => "canFormFlowMoveNext", |extension, view| Ok(Value::Bool(extension.can_form_flow_move_next(&view)));
    /// The `form_flow_can_move_back()` function.
    form_flow_can_move_back => "canFormFlowMoveBack", |extension, view| extension.can_form_flow_move_back(&view).map(Value::Bool);
}

/// A `?int` return value.
fn optional_count(count: Option<usize>) -> Value {
    count.map_or(Value::Null, |count| {
        Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
    })
}

/// A `?string` return value.
fn optional_step(step: Option<String>) -> Value {
    step.map_or(Value::Null, Value::from)
}

/// The `humanize` filter: `FormRenderer::humanize($text)`.
///
/// # Errors
///
/// A `TypeError` for a value that is not a string.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn humanize(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let text = php::string(
        arguments.first().unwrap_or(&Value::Null),
        "Symfony\\Component\\Form\\FormRenderer::humanize",
        1,
        "text",
    )?;
    Ok(Value::from(humanize_text(&text.to_string_lossy())))
}

/// The `form_encode_currency` filter: `FormRenderer::encodeCurrency($env,
/// $text, $widget)`. For a charset other than UTF-8 the text is
/// `htmlentities()`-encoded and both strings are converted to the charset.
///
/// # Errors
///
/// The `TypeError`s of the arguments, and `iconv()`'s refusal of the
/// charset or of a character it cannot hold (PHP's `false`, here a
/// `LogicException`).
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn form_encode_currency(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Component\\Form\\FormRenderer::encodeCurrency";
    let text = php::string(arguments.first().unwrap_or(&Value::Null), METHOD, 2, "text")?;
    let widget = match arguments.get(1) {
        None => PhpString::from(""),
        Some(widget) => php::string(widget, METHOD, 3, "widget")?,
    };
    let charset = call.charset().to_vec();
    let charset = charset.as_slice();
    let (text, widget) = if charset == b"UTF-8".as_slice() {
        (
            twig::runtime::escaper::html(text.as_bytes()),
            widget.as_bytes().to_vec(),
        )
    } else {
        let iconv = |string: &[u8]| {
            php_strings::iconv_from_utf8(charset, string).ok_or_else(|| {
                Error::logic(format!(
                    "iconv(): cannot convert the string from UTF-8 to {}.",
                    String::from_utf8_lossy(charset)
                ))
            })
        };
        (
            iconv(&php_strings::htmlentities(text.as_bytes()))?,
            iconv(widget.as_bytes())?,
        )
    };
    let encoded = replace(&text, b"{{ widget }}", &widget);
    Ok(Value::String(PhpString::from(encoded)))
}

/// `str_replace($search, $replace, $subject)` on bytes.
fn replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(position) = rest.windows(search.len()).position(|w| w == search) {
        out.extend_from_slice(&rest[..position]);
        out.extend_from_slice(replace);
        rest = &rest[position + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// The `selectedchoice` test: `twig_is_selected_choice($choice,
/// $selectedValue)`.
///
/// # Errors
///
/// A `TypeError` for a choice that is not a `ChoiceView`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn is_selected_choice(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    twig_is_selected_choice(
        arguments.first().unwrap_or(&Value::Null),
        arguments.get(1).unwrap_or(&Value::Null),
    )
    .map(Value::Bool)
}

/// `twig_is_selected_choice($choice, $selectedValue)`: whether the
/// value of a `ChoiceView` is the selected value, or one of them.
///
/// # Errors
///
/// A `TypeError` for a choice that is not a `ChoiceView`, or a selected
/// value that is not an array, a string or `null`.
pub fn twig_is_selected_choice(choice: &Value, selected: &Value) -> Result<bool, Error> {
    const FUNCTION: &str = "Symfony\\Bridge\\Twig\\Extension\\twig_is_selected_choice";
    let Some(choice_view) = choice
        .as_object()
        .and_then(|o| o.downcast_ref::<ChoiceView>())
    else {
        return Err(php::type_error(
            FUNCTION,
            1,
            "choice",
            ChoiceView::CLASS,
            choice,
        ));
    };
    let value = Value::String(choice_view.value.clone());
    Ok(match selected {
        Value::Array(selected) => selected.values().any(|v| v.identical(&value)),
        Value::String(_) | Value::Null => selected.identical(&value),
        other => {
            return Err(php::type_error(
                FUNCTION,
                2,
                "selectedValue",
                "array|string|null",
                other,
            ));
        }
    })
}

/// The `rootform` test: `twig_is_root_form($formView)`.
///
/// # Errors
///
/// A `TypeError` for a value that is not a view.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn is_root_form(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    twig_is_root_form(arguments.first().unwrap_or(&Value::Null)).map(Value::Bool)
}

/// `twig_is_root_form($formView)`: whether the view has no parent.
///
/// # Errors
///
/// A `TypeError` for a value that is not a view.
pub fn twig_is_root_form(view: &Value) -> Result<bool, Error> {
    let view = view_argument(
        Some(view),
        "Symfony\\Bridge\\Twig\\Extension\\twig_is_root_form",
        1,
        "formView",
    )?;
    Ok(view.parent().is_none())
}
