//! Port of Symfony\Bridge\Twig\Extension\EmojiExtension.php: the
//! `emojify` filter, which turns short codes (`:wave:`) into emoji with
//! symfony-emoji's reverse transliterators (feature `emoji`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/EmojiExtension.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;
#[cfg(feature = "emoji")]
use symfony_emoji::EmojiTransliterator;
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

const EMOJIFY: &str = "Symfony\\Bridge\\Twig\\Extension\\EmojiExtension::emojify";

/// `final class EmojiExtension extends AbstractExtension`.
#[derive(Debug)]
pub struct EmojiExtension {
    default_catalog: String,
}

impl EmojiExtension {
    /// `EmojiExtension::class`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\EmojiExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::emoji_extension",
            crate::extension::emoji_extension,
            [emojify]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(EmojiExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &filters(),
            &[("emojify", Declaration::Filter("emojify"))],
        )
    }

    /// `new EmojiExtension($defaultCatalog)` (`'text'` when `None`).
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` without symfony/emoji (feature
    /// `emoji`).
    pub fn new(default_catalog: Option<&str>) -> Result<Self, Error> {
        if !cfg!(feature = "emoji") {
            return Err(Error::logic(
                "You cannot use the \"emojify\" filter as the \"Emoji\" component is not installed. Try running \"composer require symfony/emoji\".",
            ));
        }
        Ok(Self {
            default_catalog: default_catalog.unwrap_or("text").to_owned(),
        })
    }

    /// `emojify($string, $catalog)`: converts emoji short codes (`:wave:`)
    /// to real emoji (👋).
    ///
    /// # Errors
    ///
    /// A `LogicException` for a catalog that has no reverse map (and,
    /// without symfony/emoji, the one of [`EmojiExtension::new`]).
    pub fn emojify(&self, string: &str, catalog: Option<&str>) -> Result<String, Error> {
        let catalog = catalog.unwrap_or(&self.default_catalog);
        #[cfg(feature = "emoji")]
        {
            let tr = EmojiTransliterator::create(catalog, EmojiTransliterator::REVERSE).map_err(
                |_| Error::logic(format!("The emoji catalog \"{catalog}\" is not available.")),
            )?;
            Ok(tr.transliterate_str(string))
        }
        #[cfg(not(feature = "emoji"))]
        {
            let _ = (string, catalog);
            Self::new(None).map(|_| String::new())
        }
    }
}

/// `getFilters()`.
fn filters() -> Vec<TwigCallable> {
    vec![TwigCallable::filter("emojify", Some(EMOJIFY)).rust(
        "::symfony_twig_bridge::extension::emoji_extension::emojify",
        vec![
            Parameter::required("string"),
            Parameter::optional_null("catalog"),
        ],
    )]
}

impl Extension for EmojiExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `emojify` filter.
///
/// # Errors
///
/// A `TypeError` for arguments that are not strings, the `LogicException`
/// of an unknown catalog, and a `LogicException` when the environment's
/// extension is not this port's.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn emojify(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let string = php::string(
        arguments.first().unwrap_or(&Value::Null),
        EMOJIFY,
        1,
        "string",
    )?;
    let catalog = match arguments.get(1) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::string(value, EMOJIFY, 2, "catalog")?),
    };
    let extension =
        crate::service::extension_of::<EmojiExtension>(call.env, EmojiExtension::CLASS)?;
    let extension = &*extension;
    let emojified = extension.emojify(
        &string.to_string_lossy(),
        catalog.map(|s| s.to_string_lossy().into_owned()).as_deref(),
    )?;
    Ok(Value::from(emojified))
}
