//! Port of Symfony\Component\Form\Flow\Type\ResetFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/ResetFlowType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{button_flow_type, flow_argument, handler};
use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `ResetFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\ResetFlowType";

/// `ResetFlowType`: the button that restarts a flow.
#[derive(Debug, Default, Clone, Copy)]
pub struct ResetFlowType;

impl FormTypeInterface for ResetFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.set_attribute("action", Value::from("reset"))
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                (
                    "handler",
                    DefaultValue::from(handler(|_, flow| flow_argument(flow)?.reset())),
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
