//! A name converter as a PHP object, and an object of an application's own
//! class as a name converter: the methods are called by name.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::name_converter::NameConverterInterface;
use crate::{Context, Error, Result};

/// `NameConverterInterface::class`.
pub const NAME_CONVERTER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface";

/// A name converter of this port as a PHP object.
pub struct NameConverterObject {
    types: &'static [&'static str],
    converter: Arc<dyn NameConverterInterface>,
}

impl fmt::Debug for NameConverterObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NameConverterObject")
            .field("class", &self.types.first())
            .finish_non_exhaustive()
    }
}

impl NameConverterObject {
    /// `converter` as an object of `types[0]`, an instance of every class
    /// and interface in `types`.
    pub fn value(
        types: &'static [&'static str],
        converter: Arc<dyn NameConverterInterface>,
    ) -> Value {
        Value::new_object(Self { types, converter })
    }

    /// The name converter that `value` holds, or the object of an
    /// application's own class.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn NameConverterInterface>> {
        let object = value.as_object()?;
        if let Some(object) = object.downcast_ref::<Self>() {
            return Some(Arc::clone(&object.converter));
        }
        object
            .instance_of(NAME_CONVERTER_INTERFACE)
            .then(|| Arc::new(OwnNameConverter(object.clone())) as Arc<_>)
    }
}

impl PhpObject for NameConverterObject {
    fn class(&self) -> &str {
        self.types.first().copied().unwrap_or_default()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.types.iter().any(|ty| ty.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["normalize", "denormalize"].map(str::to_owned).to_vec()
    }

    /// `normalize()` and `denormalize()`, with `$propertyName`, `$class`,
    /// `$format` and `$context`.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let convert = match name.to_ascii_lowercase().as_str() {
            "normalize" => NameConverterInterface::normalize,
            "denormalize" => NameConverterInterface::denormalize,
            _ => return None,
        };
        let text = |index: usize| {
            let value = arguments.get(index).filter(|value| !value.is_null())?;
            value
                .to_php_string()
                .map(|text| text.to_string_lossy().into_owned())
        };
        let context = arguments.get(3).and_then(Value::as_array).cloned();
        let converted = convert(
            &*self.converter,
            &text(0).unwrap_or_default(),
            text(1).as_deref(),
            text(2).as_deref(),
            &context.unwrap_or_default(),
        );
        Some(
            converted
                .map(Value::from)
                .map_err(|error| error.to_thrown()),
        )
    }
}

/// An object of an application's class.
#[derive(Debug)]
struct OwnNameConverter(Object);

impl OwnNameConverter {
    /// `$object->$method($propertyName, $class, $format, $context)`.
    fn call(
        &self,
        method: &str,
        (name, class, format): (&str, Option<&str>, Option<&str>),
        context: &Context,
    ) -> Result<String> {
        let optional = |text: Option<&str>| text.map_or(Value::Null, Value::from);
        let arguments = [
            name.into(),
            optional(class),
            optional(format),
            context.clone().into(),
        ];
        let object = &self.0;
        let converted = object.call_method(method, &arguments).unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
                0,
            ))
        });
        let converted = converted.map_err(Error::php)?;
        let text = converted.to_php_string().unwrap_or_default();
        Ok(text.to_string_lossy().into_owned())
    }
}

impl NameConverterInterface for OwnNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.call("normalize", (property_name, class, format), context)
    }

    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.call("denormalize", (property_name, class, format), context)
    }
}
