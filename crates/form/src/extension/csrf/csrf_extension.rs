//! Port of Symfony\Component\Form\Extension\Csrf\CsrfExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Csrf/CsrfExtension.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_translation_contracts::TranslatorInterface;

use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::extension::csrf::types::FormTypeCsrfExtension;
use crate::form_type_extension_interface::FormTypeExtensionRef;

/// `CsrfExtension`: an [`AbstractExtension`] over [`CsrfLoader`].
pub type CsrfExtension = AbstractExtension<CsrfLoader>;

/// The type extensions of `CsrfExtension`.
pub struct CsrfLoader {
    token_manager: Value,
    translator: Option<Arc<dyn TranslatorInterface>>,
    translation_domain: Option<String>,
}

impl std::fmt::Debug for CsrfLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CsrfLoader")
            .field("translation_domain", &self.translation_domain)
            .finish_non_exhaustive()
    }
}

impl ExtensionLoader for CsrfLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![Arc::new(
            FormTypeCsrfExtension::new(self.token_manager.clone())
                .with_translator(self.translator.clone(), self.translation_domain.as_deref()),
        )])
    }
}

/// `new CsrfExtension($tokenManager, $translator, $translationDomain)`.
/// `token_manager` is the PHP object
/// ([`token_manager_value`](symfony_security_csrf::values::token_manager_value)).
pub fn csrf_extension(
    token_manager: Value,
    translator: Option<Arc<dyn TranslatorInterface>>,
    translation_domain: Option<&str>,
) -> CsrfExtension {
    AbstractExtension::new(CsrfLoader {
        token_manager,
        translator,
        translation_domain: translation_domain.map(str::to_owned),
    })
}
