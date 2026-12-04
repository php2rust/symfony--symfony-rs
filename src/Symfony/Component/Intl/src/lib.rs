//! Port of the symfony/intl component: `Countries`, `Currencies`,
//! `Languages`, `Locales`, `Scripts` and `Timezones` on symfony/intl's own
//! data (`Resources/data`, its PHP bundles converted to JSON), with the
//! bundle readers and `Locale`'s fallback chain. Names are sorted with
//! php-intl's `Collator`.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod countries;
pub mod currencies;
pub mod data;
pub mod exception;
pub mod intl;
pub mod languages;
pub mod locale;
pub mod locales;
mod resource_bundle;
pub mod scripts;
pub mod timezones;

pub use countries::Countries;
pub use currencies::{Currencies, Validity};
pub use exception::Error;
pub use intl::Intl;
pub use languages::Languages;
pub use locale::Locale;
pub use locales::Locales;
pub use scripts::Scripts;
pub use timezones::Timezones;
