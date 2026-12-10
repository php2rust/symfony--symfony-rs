//! Port of Symfony\Component\Form\PreloadedExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form PreloadedExtension.php

use crate::exception::{Class, Error};
use crate::form_extension_interface::FormExtensionInterface;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;

/// `PreloadedExtension`: an extension with the types, type extensions
/// and guesser it was given.
pub struct PreloadedExtension {
    types: Vec<(String, FormTypeRef)>,
    type_extensions: Vec<(String, Vec<FormTypeExtensionRef>)>,
    type_guesser: Option<FormTypeGuesserRef>,
}

impl std::fmt::Debug for PreloadedExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreloadedExtension").finish_non_exhaustive()
    }
}

impl PreloadedExtension {
    /// `new PreloadedExtension($types, $typeExtensions, $typeGuesser)`:
    /// the types are keyed by their class names, the type extensions by
    /// the types they extend.
    pub fn new(
        types: Vec<FormTypeRef>,
        type_extensions: Vec<(String, Vec<FormTypeExtensionRef>)>,
        type_guesser: Option<FormTypeGuesserRef>,
    ) -> Self {
        let mut by_class: Vec<(String, FormTypeRef)> = Vec::new();
        for type_ in types {
            let class = type_.class().to_owned();
            if let Some(entry) = by_class.iter_mut().find(|(name, _)| *name == class) {
                entry.1 = type_;
            } else {
                by_class.push((class, type_));
            }
        }
        Self {
            types: by_class,
            type_extensions,
            type_guesser,
        }
    }
}

impl FormExtensionInterface for PreloadedExtension {
    fn get_type(&self, name: &str) -> Result<FormTypeRef, Error> {
        self.types
            .iter()
            .find_map(|(class, type_)| (class == name).then(|| type_.clone()))
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!("The type \"{name}\" cannot be loaded by this extension."),
                )
            })
    }

    fn has_type(&self, name: &str) -> bool {
        self.types.iter().any(|(class, _)| class == name)
    }

    fn get_type_extensions(&self, name: &str) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(self
            .type_extensions
            .iter()
            .find_map(|(type_, extensions)| (type_ == name).then(|| extensions.clone()))
            .unwrap_or_default())
    }

    fn has_type_extensions(&self, name: &str) -> bool {
        self.type_extensions
            .iter()
            .any(|(type_, extensions)| type_ == name && !extensions.is_empty())
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(self.type_guesser.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
