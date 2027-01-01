//! Port of the symfony/translation component: catalogues and catalogue
//! operations, the XLIFF and Qt loaders, `XliffUtils` and exceptions. See
//! README.md for the contract and what is ported so far.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod catalogue;
#[cfg(feature = "console")]
pub mod command;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod data_collector_translator;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod dumper;
pub mod exception;
pub mod extractor;
pub mod formatter;
pub mod functions;
pub mod html_translator;
pub mod identity_translator;
pub mod loader;
pub mod locale_fallback_provider;
pub mod locale_switcher;
pub mod logging_translator;
pub mod message_catalogue;
pub mod message_catalogue_object;
pub mod php;
pub mod provider;
pub mod pseudo_localization_translator;
pub mod reader;
pub mod static_message;
pub mod test;
pub mod translatable_message;
#[cfg(feature = "dependency-injection")]
pub mod translations_cache_warmer;
pub mod translator;
pub mod translator_bag;
pub mod util;
pub mod writer;

pub use exception::{Class, Error, Previous};
pub use formatter::{
    IntlFormatter, IntlFormatterInterface, MessageFormatter, MessageFormatterInterface,
};
pub use html_translator::HtmlTranslator;
pub use identity_translator::IdentityTranslator;
pub use loader::{
    ArrayLoader, CsvFileLoader, IcuDatFileLoader, IcuResFileLoader, IniFileLoader, JsonFileLoader,
    LoaderInterface, MoFileLoader, PhpFileLoader, PoFileLoader, QtFileLoader, XliffFileLoader,
    YamlFileLoader,
};
pub use locale_fallback_provider::LocaleFallbackProvider;
pub use locale_switcher::LocaleSwitcher;
pub use message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
pub use message_catalogue_object::MessageCatalogueObject;
pub use translator::{Translator, TranslatorSubclass};
pub use util::XliffUtils;
