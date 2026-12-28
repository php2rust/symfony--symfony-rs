//! The core form types (`Extension/Core/Type`).
//!
//! Upstream: none

pub mod base_type;
pub mod birthday_type;
pub mod bounds_type;
pub mod button_type;
pub mod checkbox_type;
pub mod choice_type;
pub mod collection_type;
pub mod color_type;
pub mod country_type;
pub mod currency_type;
pub mod date_interval_type;
pub mod date_time_type;
pub mod date_type;
pub mod email_type;
pub mod enum_type;
pub mod file_type;
pub mod form_type;
pub mod hidden_type;
pub mod integer_type;
mod intl_choices;
pub mod intl_date_formatter_object;
pub mod language_type;
pub mod locale_type;
pub mod money_type;
pub(crate) mod number_options;
pub mod number_type;
pub mod password_type;
pub mod percent_type;
pub mod polymorphic_collection_type;
pub mod radio_type;
pub mod range_type;
pub mod repeated_type;
pub mod reset_type;
pub mod search_type;
mod sorted_choice_views;
pub mod submit_type;
pub mod tel_type;
pub mod text_type;
pub mod textarea_type;
pub mod time_type;
pub mod timezone_type;
pub mod transformation_failure_extension;
pub mod ulid_type;
pub mod url_type;
pub mod uuid_type;
pub mod week_type;

pub use birthday_type::BirthdayType;
pub use bounds_type::BoundsType;
pub use button_type::ButtonType;
pub use checkbox_type::CheckboxType;
pub use choice_type::ChoiceType;
pub use collection_type::CollectionType;
pub use color_type::ColorType;
pub use country_type::CountryType;
pub use currency_type::CurrencyType;
pub use date_interval_type::DateIntervalType;
pub use date_time_type::DateTimeType;
pub use date_type::DateType;
pub use email_type::EmailType;
pub use enum_type::EnumType;
pub use file_type::FileType;
pub use form_type::FormType;
pub use hidden_type::HiddenType;
pub use integer_type::IntegerType;
pub use language_type::LanguageType;
pub use locale_type::LocaleType;
pub use money_type::MoneyType;
pub use number_type::NumberType;
pub use password_type::PasswordType;
pub use percent_type::PercentType;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
pub use polymorphic_collection_type::PolymorphicCollectionType;
pub use radio_type::RadioType;
pub use range_type::RangeType;
pub use repeated_type::RepeatedType;
pub use reset_type::ResetType;
pub use search_type::SearchType;
pub use submit_type::SubmitType;
use symfony_options_resolver::exception::Error as ResolverError;
pub use tel_type::TelType;
pub use text_type::TextType;
pub use textarea_type::TextareaType;
pub use time_type::TimeType;
pub use timezone_type::TimezoneType;
pub use transformation_failure_extension::TransformationFailureExtension;
pub use ulid_type::UlidType;
pub use url_type::UrlType;
pub use uuid_type::UuidType;
pub use week_type::WeekType;

use crate::exception::Error;

/// `$options[$name]`, or `null`.
pub(crate) fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$options[$name]` as an array, or `[]`.
pub(crate) fn array_option(options: &PhpArray, name: &str) -> PhpArray {
    match options.get(&Key::from(name)) {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// An options resolver error, thrown through a type's method.
pub(crate) fn resolver_error(error: &ResolverError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}
