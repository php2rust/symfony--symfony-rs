//! Port of Symfony\Component\Form\Flow\Type\NavigatorFlowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/Type/NavigatorFlowType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{finish_flow_type, next_flow_type, previous_flow_type, reset_flow_type};
use crate::exception::Error;
use crate::extension::core::types::{option, resolver_error};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `NavigatorFlowType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\Type\\NavigatorFlowType";

/// `NavigatorFlowType`: the default buttons to interact with a form flow.
#[derive(Debug, Default, Clone, Copy)]
pub struct NavigatorFlowType;

impl FormTypeInterface for NavigatorFlowType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(
            "previous".into(),
            Some(previous_flow_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add("next".into(), Some(next_flow_type::CLASS), PhpArray::new())?;
        builder.add(
            "finish".into(),
            Some(finish_flow_type::CLASS),
            PhpArray::new(),
        )?;

        if option(options, "with_reset").is_truthy() {
            builder.add(
                "reset".into(),
                Some(reset_flow_type::CLASS),
                PhpArray::new(),
            )?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("label", DefaultValue::from(false)),
                ("mapped", DefaultValue::from(false)),
                ("priority", DefaultValue::from(Value::Int(-100))),
            ])?;

            resolver
                .define("with_reset")?
                .allowed_types(&["bool"])?
                .default(false)?
                .info("Whether to add a reset button to restart the flow from the first step")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
