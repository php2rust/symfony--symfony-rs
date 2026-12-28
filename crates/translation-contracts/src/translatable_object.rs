//! A translatable message as a PHP object value: [`TranslatableObject`]
//! holds any [`TranslatableInterface`] (an anonymous class of a test, a
//! user class), and [`TranslatableObject::of`] gives it back.
//!
//! Symfony's own `TranslatableMessage` is its own object (in
//! symfony/translation); code that takes any translatable checks both.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::TranslatableInterface;
use crate::translator_object::TranslatorObject;

/// `Symfony\Contracts\Translation\TranslatableInterface`.
pub const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// A [`TranslatableInterface`] as a PHP object of a class.
#[derive(Clone)]
pub struct TranslatableObject {
    class: String,
    translatable: Arc<dyn TranslatableInterface>,
    /// The object that is translatable, for its properties and methods.
    object: Option<Object>,
}

impl fmt::Debug for TranslatableObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslatableObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl TranslatableObject {
    /// `translatable` as an object of `class`.
    pub fn new(class: &str, translatable: Arc<dyn TranslatableInterface>) -> Self {
        Self {
            class: class.to_owned(),
            translatable,
            object: None,
        }
    }

    /// `translatable` as `object`, an object with properties and methods
    /// whose class implements `TranslatableInterface`: a case of an enum,
    /// for example.
    pub fn of_object(object: Object, translatable: Arc<dyn TranslatableInterface>) -> Self {
        Self {
            class: object.class().to_owned(),
            translatable,
            object: Some(object),
        }
    }

    /// The object as a value.
    #[must_use]
    pub fn value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The translatable of a [`TranslatableObject`] value.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn TranslatableInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        Some(Arc::clone(&object.downcast_ref::<Self>()?.translatable))
    }
}

/// `$translatable->trans(...$arguments)`, for the `call_method()` of an
/// object of `class`.
pub fn call_trans(
    translatable: &dyn TranslatableInterface,
    class: &str,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let translator = arguments.first().unwrap_or(&Value::Null);
    let Some(translator) = TranslatorObject::of(translator) else {
        return Err(Thrown::new(
            "TypeError",
            format!(
                "{class}::trans(): Argument #1 ($translator) must be of type Symfony\\Contracts\\Translation\\TranslatorInterface, {} given",
                translator.debug_type()
            ),
            0,
        ));
    };
    let locale = arguments
        .get(1)
        .filter(|locale| !locale.is_null())
        .and_then(Value::to_php_string)
        .map(|locale| locale.to_string_lossy().into_owned());
    translatable
        .trans(&*translator, locale.as_deref())
        .map(Value::String)
}

impl PhpObject for TranslatableObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.object
            .as_ref()
            .map_or_default(|object| object.properties())
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.object.as_ref()?.property(name)
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = self
            .object
            .as_ref()
            .map_or_default(|object| object.methods());
        if !methods
            .iter()
            .any(|name| name.eq_ignore_ascii_case("trans"))
        {
            methods.push("trans".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Some(object) = &self.object
            && let Some(result) = object.call_method(name, arguments)
        {
            return Some(result);
        }
        name.eq_ignore_ascii_case("trans")
            .then(|| call_trans(&*self.translatable, &self.class, arguments))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(TRANSLATABLE_INTERFACE)
            || self
                .object
                .as_ref()
                .is_some_and(|object| object.instance_of(class))
    }
}
