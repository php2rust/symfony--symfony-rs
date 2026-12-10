//! Port of Symfony\Component\Form\AbstractExtension.php.
//!
//! An extension class overrides the `load*()` methods of
//! [`ExtensionLoader`]; [`AbstractExtension`] holds what they load, as
//! the PHP base class does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form AbstractExtension.php

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use crate::exception::{Class, Error};
use crate::form_extension_interface::FormExtensionInterface;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;

/// The `protected function load*()` methods of an `AbstractExtension`.
pub trait ExtensionLoader: Send + Sync {
    /// `loadTypes()`.
    ///
    /// # Errors
    ///
    /// What making the types throws.
    fn load_types(&self) -> Result<Vec<FormTypeRef>, Error> {
        Ok(Vec::new())
    }

    /// `loadTypeExtensions()`.
    ///
    /// # Errors
    ///
    /// What making the type extensions throws.
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(Vec::new())
    }

    /// `loadTypeGuesser()`.
    ///
    /// # Errors
    ///
    /// What making the guesser throws.
    fn load_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(None)
    }
}

/// What an `AbstractExtension` has loaded.
#[derive(Default)]
struct Loaded {
    types: Option<Vec<(String, FormTypeRef)>>,
    type_extensions: Option<Vec<(String, Vec<FormTypeExtensionRef>)>>,
}

/// `AbstractExtension`: an extension that loads its types, type
/// extensions and guesser once, when they are first asked for.
pub struct AbstractExtension<L> {
    loader: L,
    loaded: Mutex<Loaded>,
    type_guesser: OnceLock<Option<FormTypeGuesserRef>>,
}

impl<L> std::fmt::Debug for AbstractExtension<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractExtension").finish_non_exhaustive()
    }
}

impl<L: ExtensionLoader> AbstractExtension<L> {
    /// The extension of `loader`.
    pub fn new(loader: L) -> Self {
        Self {
            loader,
            loaded: Mutex::default(),
            type_guesser: OnceLock::new(),
        }
    }

    /// The loader.
    pub fn loader(&self) -> &L {
        &self.loader
    }

    fn loaded(&self) -> MutexGuard<'_, Loaded> {
        self.loaded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `initTypes()` when needed: the types by class name.
    fn types(&self) -> Result<Vec<(String, FormTypeRef)>, Error> {
        if let Some(types) = &self.loaded().types {
            return Ok(types.clone());
        }
        let mut types: Vec<(String, FormTypeRef)> = Vec::new();
        for type_ in self.loader.load_types()? {
            let class = type_.class().to_owned();
            if let Some(entry) = types.iter_mut().find(|(name, _)| *name == class) {
                entry.1 = type_;
            } else {
                types.push((class, type_));
            }
        }
        self.loaded().types = Some(types.clone());
        Ok(types)
    }

    /// `initTypeExtensions()` when needed: the type extensions by
    /// extended type.
    fn type_extensions(&self) -> Result<Vec<(String, Vec<FormTypeExtensionRef>)>, Error> {
        if let Some(extensions) = &self.loaded().type_extensions {
            return Ok(extensions.clone());
        }
        let mut extensions: Vec<(String, Vec<FormTypeExtensionRef>)> = Vec::new();
        for extension in self.loader.load_type_extensions()? {
            for extended_type in extension.get_extended_types() {
                if let Some(entry) = extensions
                    .iter_mut()
                    .find(|(name, _)| *name == extended_type)
                {
                    entry.1.push(extension.clone());
                } else {
                    extensions.push((extended_type, vec![extension.clone()]));
                }
            }
        }
        self.loaded().type_extensions = Some(extensions.clone());
        Ok(extensions)
    }
}

impl<L: ExtensionLoader + 'static> FormExtensionInterface for AbstractExtension<L> {
    fn get_type(&self, name: &str) -> Result<FormTypeRef, Error> {
        self.types()?
            .into_iter()
            .find_map(|(class, type_)| (class == name).then_some(type_))
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!("The type \"{name}\" cannot be loaded by this extension."),
                )
            })
    }

    fn has_type(&self, name: &str) -> bool {
        self.types()
            .is_ok_and(|types| types.iter().any(|(class, _)| class == name))
    }

    fn get_type_extensions(&self, name: &str) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(self
            .type_extensions()?
            .into_iter()
            .find_map(|(type_, extensions)| (type_ == name).then_some(extensions))
            .unwrap_or_default())
    }

    fn has_type_extensions(&self, name: &str) -> bool {
        self.type_extensions().is_ok_and(|extensions| {
            extensions
                .iter()
                .any(|(type_, extensions)| type_ == name && !extensions.is_empty())
        })
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        if let Some(guesser) = self.type_guesser.get() {
            return Ok(guesser.clone());
        }
        let guesser = self.loader.load_type_guesser()?;
        Ok(self.type_guesser.get_or_init(|| guesser).clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
