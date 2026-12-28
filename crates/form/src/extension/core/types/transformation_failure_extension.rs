//! Port of Symfony\Component\Form\Extension\Core\Type\TransformationFailureExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TransformationFailureExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::Error;
use crate::extension::core::event_listener::TransformationFailureListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `TransformationFailureExtension`: turns transformation failures into
/// form errors, unless the form has `constraints`.
#[derive(Default)]
pub struct TransformationFailureExtension {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl std::fmt::Debug for TransformationFailureExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransformationFailureExtension")
            .finish_non_exhaustive()
    }
}

impl TransformationFailureExtension {
    /// `new TransformationFailureExtension($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }
}

impl FormTypeExtensionInterface for TransformationFailureExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![super::form_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let constraints = options.get(&Key::from("constraints"));
        if constraints
            .is_none_or(|value| matches!(value, php2rs_compatibility_tools::value::Value::Null))
        {
            builder.add_event_subscriber(Arc::new(TransformationFailureListener::new(
                self.translator.clone(),
            )))?;
        }
        Ok(())
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
