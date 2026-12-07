//! Port of Symfony\Component\HttpKernel\DependencyInjection\Extension.php:
//! the deprecated alias of the `DependencyInjection` component's
//! `Extension`.
//!
//! PHP triggers the deprecation when the file is loaded, which is once,
//! the first time the class is used; here it is the first time one is
//! made in the process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/Extension.php

use std::ops::Deref;
use std::sync::Once;

use symfony_dependency_injection::extension::Extension as BaseExtension;
use symfony_deprecation_contracts::trigger_deprecation;

/// `abstract class Extension extends BaseExtension`.
#[derive(Debug)]
pub struct Extension(BaseExtension);

static LOADED: Once = Once::new();

impl Extension {
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\Extension";

    /// The base of an extension whose class is `class`.
    #[deprecated(
        since = "8.1.0",
        note = "use symfony_dependency_injection::extension::Extension instead"
    )]
    pub fn new(class: impl Into<String>) -> Self {
        LOADED.call_once(|| {
            trigger_deprecation(
                b"symfony/http-kernel",
                b"8.1",
                br#"The "Symfony\Component\HttpKernel\DependencyInjection\Extension" class is deprecated, use "Symfony\Component\DependencyInjection\Extension\Extension" instead."#,
            );
        });
        Self(BaseExtension::new(class))
    }
}

impl Deref for Extension {
    type Target = BaseExtension;

    fn deref(&self) -> &BaseExtension {
        &self.0
    }
}
