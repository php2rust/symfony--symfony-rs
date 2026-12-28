//! Port of Symfony\Component\Form\Extension\HttpFoundation\Type\FormTypeHttpFoundationExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HttpFoundation/Type/FormTypeHttpFoundationExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use super::HttpFoundationRequestHandler;
use crate::exception::Error;
use crate::extension::core::types::form_type;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_extension_interface::FormTypeExtensionInterface;
use crate::request_handler_interface::RequestHandlerRef;

/// `FormTypeHttpFoundationExtension`: gives every form a request handler
/// that reads a `Request`.
pub struct FormTypeHttpFoundationExtension {
    request_handler: RequestHandlerRef,
}

impl std::fmt::Debug for FormTypeHttpFoundationExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormTypeHttpFoundationExtension")
            .finish_non_exhaustive()
    }
}

impl Default for FormTypeHttpFoundationExtension {
    fn default() -> Self {
        Self::new(None)
    }
}

impl FormTypeHttpFoundationExtension {
    /// `new FormTypeHttpFoundationExtension($requestHandler)`.
    pub fn new(request_handler: Option<RequestHandlerRef>) -> Self {
        Self {
            request_handler: request_handler
                .unwrap_or_else(|| Arc::new(HttpFoundationRequestHandler::default())),
        }
    }
}

impl FormTypeExtensionInterface for FormTypeHttpFoundationExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.set_request_handler(Arc::clone(&self.request_handler))
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
