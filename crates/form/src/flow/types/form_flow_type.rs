//! Port of Symfony\Component\Form\Flow\Type\FormFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/FormFlowType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::exception::{Class as ResolverClass, Error as ResolverError};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};
use symfony_property_access::{PropertyAccess, PropertyPath};

use super::{ABSTRACT_FLOW_TYPE, expect_flow};
use crate::callable::Callable;
use crate::choice_list::factory::property_access_decorator::PropertyAccessorRef;
use crate::exception::Error;
use crate::extension::core::types::{form_type, option, resolver_error};
use crate::flow::button_flow::ButtonFlow;
use crate::flow::data_storage::{DataStorageObject, DataStorageRef, NullDataStorage};
use crate::flow::form_flow::FormFlow;
use crate::flow::form_flow_builder::FormFlowBuilder;
use crate::flow::form_flow_cursor::FormFlowCursor;
use crate::flow::step_accessor::{PropertyPathStepAccessor, StepAccessorObject};
use crate::flow::step_flow_builder::StepRef;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_config_interface::FormConfigBuilderInterface;
use crate::form_event::{FormEvent, listener};
use crate::form_events;
use crate::form_interface::{FormInterface, FormRef, form_of};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `FormFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\FormFlowType";

/// `FormFlowType`: a multistep form.
#[derive(Clone)]
pub struct FormFlowType {
    property_accessor: PropertyAccessorRef,
}

impl std::fmt::Debug for FormFlowType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFlowType").finish_non_exhaustive()
    }
}

impl Default for FormFlowType {
    fn default() -> Self {
        Self::new(None)
    }
}

impl FormFlowType {
    /// `new FormFlowType($propertyAccessor)`.
    pub fn new(property_accessor: Option<PropertyAccessorRef>) -> Self {
        Self {
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
        }
    }

    /// `onPreSubmit($event)`.
    ///
    /// # Errors
    ///
    /// None in practice.
    pub fn on_pre_submit(event: &mut FormEvent) -> Result<(), Error> {
        let button = event.get_form().get_clicked_button();

        if button
            .as_ref()
            .and_then(ButtonFlow::of)
            .is_some_and(ButtonFlow::is_clear_submission)
        {
            event.set_data(Value::Array(PhpArray::new()))?;
        }
        Ok(())
    }
}

/// `$vars[$name] ?? false` of a step.
fn flag(step: &Value, name: &str) -> bool {
    match step {
        Value::Array(vars) => vars.get(&Key::from(name)).is_some_and(Value::is_truthy),
        _ => false,
    }
}

/// The steps that are not skipped.
fn visible(steps: &PhpArray) -> PhpArray {
    let mut visible = PhpArray::new();
    for (name, step) in steps {
        if !flag(step, "is_skipped") {
            visible.insert(name.clone(), step.clone());
        }
    }
    visible
}

/// `buildStepsVars($steps, $cursor, $viewData, $level, $parentSkipped)`.
fn build_steps_vars(
    steps: &[(String, StepRef)],
    cursor: &FormFlowCursor,
    view_data: &Value,
    level: i64,
    parent_skipped: bool,
) -> Result<PhpArray, Error> {
    let mut tree = PhpArray::new();
    let mut position = 1;
    let current_index = cursor.get_step_index();

    for (index, (name, step)) in (0_i64..).zip(steps) {
        // a skipped step takes its whole subtree with it
        let is_skipped = parent_skipped || step.is_skipped(view_data)?;

        let children =
            build_steps_vars(&step.get_steps(), cursor, view_data, level + 1, is_skipped)?;
        let has_current_step_descendant = children.iter().any(|(_, child)| {
            flag(child, "is_current_step") || flag(child, "has_current_step_descendant")
        });
        let step_index = cursor.get_step_index_of(name);
        let visible_children = visible(&children);

        let mut vars = PhpArray::new();
        for (key, value) in [
            ("name", Value::from(name.as_str())),
            ("level", Value::Int(level)),
            ("index", Value::Int(index)),
            (
                "position",
                Value::Int(if is_skipped { -1 } else { position }),
            ),
            (
                "is_before_current_step",
                Value::Bool(step_index < current_index),
            ),
            (
                "is_current_step",
                Value::Bool(name == cursor.get_current_step()),
            ),
            (
                "has_current_step_descendant",
                Value::Bool(has_current_step_descendant),
            ),
            (
                "is_after_current_step",
                Value::Bool(step_index > current_index),
            ),
            ("can_be_skipped", Value::Bool(step.get_skip().is_some())),
            ("is_skipped", Value::Bool(is_skipped)),
            ("is_group", Value::Bool(step.is_group())),
            ("children", Value::Array(children)),
            ("visible_children", Value::Array(visible_children)),
        ] {
            vars.insert(Key::from(key), value);
        }
        if !is_skipped {
            position += 1;
        }

        tree.insert(Key::from_bytes(name.as_bytes()), Value::Array(vars));
    }

    Ok(tree)
}

impl FormTypeInterface for FormFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    /// `AbstractFlowType::buildForm()` and `buildFormFlow()`.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let builder = FormFlowBuilder::expect(builder, ABSTRACT_FLOW_TYPE)?;

        let data_storage: DataStorageRef = DataStorageObject::of(&option(options, "data_storage"))
            .unwrap_or_else(|| Arc::new(NullDataStorage));
        builder.set_data_storage(data_storage)?;
        if let Some(step_accessor) = StepAccessorObject::of(&option(options, "step_accessor")) {
            builder.set_step_accessor(step_accessor);
        }

        builder.add_event_listener(form_events::PRE_SUBMIT, listener(Self::on_pre_submit), -100)
    }

    /// `AbstractFlowType::buildView()` and `buildViewFlow()`.
    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let flow = expect_flow(form, ABSTRACT_FLOW_TYPE)?;
        let cursor = flow.get_cursor();
        view.set_var("cursor", cursor.value());

        let view_data = flow.get_view_data()?;
        let steps = build_steps_vars(
            &flow.flow_config().get_steps(),
            &cursor,
            &view_data,
            0,
            false,
        )?;
        let visible_steps = visible(&steps);
        view.set_var("steps", Value::Array(steps));
        view.set_var("visible_steps", Value::Array(visible_steps));
        Ok(())
    }

    /// `AbstractFlowType::finishView()`: only checks the form.
    fn finish_view(
        &self,
        _view: &FormViewRef,
        form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        expect_flow(form, ABSTRACT_FLOW_TYPE).map(|_| ())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let property_accessor = Arc::clone(&self.property_accessor);
        (|| {
            resolver
                .define("data_storage")?
                .default(Value::Null)?
                .allowed_types(&["null", crate::flow::data_storage::INTERFACE])?;

            resolver
                .define("step_accessor")?
                .default(DefaultValue::lazy(move |options| {
                    if !options.offset_exists("step_property_path")? {
                        return Err(ResolverError::new(
                            ResolverClass::MissingOptions,
                            "Option \"step_property_path\" is required.",
                        ));
                    }

                    let path = options.offset_get("step_property_path")?;
                    let path = path
                        .as_object()
                        .and_then(|object| object.downcast_ref::<PropertyPath>().cloned())
                        .ok_or_else(|| {
                            ResolverError::new(
                                ResolverClass::InvalidOptions,
                                "The option \"step_property_path\" is not a property path.",
                            )
                        })?;
                    Ok(StepAccessorObject::value(Arc::new(
                        PropertyPathStepAccessor::new(Arc::clone(&property_accessor), path),
                    )))
                }))?
                .allowed_types(&[crate::flow::step_accessor::INTERFACE])?;

            resolver
                .define("step_property_path")?
                .info("Required if the default step_accessor is being used")?
                .allowed_types(&[
                    "string",
                    "Symfony\\Component\\PropertyAccess\\PropertyPathInterface",
                ])?
                .normalize(OptionClosure::new(|_, value| {
                    let Value::String(path) = &value else {
                        return Ok(value);
                    };
                    PropertyPath::new(&path.to_string_lossy())
                        .map(PropertyPath::object)
                        .map_err(|e| ResolverError::other(e.class_name(), e.message))
                }))?;

            resolver
                .define("auto_reset")?
                .info("Whether the FormFlow will be reset automatically when it is finished")?
                .default(true)?
                .allowed_types(&["bool"])?;

            resolver.set_default(
                "validation_groups",
                Callable::new(|arguments| {
                    let step = arguments
                        .first()
                        .and_then(form_of)
                        .and_then(|form| FormFlow::of(&form).map(FormFlow::get_cursor))
                        .map(|cursor| cursor.get_current_step().to_owned());
                    Ok(Value::Array(PhpArray::list([
                        Value::from("Default"),
                        step.map_or(Value::Null, |step| Value::from(step.as_str())),
                    ])))
                })
                .to_value(),
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(form_type::CLASS.to_owned())
    }

    fn is_flow_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
