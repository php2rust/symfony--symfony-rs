//! Port of Symfony\Component\Form\Flow\Type\FinishFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/FinishFlowType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{button_flow_type, flow_argument, handler};
use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::flow::form_flow_cursor::FormFlowCursor;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `FinishFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\FinishFlowType";

/// `FinishFlowType`: the button that finishes a flow.
#[derive(Debug, Default, Clone, Copy)]
pub struct FinishFlowType;

impl FormTypeInterface for FinishFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.set_attribute("action", Value::from("finish"))
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                (
                    "handler",
                    DefaultValue::from(handler(|_, flow| flow_argument(flow)?.reset())),
                ),
                (
                    "include_if",
                    DefaultValue::from(
                        Callable::new(|arguments| {
                            Ok(Value::Bool(
                                arguments
                                    .first()
                                    .and_then(FormFlowCursor::of)
                                    .is_some_and(|cursor| cursor.is_last_step()),
                            ))
                        })
                        .to_value(),
                    ),
                ),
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
