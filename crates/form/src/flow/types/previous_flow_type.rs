//! Port of Symfony\Component\Form\Flow\Type\PreviousFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/PreviousFlowType.php

use std::any::Any;

use php_value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{button_flow_type, flow_argument, handler};
use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::flow::form_flow_cursor::FormFlowCursor;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `PreviousFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\PreviousFlowType";

/// `PreviousFlowType`: the button that moves back to the previous step
/// (or to the step its submitted value names).
#[derive(Debug, Default, Clone, Copy)]
pub struct PreviousFlowType;

impl FormTypeInterface for PreviousFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.set_attribute("action", Value::from("previous"))
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                (
                    "handler",
                    DefaultValue::from(handler(|button, flow| {
                        let step = button
                            .get_view_data()?
                            .to_php_string()
                            .map(|step| step.to_string_lossy().into_owned());
                        flow_argument(flow)?.move_previous(step.as_deref())
                    })),
                ),
                (
                    "include_if",
                    DefaultValue::from(
                        Callable::new(|arguments| {
                            Ok(Value::Bool(
                                arguments
                                    .first()
                                    .and_then(FormFlowCursor::of)
                                    .is_some_and(|cursor| cursor.can_move_back()),
                            ))
                        })
                        .to_value(),
                    ),
                ),
                ("clear_submission", DefaultValue::from(true)),
            ])
            .map(|_| ())
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(button_flow_type::CLASS.to_owned())
    }

    fn is_button_flow_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
