//! PHP's `\IntlTimeZone` objects: php-intl's [`IntlTimeZone`] as a PHP
//! object (`getID()`), for `TimezoneType`'s `intltimezone` input.
//!
//! Upstream: none

use php2rs_compatibility_tools::intl::IntlTimeZone;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `\IntlTimeZone::class`.
pub const CLASS: &str = "IntlTimeZone";

/// An `\IntlTimeZone` object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntlTimeZoneObject(pub IntlTimeZone);

/// `zone` as a PHP value.
pub fn intl_time_zone_value(zone: IntlTimeZone) -> Value {
    Value::new_object(IntlTimeZoneObject(zone))
}

/// The zone a PHP value holds ([`intl_time_zone_value`]).
pub fn intl_time_zone_of(value: &Value) -> Option<IntlTimeZone> {
    let object = value.as_object()?.downcast_ref::<IntlTimeZoneObject>()?;
    Some(object.0.clone())
}

impl PhpObject for IntlTimeZoneObject {
    fn class(&self) -> &str {
        CLASS
    }

    /// No properties: PHP compares `\IntlTimeZone` objects by their zone,
    /// which `==` sees here through the ID.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("id", Value::from(self.0.get_id()));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getID".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getID")
            .then(|| Ok(Value::from(self.0.get_id())))
    }
}
