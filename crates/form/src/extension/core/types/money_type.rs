//! Port of Symfony\Component\Form\Extension\Core\Type\MoneyType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/MoneyType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::number_options::{
    bool_option, grouping_normalizer, int_option, list, number_view, rounding_mode, rounding_modes,
};
use super::{option, resolver_error};
use crate::exception::{Class, Error};
use crate::extension::core::data_transformer::{
    MoneyToLocalizedStringTransformer, StringToFloatTransformer,
};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::php;

/// `MoneyType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType";

/// `MoneyType`: an amount of money in a text input, with the currency
/// symbol where the locale puts it.
#[derive(Debug, Default, Clone, Copy)]
pub struct MoneyType;

impl MoneyType {
    /// `getPattern()`: the pattern for this locale, with the placeholder
    /// `{{ widget }}` where the HTML tag goes.
    ///
    /// # Errors
    ///
    /// An intl error of the formatter.
    pub fn get_pattern(currency: &Value) -> Result<String, Error> {
        let Value::String(currency) = currency else {
            return Ok("{{ widget }}".to_owned());
        };
        if currency.is_empty() || currency.as_bytes() == b"0" {
            return Ok("{{ widget }}".to_owned());
        }
        let locale = php2rs_compatibility_tools::intl::Locale::get_default();
        let format = NumberFormatter::new(Some(&locale), NumberFormatter::CURRENCY)
            .map_err(php::intl_error)?;
        let pattern = format
            .format_currency(123.0, &currency.to_string_lossy())
            .map_err(php::intl_error)?
            .unwrap_or_default();

        // the spacings between currency symbol and number are ignored, because
        // a single space leads to better readability in combination with input
        // fields

        // directional marks are not part of the currency symbol
        let pattern = pcre(MARKS)?
            .replace(pattern.as_bytes(), b"")
            .map_err(|e| Error::new(Class::Runtime, e.0))?;

        // the regex also considers non-break spaces (0xC2 or 0xA0 in UTF-8)
        // and digits of any script, as used by Persian or Bengali locales
        let matches = pcre(PARTS)?
            .captures_from(&pattern, 0)
            .map_err(|e| Error::new(Class::Runtime, e.0))?
            .unwrap_or_default();
        let group = |index: usize| {
            matches
                .get(index)
                .copied()
                .flatten()
                .map_or_default(|(start, end)| {
                    String::from_utf8_lossy(&pattern[start..end]).into_owned()
                })
        };
        let (before, after) = (group(1), group(2));
        Ok(if !php_empty(&before) {
            format!("{before} {{{{ widget }}}}")
        } else if !php_empty(&after) {
            format!("{{{{ widget }}}} {after}")
        } else {
            "{{ widget }}".to_owned()
        })
    }
}

/// The directional marks `getPattern()` removes.
const MARKS: &[u8] = br"/[\x{061C}\x{200E}\x{200F}]/u";

/// The symbol before or after the number.
const PARTS: &[u8] = br"/^([^\s\xc2\xa0\p{Nd}]*)[\s\xc2\xa0]*\p{Nd}(?:[^\s\xc2\xa0]*\p{Nd})?[\s\xc2\xa0]*([^\s\xc2\xa0\p{Nd}]*)$/u";

/// A compiled pattern.
fn pcre(pattern: &'static [u8]) -> Result<Pcre, Error> {
    Pcre::new(pattern).map_err(|e| Error::new(Class::Runtime, e.to_string()))
}

/// PHP's `empty()` of a string.
fn php_empty(text: &str) -> bool {
    text.is_empty() || text == "0"
}

impl FormTypeInterface for MoneyType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        // Values used in HTML5 number inputs should be formatted as in "1234.5", ie. 'en' format without grouping,
        // according to https://www.w3.org/TR/html51/sec-forms.html#date-time-and-number-formats
        let scale = int_option(options, "scale");
        let input = option(options, "input");
        builder.add_view_transformer(
            Arc::new(MoneyToLocalizedStringTransformer::new(
                scale,
                bool_option(options, "grouping"),
                rounding_mode(options),
                int_option(options, "divisor"),
                option(options, "html5").is_truthy().then_some("en"),
                match &input {
                    Value::String(input) => input.to_str(),
                    _ => None,
                },
            )),
            false,
        )?;
        if input.identical(&Value::from("string")) {
            builder.add_model_transformer(Arc::new(StringToFloatTransformer::new(scale)), false)?;
        }
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        let pattern = Self::get_pattern(&option(options, "currency"))?;
        view.with_vars(|vars| vars.insert(Key::from("money_pattern"), Value::from(pattern)));
        number_view(view, options);
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("scale", DefaultValue::from(2)),
                ("grouping", DefaultValue::from(false)),
                (
                    "rounding_mode",
                    DefaultValue::from(i64::from(NumberFormatter::ROUND_HALFUP)),
                ),
                ("divisor", DefaultValue::from(1)),
                ("currency", DefaultValue::from("EUR")),
                ("compound", DefaultValue::from(false)),
                ("html5", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid money amount."),
                ),
                ("input", DefaultValue::from("float")),
            ])?;
            resolver.set_allowed_values("rounding_mode", rounding_modes())?;
            resolver.set_allowed_types("scale", "int")?;
            resolver.set_allowed_types("html5", "bool")?;
            resolver.set_allowed_values("input", list(&["float", "integer", "string"]))?;
            resolver.set_normalizer("grouping", grouping_normalizer(false))?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "money".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
