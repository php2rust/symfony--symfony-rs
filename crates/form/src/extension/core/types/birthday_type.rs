//! Port of Symfony\Component\Form\Extension\Core\Type\BirthdayType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/BirthdayType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::date_type::{self, current_year, range};
use super::{array_option, option, resolver_error};
use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `BirthdayType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\BirthdayType";

/// `BirthdayType`: a date of the last 120 years.
#[derive(Debug, Default, Clone, Copy)]
pub struct BirthdayType;

/// `min($values)` or `max($values)` of the years, as integers.
fn year_bound(years: &PhpArray, max: bool) -> i64 {
    let years = years
        .values()
        .map(php2rs_compatibility_tools::value::ops::to_int);
    if max { years.max() } else { years.min() }.unwrap_or(0)
}

impl FormTypeInterface for BirthdayType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let year = current_year();
        (|| {
            resolver.set_defaults([
                ("years", range(year - 120, year)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid birthdate."),
                ),
            ])?;

            resolver.set_allowed_types("years", "array")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(date_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "birthday".to_owned()
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        if option(options, "widget").identical(&Value::from("single_text")) {
            let years = array_option(options, "years");
            view.with_vars(|vars| {
                let mut attr = match vars.get(&Key::from("attr")) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                for (name, value) in [
                    ("min", format!("{}-01-01", year_bound(&years, false))),
                    ("max", format!("{}-12-31", year_bound(&years, true))),
                ] {
                    if attr.get(&Key::from(name)).is_none_or(Value::is_null) {
                        attr.insert(name, Value::from(value));
                    }
                }
                vars.insert(Key::from("attr"), Value::Array(attr));
            });
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
