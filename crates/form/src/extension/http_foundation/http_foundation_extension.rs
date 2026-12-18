//! Port of Symfony\Component\Form\Extension\HttpFoundation\HttpFoundationExtension.php:
//! integrates the `HttpFoundation` component with the Form library.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HttpFoundation/HttpFoundationExtension.php

use std::sync::Arc;

use super::{FormFlowTypeSessionDataStorageExtension, FormTypeHttpFoundationExtension};
use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::form_type_extension_interface::FormTypeExtensionRef;

/// `HttpFoundationExtension`: an [`AbstractExtension`] over
/// [`HttpFoundationLoader`].
pub type HttpFoundationExtension = AbstractExtension<HttpFoundationLoader>;

/// The type extensions of `HttpFoundationExtension`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HttpFoundationLoader;

impl ExtensionLoader for HttpFoundationLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![
            Arc::new(FormTypeHttpFoundationExtension::new(None)),
            Arc::new(FormFlowTypeSessionDataStorageExtension::new(None)),
        ])
    }
}

/// `new HttpFoundationExtension()`.
#[must_use]
pub fn http_foundation_extension() -> HttpFoundationExtension {
    AbstractExtension::new(HttpFoundationLoader)
}
