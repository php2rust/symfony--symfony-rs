//! Port of the symfony/translation component: catalogues and catalogue
//! operations, the XLIFF and Qt loaders, `XliffUtils` and exceptions. See
//! README.md for the contract and what is ported so far.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod catalogue;
pub mod exception;
pub mod formatter;
pub mod identity_translator;
pub mod loader;
pub mod locale_fallback_provider;
pub mod message_catalogue;
mod resources;
pub mod translatable_message;
pub mod translator;
pub mod util;

pub use exception::{Class, Error, Previous};
pub use formatter::{IntlFormatterInterface, MessageFormatter, MessageFormatterInterface};
pub use identity_translator::IdentityTranslator;
pub use loader::{ArrayLoader, LoaderInterface, QtFileLoader, XliffFileLoader};
pub use locale_fallback_provider::LocaleFallbackProvider;
pub use message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
pub use translatable_message::TranslatableMessage;
pub use translator::Translator;
pub use util::XliffUtils;
