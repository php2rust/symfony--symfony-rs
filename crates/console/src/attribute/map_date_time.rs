//! Port of Symfony\Component\Console\Attribute\MapDateTime.php: how a
//! `\DateTimeInterface` parameter is read from the command input (its
//! format, and the argument or option to read).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/MapDateTime.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};

use super::reflection::reflection_member::MemberAttribute;
use crate::exception::{ConsoleError, Result};

/// `#[MapDateTime($format, $argument, $option)]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapDateTime {
    /// The `DateTime` format, see <https://php.net/datetime.format>.
    pub format: Option<String>,
    /// The argument name to read from (defaults to parameter name).
    pub argument: Option<String>,
    /// The option name to read from (mutually exclusive with `argument`).
    pub option: Option<String>,
}

impl MapDateTime {
    /// `MapDateTime::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\MapDateTime";

    /// `new MapDateTime($format, $argument, $option)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when both an argument and an option are given.
    pub fn new(format: Option<&str>, argument: Option<&str>, option: Option<&str>) -> Result<Self> {
        // `$argument && $option`: an empty name is false.
        if argument.is_some_and(|a| !a.is_empty() && a != "0")
            && option.is_some_and(|o| !o.is_empty() && o != "0")
        {
            return Err(ConsoleError::Thrown(Thrown::new(
                "LogicException",
                "MapDateTime cannot specify both argument and option.",
                0,
            )));
        }
        Ok(Self {
            format: format.map(str::to_owned),
            argument: argument.map(str::to_owned),
            option: option.map(str::to_owned),
        })
    }

    /// `new MapDateTime(format: $format)`.
    pub fn format(format: &str) -> Self {
        Self {
            format: Some(format.to_owned()),
            ..Self::default()
        }
    }

    /// The attribute of a parameter whose class is `MapDateTime`.
    pub fn of(attribute: &MemberAttribute) -> Option<&Self> {
        match attribute {
            MemberAttribute::Other { object, .. } => object.as_object()?.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

impl php_value::PhpObject for MapDateTime {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let text = |v: &Option<String>| v.as_deref().map_or(Value::Null, Value::string);
        php_array! {
            "format" => text(&self.format),
            "argument" => text(&self.argument),
            "option" => text(&self.option),
        }
    }
}

impl From<MapDateTime> for MemberAttribute {
    fn from(attribute: MapDateTime) -> Self {
        Self::Other {
            class: MapDateTime::CLASS.to_owned(),
            object: Value::Object(Arc::new(attribute)),
        }
    }
}
