//! Port of Symfony\Component\Form\Extension\HttpFoundation\Type\FormFlowTypeSessionDataStorageExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HttpFoundation/Type/FormFlowTypeSessionDataStorageExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;

use crate::exception::Error;
use crate::flow::form_flow_builder::FormFlowBuilder;
use crate::flow::session_data_storage::SessionDataStorage;
use crate::flow::types::form_flow_type;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_config_interface::FormConfigInterface;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `FormFlowTypeSessionDataStorageExtension::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormFlowTypeSessionDataStorageExtension";

/// `FormFlowTypeSessionDataStorageExtension`: keeps the data of the flows
/// without a `data_storage` in the session.
#[derive(Debug, Default)]
pub struct FormFlowTypeSessionDataStorageExtension {
    request_stack: Option<RequestStack>,
}

impl FormFlowTypeSessionDataStorageExtension {
    /// `new FormFlowTypeSessionDataStorageExtension($requestStack)`.
    pub fn new(request_stack: Option<RequestStack>) -> Self {
        Self { request_stack }
    }
}

impl FormTypeExtensionInterface for FormFlowTypeSessionDataStorageExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_flow_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let builder = FormFlowBuilder::expect(builder, CLASS)?;

        let data_storage = options
            .get(&Key::from("data_storage"))
            .unwrap_or(&Value::Null);
        let Some(request_stack) = &self.request_stack else {
            return Ok(());
        };
        if !matches!(data_storage, Value::Null) {
            return Ok(());
        }

        let key = format!(
            "_sf_formflow.{}_{}",
            builder
                .get_type()?
                .get_inner_type()
                .class()
                .replace('\\', "_")
                .to_ascii_lowercase(),
            builder.get_name()
        );
        builder.set_data_storage(Arc::new(SessionDataStorage::new(
            &key,
            request_stack.clone(),
        )))?;
        Ok(())
    }

    fn class(&self) -> &'static str {
        CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
