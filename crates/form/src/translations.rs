//! The package's translation catalogues (`Resources/translations`): the messages of the form types, the CSRF check and the form itself
//! in the `validators` domain, one XLIFF file for each locale.
//!
//! PHP's applications read these files from `vendor/`, and a program has no
//! `vendor/`, so the crate carries them. An application gives them to its
//! translator:
//!
//! ```ignore
//! for (locale, contents) in symfony_form::translations::CATALOGUES {
//!     translator.add_resource("xlf", Value::from(*contents), locale, Some(DOMAIN))?;
//! }
//! ```
//!
//! The files are upstream's, unchanged. A program that does not name
//! [`CATALOGUES`] does not contain them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Resources/translations/validators.en.xlf

/// The translation domain of the catalogues.
pub const DOMAIN: &str = "validators";

macro_rules! catalogues {
    ($($locale:literal,)*) => {
        &[$((
            $locale,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/resources/translations/validators.",
                $locale,
                ".xlf"
            )),
        ),)*]
    };
}

/// Every catalogue: its locale and the contents of its XLIFF file, in the
/// order of the file names.
pub static CATALOGUES: &[(&str, &str)] = catalogues![
    "af", "ar", "az", "be", "bg", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "es", "et", "eu",
    "fa", "fi", "fr", "gl", "he", "hr", "hu", "hy", "id", "it", "ja", "lb", "lt", "lv", "mk", "mn",
    "my", "nb", "nl", "nn", "no", "pl", "pt", "pt_BR", "ro", "ru", "sk", "sl", "sq", "sr_Cyrl",
    "sr_Latn", "sv", "th", "tl", "tr", "uk", "ur", "uz", "vi", "zh_CN", "zh_TW",
];
