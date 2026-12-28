//! Port of Symfony\Component\Form\Flow\Type\ButtonFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/ButtonFlowType.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::types::{resolver_error, submit_type};
use crate::flow::form_flow_cursor::FormFlowCursor;
use crate::form_type_interface::FormTypeInterface;

/// `ButtonFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\ButtonFlowType";

/// `ButtonFlowType`: a submit button with a callable handler for a form
/// flow.
#[derive(Debug, Default, Clone, Copy)]
pub struct ButtonFlowType;

impl FormTypeInterface for ButtonFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver
                .define("handler")?
                .info("The callable that will be called when this button is clicked")?
                .required()?
                .allowed_types(&["callable"])?;

            resolver
                .define("include_if")?
                .info("Decide whether to include this button in the current form")?
                .default(Value::Null)?
                .allowed_types(&["null", "array", "callable"])?
                .normalize(OptionClosure::new(|_, value| {
                    if let Value::Array(steps) = &value {
                        let steps = steps.clone();
                        return Ok(Callable::new(move |arguments| {
                            let current = arguments
                                .first()
                                .and_then(FormFlowCursor::of)
                                .map(|cursor| cursor.get_current_step().to_owned());
                            Ok(Value::Bool(current.is_some_and(|current| {
                                steps
                                    .values()
                                    .any(|step| step.identical(&Value::from(current.as_str())))
                            })))
                        })
                        .to_value());
                    }

                    Ok(value)
                }))?;

            resolver
                .define("clear_submission")?
                .info("Whether the submitted data will be cleared when this button is clicked")?
                .default(false)?
                .allowed_types(&["bool"])?;

            resolver.set_default(
                "validate",
                DefaultValue::lazy(|options| {
                    Ok(Value::Bool(
                        !options.offset_get("clear_submission")?.is_truthy(),
                    ))
                }),
            )?;

            resolver.set_default(
                "validation_groups",
                DefaultValue::lazy(|options| {
                    Ok(if options.offset_get("clear_submission")?.is_truthy() {
                        Value::Bool(false)
                    } else {
                        Value::Null
                    })
                }),
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(submit_type::CLASS.to_owned())
    }

    fn is_button_flow_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
