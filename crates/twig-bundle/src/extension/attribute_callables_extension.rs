//! Port of Symfony\Bundle\TwigBundle\Extension\AttributeCallablesExtension.php:
//! the callables that extensions declare with attributes, when the
//! extensions cannot be registered through `AttributeExtension` because
//! they provide other things too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Extension/AttributeCallablesExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment takes its extensions as Rc"
)]

use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassRegistry, current_class_registry};
use symfony_twig_bridge::service::ExtensionObject;
use twig::TwigCallable;
use twig::extension::Extension;
use twig::extension::attribute::AttributeExtension;

use crate::attribute_extension::attribute_extension;
use crate::services::{add, argument};

/// `final class AttributeCallablesExtension extends AbstractExtension`.
pub struct AttributeCallablesExtension {
    /// The `new AttributeExtension($class)` of each class.
    extensions: Vec<AttributeExtension>,
}

impl AttributeCallablesExtension {
    /// `AttributeCallablesExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\Extension\\AttributeCallablesExtension";

    /// `new AttributeCallablesExtension($classes)`, for the
    /// `new AttributeExtension($class)` of each class.
    #[must_use]
    pub const fn new(extensions: Vec<AttributeExtension>) -> Self {
        Self { extensions }
    }

    /// `array_merge(...)` of what `callables` gives for each class: a later
    /// callable of the same name replaces the earlier one in its place.
    fn merge(
        &self,
        callables: impl Fn(&AttributeExtension) -> Vec<TwigCallable>,
    ) -> Vec<TwigCallable> {
        let mut merged: Vec<TwigCallable> = Vec::new();
        for callable in self.extensions.iter().flat_map(callables) {
            match merged.iter_mut().find(|c| c.name() == callable.name()) {
                Some(slot) => *slot = callable,
                None => merged.push(callable),
            }
        }
        merged
    }
}

impl Extension for AttributeCallablesExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn check(&self) -> Result<(), twig::Error> {
        self.extensions.iter().try_for_each(Extension::check)
    }

    fn filters(&self) -> Vec<TwigCallable> {
        self.merge(Extension::filters)
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.merge(Extension::functions)
    }

    fn tests(&self) -> Vec<TwigCallable> {
        self.merge(Extension::tests)
    }
}

/// Declares to `registry` the constructor of `AttributeCallablesExtension`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, AttributeCallablesExtension::CLASS, |arguments| {
        let names: Vec<String> = argument(arguments, 0, "classes")
            .and_then(Value::as_array)
            .into_iter()
            .flat_map(PhpArray::values)
            .filter_map(Value::to_php_string)
            .map(|class| class.to_string_lossy().into_owned())
            .collect();
        let classes = current_class_registry();
        Ok(ExtensionObject::value(
            AttributeCallablesExtension::CLASS,
            move || {
                let extensions = names
                    .iter()
                    .map(|class| attribute_extension(classes.as_deref(), class))
                    .collect::<Result<_, _>>()?;
                let extension: Rc<dyn Extension> =
                    Rc::new(AttributeCallablesExtension::new(extensions));
                Ok(extension)
            },
        ))
    });
}
