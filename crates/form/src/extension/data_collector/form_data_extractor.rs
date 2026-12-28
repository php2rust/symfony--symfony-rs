//! Port of Symfony\Component\Form\Extension\DataCollector\FormDataExtractor.php.
//!
//! `spl_object_id()` of a form is its address
//! ([`object_id`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/FormDataExtractor.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_validator::constraint_violation::ViolationObject;

use super::form_data_extractor_interface::FormDataExtractorInterface;
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::data_class_type::DataClassType;
use crate::exception::{Error, error_of};
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;

/// `spl_object_id($form)`.
pub fn form_id(form: &FormRef) -> i64 {
    object_id(&**form)
}

/// `spl_object_id($view)`.
pub fn view_id(view: &FormViewRef) -> i64 {
    object_id(&**view)
}

/// `FormDataExtractor`: the default [`FormDataExtractorInterface`].
#[derive(Debug, Default, Clone, Copy)]
pub struct FormDataExtractor;

impl FormDataExtractor {
    /// `FormDataExtractor::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataExtractor";

    /// `new FormDataExtractor()`.
    pub const fn new() -> Self {
        Self
    }

    /// `buildId($form)`: recursively builds an HTML ID for a form.
    fn build_id(form: &FormRef) -> String {
        let id = form.get_name();
        match form.get_parent() {
            Some(parent) => format!("{}_{id}", Self::build_id(&parent)),
            None => id,
        }
    }
}

/// `$cause->getPrevious()` of an `\Exception`: `None` for a value that is
/// not one.
fn previous_exception(cause: &Value) -> Option<Value> {
    let object = cause.as_object()?;
    if !object.instance_of("Exception") {
        return None;
    }
    if let Some(error) = error_of(cause) {
        return Some(
            error
                .previous
                .as_deref()
                .map_or(Value::Null, Error::to_value),
        );
    }
    Some(
        object
            .call_method("getPrevious", &[])
            .and_then(Result::ok)
            .unwrap_or(Value::Null),
    )
}

impl FormDataExtractorInterface for FormDataExtractor {
    fn extract_configuration(&self, form: &FormRef) -> Result<PhpArray, Error> {
        let config = form.get_config();
        let resolved_type = config.get_type()?;
        let inner_type = resolved_type.get_inner_type();
        let mut data = PhpArray::new();
        data.insert("id", Value::from(Self::build_id(form)));
        data.insert("name", Value::from(form.get_name()));
        data.insert(
            "type_class",
            Value::from(
                inner_type
                    .as_any()
                    .downcast_ref::<DataClassType>()
                    .map_or_else(|| inner_type.class(), DataClassType::get_data_class),
            ),
        );
        data.insert("synchronized", Value::Bool(form.is_synchronized()));

        let mut passed_options = match config.get_attribute(
            "data_collector/passed_options",
            Value::Array(PhpArray::new()),
        ) {
            Value::Array(options) => options,
            _ => PhpArray::new(),
        };
        let mut resolved_options = config.get_options();
        passed_options.ksort();
        resolved_options.ksort();
        data.insert("passed_options", Value::Array(passed_options));
        data.insert("resolved_options", Value::Array(resolved_options));

        Ok(data)
    }

    fn extract_default_data(&self, form: &FormRef) -> Result<PhpArray, Error> {
        let norm = form.get_norm_data()?;
        let mut default_data = PhpArray::new();
        default_data.insert("norm", norm.clone());

        let model = form.get_data()?;
        if !model.identical(&norm) {
            default_data.insert("model", model);
        }

        let view = form.get_view_data()?;
        if !view.identical(&norm) {
            default_data.insert("view", view);
        }

        let mut data = PhpArray::new();
        data.insert("default_data", Value::Array(default_data));
        data.insert("submitted_data", Value::Array(PhpArray::new()));
        Ok(data)
    }

    fn extract_submitted_data(&self, form: &FormRef) -> Result<PhpArray, Error> {
        let norm = form.get_norm_data()?;
        let mut submitted_data = PhpArray::new();
        submitted_data.insert("norm", norm.clone());

        let view = form.get_view_data()?;
        if !view.identical(&norm) {
            submitted_data.insert("view", view);
        }

        let model = form.get_data()?;
        if !model.identical(&norm) {
            submitted_data.insert("model", model);
        }

        let mut errors = Vec::new();
        for error in form
            .get_errors(false, true)?
            .iter()
            .filter_map(|item| item.error())
        {
            let mut trace = Vec::new();
            let mut cause = error.get_cause().clone();
            while !cause.is_null() {
                if let Some(violation) = ViolationObject::of(&cause) {
                    trace.push(cause.clone());
                    cause = violation.get_cause().clone();
                    continue;
                }

                trace.push(cause.clone());
                if let Some(previous) = previous_exception(&cause) {
                    cause = previous;
                    continue;
                }

                break;
            }

            let mut error_data = PhpArray::new();
            error_data.insert("message", Value::from(error.get_message()));
            error_data.insert(
                "origin",
                error
                    .get_origin()
                    .map_or(Value::Null, |origin| Value::Int(form_id(&origin))),
            );
            error_data.insert("trace", Value::Array(PhpArray::list(trace)));
            errors.push(Value::Array(error_data));
        }

        let mut data = PhpArray::new();
        data.insert("submitted_data", Value::Array(submitted_data));
        data.insert("errors", Value::Array(PhpArray::list(errors)));
        data.insert("synchronized", Value::Bool(form.is_synchronized()));
        Ok(data)
    }

    fn extract_view_variables(&self, view: &FormViewRef) -> PhpArray {
        let vars = view.vars();
        let mut view_vars = vars.clone();
        view_vars.ksort();

        let mut data = PhpArray::new();
        data.insert("id", vars.get(&"id".into()).cloned().unwrap_or(Value::Null));
        data.insert(
            "name",
            vars.get(&"name".into()).cloned().unwrap_or(Value::Null),
        );
        data.insert("view_vars", Value::Array(view_vars));
        data
    }
}
