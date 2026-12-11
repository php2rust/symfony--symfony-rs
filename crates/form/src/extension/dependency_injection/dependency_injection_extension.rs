//! Port of Symfony\Component\Form\Extension\DependencyInjection\DependencyInjectionExtension.php.
//!
//! The container (`ContainerInterface $typeContainer`) is a
//! [`TypeContainer`], and each `iterable` of services is a [`Services`]
//! closure that gives the services in order, each time it is iterated.
//! `$extension::getExtendedTypes()` is the extension's
//! [`get_extended_types`](crate::form_type_extension_interface::FormTypeExtensionInterface::get_extended_types).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DependencyInjection/DependencyInjectionExtension.php

use std::any::Any;
use std::sync::{Arc, OnceLock};

use crate::exception::{Class, Error};
use crate::form_extension_interface::FormExtensionInterface;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_guesser_chain::FormTypeGuesserChain;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;

/// `Psr\Container\ContainerInterface`, for the form types: the types by
/// class name.
pub trait TypeContainer: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// What creating the service throws.
    fn get(&self, id: &str) -> Result<FormTypeRef, Error>;
}

/// An `iterable` of services: `foreach` over it runs the closure, which
/// gives the services (or what creating one threw).
pub type Services<T> = Box<dyn Fn() -> Result<Vec<T>, Error> + Send + Sync>;

/// `DependencyInjectionExtension`.
pub struct DependencyInjectionExtension {
    type_container: Box<dyn TypeContainer>,
    type_extension_services: Vec<(String, Services<FormTypeExtensionRef>)>,
    guesser_services: Services<FormTypeGuesserRef>,
    /// `$this->guesser`, set once loaded (`$this->guesserLoaded`).
    guesser: OnceLock<Option<FormTypeGuesserRef>>,
}

impl std::fmt::Debug for DependencyInjectionExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DependencyInjectionExtension")
            .finish_non_exhaustive()
    }
}

impl DependencyInjectionExtension {
    /// `DependencyInjectionExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension";

    /// `new DependencyInjectionExtension($typeContainer,
    /// $typeExtensionServices, $guesserServices)`.
    pub fn new(
        type_container: Box<dyn TypeContainer>,
        type_extension_services: Vec<(String, Services<FormTypeExtensionRef>)>,
        guesser_services: Services<FormTypeGuesserRef>,
    ) -> Self {
        Self {
            type_container,
            type_extension_services,
            guesser_services,
            guesser: OnceLock::new(),
        }
    }

    /// `$this->typeExtensionServices[$name]`.
    fn type_extension_services(&self, name: &str) -> Option<&Services<FormTypeExtensionRef>> {
        self.type_extension_services
            .iter()
            .find_map(|(type_, services)| (type_ == name).then_some(services))
    }
}

impl FormExtensionInterface for DependencyInjectionExtension {
    fn get_type(&self, name: &str) -> Result<FormTypeRef, Error> {
        if !self.type_container.has(name) {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("The field type \"{name}\" is not registered in the service container."),
            ));
        }

        self.type_container.get(name)
    }

    fn has_type(&self, name: &str) -> bool {
        self.type_container.has(name)
    }

    fn get_type_extensions(&self, name: &str) -> Result<Vec<FormTypeExtensionRef>, Error> {
        let mut extensions = Vec::new();

        if let Some(services) = self.type_extension_services(name) {
            for extension in services()? {
                let extended_types = extension.get_extended_types();
                extensions.push(Arc::clone(&extension));

                // validate the result of getExtendedTypes() to ensure it is consistent with the service definition
                if !extended_types.iter().any(|type_| type_ == name) {
                    return Err(Error::new(
                        Class::InvalidArgument,
                        format!(
                            "The extended type \"{name}\" specified for the type extension class \"{}\" does not match any of the actual extended types ([\"{}\"]).",
                            extension.class(),
                            extended_types.join("\", \"")
                        ),
                    ));
                }
            }
        }

        Ok(extensions)
    }

    fn has_type_extensions(&self, name: &str) -> bool {
        self.type_extension_services(name).is_some()
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        if let Some(guesser) = self.guesser.get() {
            return Ok(guesser.clone());
        }
        // `$this->guesserLoaded = true` comes first: a guesser that cannot
        // be created leaves no guesser.
        let guessers = match (self.guesser_services)() {
            Ok(guessers) => guessers,
            Err(error) => {
                let _ = self.guesser.set(None);
                return Err(error);
            }
        };
        let guesser = if guessers.is_empty() {
            None
        } else {
            let chain: FormTypeGuesserRef = Arc::new(FormTypeGuesserChain::new(guessers));
            Some(chain)
        };

        Ok(self.guesser.get_or_init(|| guesser).clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
