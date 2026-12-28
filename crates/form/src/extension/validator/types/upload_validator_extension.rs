//! Port of Symfony\Component\Form\Extension\Validator\Type\UploadValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/UploadValidatorExtension.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{OptionClosure, OptionsResolver};
use symfony_translation_contracts::TranslatorInterface;

use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::types::{form_type, resolver_error};
use crate::form_type_extension_interface::FormTypeExtensionInterface;
use crate::php;

/// `UploadValidatorExtension`: translates the message of an upload that
/// is too large.
pub struct UploadValidatorExtension {
    translator: Arc<dyn TranslatorInterface>,
    translation_domain: Option<String>,
}

impl fmt::Debug for UploadValidatorExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadValidatorExtension")
            .field("translation_domain", &self.translation_domain)
            .finish_non_exhaustive()
    }
}

impl UploadValidatorExtension {
    /// `UploadValidatorExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\UploadValidatorExtension";

    /// `new UploadValidatorExtension($translator, $translationDomain)`.
    pub fn new(
        translator: Arc<dyn TranslatorInterface>,
        translation_domain: Option<String>,
    ) -> Self {
        Self {
            translator,
            translation_domain,
        }
    }
}

impl FormTypeExtensionInterface for UploadValidatorExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let translator = Arc::clone(&self.translator);
        let translation_domain = self.translation_domain.clone();
        let normalizer = OptionClosure::new(move |_, message| {
            let translator = Arc::clone(&translator);
            let translation_domain = translation_domain.clone();
            Ok(Callable::new(move |_| {
                let message = Callable::from_value(&message)
                    .ok_or_else(|| {
                        Error::php(php2rs_compatibility_tools::value::Thrown::new(
                            "TypeError",
                            "The upload_max_size_message option is not callable.",
                            0,
                        ))
                    })?
                    .call(&[])?;
                let message = php::string_cast(&message)?;
                translator
                    .trans(
                        Some(message.as_bytes()),
                        &PhpArray::new(),
                        translation_domain.as_deref(),
                        None,
                    )
                    .map(Value::String)
                    .map_err(Error::php)
            })
            .to_value())
        });

        resolver
            .set_normalizer("upload_max_size_message", normalizer)
            .map(|_| ())
            .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
