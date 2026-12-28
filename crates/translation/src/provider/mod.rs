//! Port of Symfony\Component\Translation\Provider: the interfaces of a
//! translation provider and its factory, the DSN, the null provider, the
//! filtering decorator and the provider collection with its factory.
//!
//! The provider bridges (Crowdin, Loco, Lokalise, Phrase and `POEditor`) are crates of
//! their own that depend on this one, so
//! [`UnsupportedSchemeException`](unsupported_scheme_exception) cannot ask
//! whether their factory class exists: a bridge counts as installed when
//! its own factory throws (the `$name` it passes is the provider).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/ProviderInterface.php Provider/ProviderFactoryInterface.php Provider/AbstractProviderFactory.php Exception/UnsupportedSchemeException.php

pub mod dsn;
pub mod filtering_provider;
pub mod null_provider;
pub mod null_provider_factory;
pub mod translation_provider_collection;
pub mod translation_provider_collection_factory;

use std::fmt;
use std::sync::Arc;

pub use dsn::Dsn;
pub use filtering_provider::FilteringProvider;
pub use null_provider::NullProvider;
pub use null_provider_factory::NullProviderFactory;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown};
pub use translation_provider_collection::TranslationProviderCollection;
pub use translation_provider_collection_factory::TranslationProviderCollectionFactory;

use crate::exception::{Class, Error, incomplete_dsn};
use crate::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `ProviderInterface` (a `\Stringable`).
pub trait ProviderInterface: Send + Sync + fmt::Debug {
    /// `$provider::class`.
    fn class(&self) -> &str;

    /// `__toString()`.
    fn to_php_string(&self) -> PhpString;

    /// `write($translatorBag)`: the bag's messages, sent to the provider.
    ///
    /// # Errors
    ///
    /// The provider's error (a `ProviderException` for an HTTP one).
    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown>;

    /// `read($domains, $locales)`.
    ///
    /// # Errors
    ///
    /// The provider's error.
    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>, Thrown>;

    /// `delete($translatorBag)`.
    ///
    /// # Errors
    ///
    /// The provider's error.
    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown>;

    /// `$provider->getDomains()` when the provider is a `FilteringProvider`
    /// (the push command's `instanceof` and the pull command's
    /// `method_exists()`), else `None`.
    fn filtering_domains(&self) -> Option<PhpArray> {
        None
    }
}

/// `ProviderFactoryInterface`.
pub trait ProviderFactoryInterface: Send + Sync {
    /// `create($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error>;

    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool;
}

/// `AbstractProviderFactory`: `supports()` is the scheme being one of
/// [`Self::get_supported_schemes`].
pub trait AbstractProviderFactory: Send + Sync {
    /// `getSupportedSchemes()`.
    fn get_supported_schemes(&self) -> Vec<&str>;

    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool {
        self.get_supported_schemes()
            .iter()
            .any(|scheme| dsn.get_scheme().as_bytes() == scheme.as_bytes())
    }

    /// `getUser($dsn)`.
    ///
    /// # Errors
    ///
    /// `IncompleteDsnException` when the DSN has no user.
    fn get_user(&self, dsn: &Dsn) -> Result<PhpString, Error> {
        dsn.get_user()
            .cloned()
            .ok_or_else(|| incomplete_dsn("User is not set.", Some(&without_credentials(dsn))))
    }

    /// `getPassword($dsn)`.
    ///
    /// # Errors
    ///
    /// `IncompleteDsnException` when the DSN has no password.
    fn get_password(&self, dsn: &Dsn) -> Result<PhpString, Error> {
        dsn.get_password()
            .cloned()
            .ok_or_else(|| incomplete_dsn("Password is not set.", Some(&without_credentials(dsn))))
    }
}

/// The scheme and host of a DSN, for messages.
fn without_credentials(dsn: &Dsn) -> String {
    format!(
        "{}://{}",
        dsn.get_scheme().to_string_lossy(),
        dsn.get_host().to_string_lossy()
    )
}

/// The bridge factory class and package of a provider scheme
/// (`UnsupportedSchemeException::SCHEME_TO_PACKAGE_MAP`).
const SCHEME_TO_PACKAGE_MAP: [(&str, &str, &str); 5] = [
    (
        "crowdin",
        "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory",
        "symfony/crowdin-translation-provider",
    ),
    (
        "loco",
        "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory",
        "symfony/loco-translation-provider",
    ),
    (
        "lokalise",
        "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory",
        "symfony/lokalise-translation-provider",
    ),
    (
        "phrase",
        "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory",
        "symfony/phrase-translation-provider",
    ),
    (
        "poeditor",
        "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorProviderFactory",
        "symfony/po-editor-translation-provider",
    ),
];

/// Port of Symfony\Component\Translation\Exception\UnsupportedSchemeException.php:
/// `new UnsupportedSchemeException($dsn, $name, $supported)`.
/// `class_exists()` of a known provider's factory is true only when that
/// factory throws (`$name` is the provider); otherwise the message asks
/// to install its package.
pub fn unsupported_scheme_exception(dsn: &Dsn, name: Option<&str>, supported: &[&str]) -> Error {
    let scheme = dsn.get_scheme().to_string_lossy();
    let provider = scheme.split('+').next().unwrap_or_default();
    if let Some((_, _class, package)) = SCHEME_TO_PACKAGE_MAP
        .iter()
        .find(|(known, _, _)| *known == provider)
        && name.is_none_or(|name| name != provider)
    {
        return Error::new(
            Class::UnsupportedScheme,
            format!(
                "Unable to synchronize translations via \"{provider}\" as the provider is not installed. Try running \"composer require {package}\"."
            ),
        );
    }
    let mut message = format!("The \"{scheme}\" scheme is not supported");
    if let Some(name) = name.filter(|name| !name.is_empty() && *name != "0")
        && !supported.is_empty()
    {
        message = format!(
            "{message}; supported schemes for translation provider \"{name}\" are: \"{}\"",
            supported.join("\", \"")
        );
    }
    message.push('.');
    Error::new(Class::UnsupportedScheme, message)
}
