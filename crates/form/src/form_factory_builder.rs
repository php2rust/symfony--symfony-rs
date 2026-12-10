//! Port of Symfony\Component\Form\FormFactoryBuilder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormFactoryBuilder.php FormFactoryBuilderInterface.php

use std::sync::Arc;

use crate::abstract_extension::AbstractExtension;
use crate::extension::core::core_extension::{CoreLoader, core_extension};
use crate::form_extension_interface::FormExtensionRef;
use crate::form_factory::FormFactory;
use crate::form_factory_interface::FormFactoryRef;
use crate::form_registry::FormRegistry;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_guesser_chain::FormTypeGuesserChain;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;
use crate::preloaded_extension::PreloadedExtension;
use crate::resolved_form_type_factory::{ResolvedFormTypeFactory, ResolvedFormTypeFactoryRef};

/// `FormFactoryBuilder`: collects extensions, types, type extensions and
/// guessers for a form factory.
#[derive(Default)]
pub struct FormFactoryBuilder {
    force_core_extension: bool,
    resolved_type_factory: Option<ResolvedFormTypeFactoryRef>,
    extensions: Vec<FormExtensionRef>,
    types: Vec<FormTypeRef>,
    type_extensions: Vec<(String, Vec<FormTypeExtensionRef>)>,
    type_guessers: Vec<FormTypeGuesserRef>,
}

impl std::fmt::Debug for FormFactoryBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFactoryBuilder")
            .field("force_core_extension", &self.force_core_extension)
            .finish_non_exhaustive()
    }
}

impl FormFactoryBuilder {
    /// `new FormFactoryBuilder($forceCoreExtension)`.
    pub fn new(force_core_extension: bool) -> Self {
        Self {
            force_core_extension,
            ..Self::default()
        }
    }

    /// `setResolvedTypeFactory($resolvedTypeFactory)`.
    pub fn set_resolved_type_factory(
        &mut self,
        resolved_type_factory: ResolvedFormTypeFactoryRef,
    ) -> &mut Self {
        self.resolved_type_factory = Some(resolved_type_factory);
        self
    }

    /// `addExtension($extension)`.
    pub fn add_extension(&mut self, extension: FormExtensionRef) -> &mut Self {
        self.extensions.push(extension);
        self
    }

    /// `addExtensions($extensions)`.
    pub fn add_extensions(&mut self, extensions: Vec<FormExtensionRef>) -> &mut Self {
        self.extensions.extend(extensions);
        self
    }

    /// `addType($type)`.
    pub fn add_type(&mut self, type_: FormTypeRef) -> &mut Self {
        self.types.push(type_);
        self
    }

    /// `addTypes($types)`.
    pub fn add_types(&mut self, types: Vec<FormTypeRef>) -> &mut Self {
        self.types.extend(types);
        self
    }

    /// `addTypeExtension($typeExtension)`: added for each type it extends.
    pub fn add_type_extension(&mut self, type_extension: &FormTypeExtensionRef) -> &mut Self {
        for extended_type in type_extension.get_extended_types() {
            if let Some(entry) = self
                .type_extensions
                .iter_mut()
                .find(|(name, _)| *name == extended_type)
            {
                entry.1.push(Arc::clone(type_extension));
            } else {
                self.type_extensions
                    .push((extended_type, vec![Arc::clone(type_extension)]));
            }
        }
        self
    }

    /// `addTypeExtensions($typeExtensions)`.
    pub fn add_type_extensions(&mut self, type_extensions: &[FormTypeExtensionRef]) -> &mut Self {
        for type_extension in type_extensions {
            self.add_type_extension(type_extension);
        }
        self
    }

    /// `addTypeGuesser($typeGuesser)`.
    pub fn add_type_guesser(&mut self, type_guesser: FormTypeGuesserRef) -> &mut Self {
        self.type_guessers.push(type_guesser);
        self
    }

    /// `addTypeGuessers($typeGuessers)`.
    pub fn add_type_guessers(&mut self, type_guessers: Vec<FormTypeGuesserRef>) -> &mut Self {
        self.type_guessers.extend(type_guessers);
        self
    }

    /// `getFormFactory()`.
    pub fn get_form_factory(&self) -> FormFactoryRef {
        let mut extensions = self.extensions.clone();

        if self.force_core_extension {
            let has_core_extension = extensions
                .iter()
                .any(|extension| extension.as_any().is::<AbstractExtension<CoreLoader>>());

            if !has_core_extension {
                extensions.insert(0, Arc::new(core_extension()));
            }
        }

        if !self.types.is_empty()
            || !self.type_extensions.is_empty()
            || !self.type_guessers.is_empty()
        {
            let type_guesser = if self.type_guessers.len() > 1 {
                Some(
                    Arc::new(FormTypeGuesserChain::new(self.type_guessers.clone()))
                        as FormTypeGuesserRef,
                )
            } else {
                self.type_guessers.first().cloned()
            };
            extensions.push(Arc::new(PreloadedExtension::new(
                self.types.clone(),
                self.type_extensions.clone(),
                type_guesser,
            )));
        }

        let registry = FormRegistry::new(
            extensions,
            self.resolved_type_factory
                .clone()
                .unwrap_or_else(|| Arc::new(ResolvedFormTypeFactory)),
        );
        FormFactory::new(Arc::new(registry))
    }
}
