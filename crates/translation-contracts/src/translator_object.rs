//! A translator as a PHP object value: [`TranslatorObject`] holds a
//! [`TranslatorInterface`] (`trans()`, `getLocale()` and the methods a
//! service adds), and [`TranslatorObject::of`] gives the translator of
//! any translator object a container holds.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::TranslatorInterface;

/// `Symfony\Contracts\Translation\TranslatorInterface`.
pub const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";

/// The other methods of a [`TranslatorObject`]: `None` for a method it
/// does not have.
pub type Methods = Arc<dyn Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync>;

/// A translator as a PHP object: `trans()` and `getLocale()`, the
/// methods of `with_methods()`, and `instanceof` for its types.
#[derive(Clone)]
pub struct TranslatorObject {
    types: Vec<String>,
    translator: Arc<dyn TranslatorInterface>,
    methods: Option<Methods>,
    /// What the object was made from, for code that needs more than
    /// `TranslatorInterface` (see [`TranslatorObject::source_of`]).
    source: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for TranslatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslatorObject")
            .field("class", &self.types.first())
            .finish_non_exhaustive()
    }
}

fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

impl TranslatorObject {
    /// `translator` as an object of `types[0]`, an instance of every
    /// class and interface in `types`.
    pub fn new(types: &[&str], translator: Arc<dyn TranslatorInterface>) -> Self {
        Self {
            types: types.iter().map(|t| (*t).to_owned()).collect(),
            translator,
            methods: None,
            source: None,
        }
    }

    /// With what the object was made from: [`TranslatorObject::source_of`]
    /// gives it back.
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn Any + Send + Sync>) -> Self {
        self.source = Some(source);
        self
    }

    /// What a [`TranslatorObject`] value was made from
    /// ([`TranslatorObject::with_source`]).
    pub fn source_of(value: &Value) -> Option<Arc<dyn Any + Send + Sync>> {
        let Value::Object(object) = value else {
            return None;
        };
        object.downcast_ref::<Self>()?.source.clone()
    }

    /// With the other methods the object has.
    #[must_use]
    pub fn with_methods(mut self, methods: Methods) -> Self {
        self.methods = Some(methods);
        self
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The translator a value holds: a [`TranslatorObject`]'s, or one that
    /// calls the `trans()` and `getLocale()` methods of any other object.
    pub fn of(value: &Value) -> Option<Arc<dyn TranslatorInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        if let Some(translator) = object.downcast_ref::<Self>() {
            return Some(Arc::clone(&translator.translator));
        }
        object
            .instance_of(TRANSLATOR_INTERFACE)
            .then(|| Arc::new(CallingTranslator(value.clone())) as Arc<dyn TranslatorInterface>)
    }
}

/// `$parameters`, `$domain` and `$locale` as `trans()` arguments.
fn trans_arguments(
    id: Option<&[u8]>,
    parameters: &PhpArray,
    domain: Option<&str>,
    locale: Option<&str>,
) -> Vec<Value> {
    vec![
        id.map_or(Value::Null, |id| Value::String(PhpString::from(id))),
        Value::Array(parameters.clone()),
        domain.map_or(Value::Null, Value::from),
        locale.map_or(Value::Null, Value::from),
    ]
}

/// The arguments of `trans()`, from a call's values.
fn trans_call(translator: &dyn TranslatorInterface, arguments: &[Value]) -> Result<Value, Thrown> {
    let id = arguments
        .first()
        .filter(|v| !v.is_null())
        .and_then(Value::to_php_string);
    let parameters = match arguments.get(1) {
        Some(Value::Array(parameters)) => parameters.clone(),
        _ => PhpArray::new(),
    };
    let domain = arguments
        .get(2)
        .filter(|v| !v.is_null())
        .and_then(string_of);
    let locale = arguments
        .get(3)
        .filter(|v| !v.is_null())
        .and_then(string_of);
    translator
        .trans(
            id.as_ref().map(PhpString::as_bytes),
            &parameters,
            domain.as_deref(),
            locale.as_deref(),
        )
        .map(Value::String)
}

impl PhpObject for TranslatorObject {
    fn class(&self) -> &str {
        self.types.first().map_or("", String::as_str)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.types.iter().any(|t| t.eq_ignore_ascii_case(class))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Some(methods) = &self.methods
            && let Some(result) = methods(name, arguments)
        {
            return Some(result);
        }
        match name.to_ascii_lowercase().as_str() {
            "trans" => Some(trans_call(self.translator.as_ref(), arguments)),
            "getlocale" => Some(Ok(Value::from(self.translator.get_locale()))),
            _ => None,
        }
    }
}

/// Any translator object, called by its method names.
struct CallingTranslator(Value);

impl CallingTranslator {
    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let Value::Object(object) = &self.0 else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function {name}() on {}",
                    self.0.debug_type()
                ),
                0,
            ));
        };
        object.call_method(name, arguments).unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{name}()", object.class()),
                0,
            ))
        })
    }
}

impl TranslatorInterface for CallingTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let value = self.call("trans", &trans_arguments(id, parameters, domain, locale))?;
        Ok(value.to_php_string().unwrap_or_default())
    }

    fn get_locale(&self) -> String {
        self.call("getLocale", &[])
            .ok()
            .and_then(|v| string_of(&v))
            .unwrap_or_default()
    }
}
