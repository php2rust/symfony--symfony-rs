//! Port of Symfony\Component\Form\Util\OptionsResolverWrapper.php: an
//! options resolver whose setters record the options that are not
//! defined instead of throwing, for the `debug:form` descriptors.
//!
//! The overridden setters are symfony-options-resolver's
//! [`OptionsResolver::record_undefined_options`] mode; a type configures
//! [`OptionsResolverWrapper::resolver`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/OptionsResolverWrapper.php

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::{Class, Error};

/// `OptionsResolverWrapper`.
#[derive(Debug)]
pub struct OptionsResolverWrapper(OptionsResolver);

impl Default for OptionsResolverWrapper {
    fn default() -> Self {
        Self::new()
    }
}

impl OptionsResolverWrapper {
    /// `new OptionsResolverWrapper()`.
    pub fn new() -> Self {
        let resolver = OptionsResolver::new();
        resolver.record_undefined_options();
        Self(resolver)
    }

    /// The resolver, as the `OptionsResolver` a type's
    /// `configureOptions()` receives.
    pub const fn resolver(&self) -> &OptionsResolver {
        &self.0
    }

    /// `resolve()`.
    ///
    /// # Errors
    ///
    /// Always an `AccessException`.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn resolve(&self, _options: &PhpArray) -> Result<PhpArray, Error> {
        Err(Error::new(
            Class::Access,
            "Resolve options is not supported.",
        ))
    }

    /// `getUndefinedOptions()`.
    pub fn get_undefined_options(&self) -> Vec<Key> {
        self.0.recorded_undefined_options()
    }
}
