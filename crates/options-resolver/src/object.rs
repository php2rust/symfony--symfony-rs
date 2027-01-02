//! The resolver as a PHP object, for code that keeps PHP's shape: the
//! services of an application that call `new OptionsResolver()` and give it
//! PHP closures.
//!
//! PHP reads the type of a closure's first parameter to know that a default
//! is lazy. A Rust closure has no such type, so [`lazy_default`] marks it.
//!
//! Upstream: symfony/options-resolver OptionsResolver.php OptionConfigurator.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, request_objects,
};

use crate::exception::Error;
use crate::options_resolver::{
    AllowedClosure, AllowedValue, AllowedValues, DEFAULT_DEPRECATION_MESSAGE, DefaultValue,
    DeprecationMessage, NestedClosure, OptionClosure, OptionsResolver,
};

/// `Symfony\Component\OptionsResolver\OptionConfigurator`.
const CONFIGURATOR: &str = "Symfony\\Component\\OptionsResolver\\OptionConfigurator";
const OPTIONS: &str = "Symfony\\Component\\OptionsResolver\\Options";

/// The methods of the resolver that an application can call.
const METHODS: [&str; 30] = [
    "setDefault",
    "setDefaults",
    "hasDefault",
    "setRequired",
    "isRequired",
    "getRequiredOptions",
    "isMissing",
    "getMissingOptions",
    "setDefined",
    "isDefined",
    "getDefinedOptions",
    "setOptions",
    "isNested",
    "setDeprecated",
    "isDeprecated",
    "setNormalizer",
    "addNormalizer",
    "setAllowedValues",
    "addAllowedValues",
    "setAllowedTypes",
    "addAllowedTypes",
    "define",
    "setInfo",
    "getInfo",
    "setPrototype",
    "isPrototype",
    "remove",
    "clear",
    "resolve",
    "setIgnoreUndefined",
];

/// The methods of the configurator that set something, with the method of
/// the resolver that does it.
const CONFIGURES: [(&str, &str); 8] = [
    ("default", "setDefault"),
    ("required", "setRequired"),
    ("deprecated", "setDeprecated"),
    ("normalize", "setNormalizer"),
    ("info", "setInfo"),
    ("options", "setOptions"),
    ("allowedTypes", "setAllowedTypes"),
    ("allowedValues", "setAllowedValues"),
];

/// The resolver as a value: `new OptionsResolver()` when `resolver` is a
/// new one.
pub fn resolver_value(resolver: &OptionsResolver) -> Value {
    let object = Arc::new_cyclic(|this| ResolverObject {
        resolver: resolver.handle(),
        this: Weak::clone(this),
    });
    // A closure among the options often holds `$options`.
    request_objects::add(|| {
        let object: Weak<dyn PhpObject> = object.this.clone();
        object
    });
    Value::Object(object)
}

/// The resolver of a value that [`resolver_value`] made.
pub fn resolver_of(value: &Value) -> Option<OptionsResolver> {
    let object = value.as_object()?.downcast_ref::<ResolverObject>()?;
    Some(object.resolver.handle())
}

/// A closure with a first parameter of the type `Options`, for a closure
/// that does not declare its parameters (`Closure::with_reflection()`):
/// `setDefault()` keeps it as a lazy default. `previous` tells whether it
/// has a second parameter, for the value of the default before it.
pub fn lazy_default(closure: Closure, previous: bool) -> Value {
    Value::new_object(LazyDefault { closure, previous })
}

/// The closure of [`lazy_default`].
#[derive(Debug)]
struct LazyDefault {
    closure: Closure,
    previous: bool,
}

impl PhpObject for LazyDefault {
    fn class(&self) -> &str {
        Closure::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.closure.call_method(name, arguments)
    }
}

/// A resolver as a PHP object.
#[derive(Debug)]
struct ResolverObject {
    resolver: OptionsResolver,
    /// The object itself, which the setters give back.
    this: Weak<Self>,
}

/// The arguments of a call.
struct Arguments<'a> {
    method: &'a str,
    values: &'a [Value],
}

impl Arguments<'_> {
    fn get(&self, index: usize) -> Value {
        self.values.get(index).cloned().unwrap_or_default()
    }

    fn text(&self, index: usize) -> String {
        to_php_string(&self.get(index))
            .to_string_lossy()
            .into_owned()
    }

    /// The name of the option, the first argument.
    fn option(&self) -> Key {
        Key::from(to_php_string(&self.get(0)))
    }

    fn flag(&self, index: usize, default: bool) -> bool {
        self.values.get(index).map_or(default, Value::is_truthy)
    }

    /// A `string|array` argument.
    fn names(&self, index: usize) -> Vec<String> {
        let text = |value: &Value| to_php_string(value).to_string_lossy().into_owned();
        match self.get(index) {
            Value::Array(names) => names.values().map(text).collect(),
            name => vec![text(&name)],
        }
    }

    /// An `array` argument.
    fn array(&self, index: usize) -> Result<PhpArray, Thrown> {
        match self.get(index) {
            Value::Array(array) => Ok(array),
            other => Err(self.type_error(index, "array", &other)),
        }
    }

    /// A `\Closure` argument.
    fn closure(&self, index: usize) -> Result<Value, Thrown> {
        let value = self.get(index);
        if is_closure(&value) {
            Ok(value)
        } else {
            Err(self.type_error(index, Closure::CLASS, &value))
        }
    }

    fn type_error(&self, index: usize, expected: &str, given: &Value) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{}::{}(): Argument #{} must be of type {expected}, {} given",
                OptionsResolver::CLASS,
                self.method,
                index + 1,
                given.debug_type()
            ),
            0,
        )
    }
}

/// `(string) $value`.
fn to_php_string(value: &Value) -> PhpString {
    value.to_php_string_or_stringable().unwrap_or_default()
}

fn is_closure(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.class() == Closure::CLASS)
}

/// `$closure(...$arguments)`.
fn call(closure: &Value, arguments: &[Value]) -> Result<Value, Error> {
    let called = closure
        .as_object()
        .and_then(|object| object.call_method("__invoke", arguments));
    match called {
        Some(result) => result.map_err(Error::from),
        None => Err(Error::other("Error", "Value not callable")),
    }
}

/// A closure of the form `function (Options $options, $value)`.
fn option_closure(closure: Value) -> OptionClosure {
    OptionClosure::new(move |options, value| call(&closure, &[resolver_value(options), value]))
}

/// Whether the named type of a parameter is `Options`, also `?Options`.
fn is_options(ty: &Type) -> bool {
    match ty {
        Type::Named(name) => name.eq_ignore_ascii_case(OPTIONS),
        Type::Union(types) => match types.as_slice() {
            [Type::Named(name), Type::Named(null)] => {
                null == "null" && name.eq_ignore_ascii_case(OPTIONS)
            }
            _ => false,
        },
        Type::Intersection(_) => false,
    }
}

/// For a closure that `setDefault()` keeps as a lazy default: whether it has
/// a second parameter.
fn lazy_closure(value: &Value) -> Option<bool> {
    let object = value.as_object()?;
    if let Some(lazy) = object.downcast_ref::<LazyDefault>() {
        return Some(lazy.previous);
    }
    let parameters = &object.downcast_ref::<Closure>()?.reflection()?.parameters;
    let options = parameters.first()?.ty.as_ref().is_some_and(is_options);
    options.then_some(parameters.len() > 1)
}

fn default_value(value: Value) -> DefaultValue {
    match lazy_closure(&value) {
        Some(previous) => DefaultValue::Lazy {
            closure: option_closure(value),
            previous,
        },
        None => DefaultValue::Value(value),
    }
}

/// `\is_array($allowedValues) ? $allowedValues : [$allowedValues]`.
fn allowed_values(value: Value) -> AllowedValues {
    let allowed = |value: Value| {
        if is_closure(&value) {
            AllowedValue::Closure(AllowedClosure::new(move |given| {
                call(&value, std::slice::from_ref(given)).map(|accepted| accepted.is_truthy())
            }))
        } else {
            AllowedValue::Value(value)
        }
    };
    match value {
        Value::Array(values) => AllowedValues(
            values
                .iter()
                .map(|(key, value)| (key.clone(), allowed(value.clone())))
                .collect(),
        ),
        value => allowed(value).into(),
    }
}

fn nested(closure: Value) -> NestedClosure {
    NestedClosure::new(move |resolver, parent| {
        call(
            &closure,
            &[resolver_value(resolver), resolver_value(parent)],
        )
        .map(drop)
    })
}

fn keys(keys: Vec<Key>) -> Value {
    PhpArray::list(keys.into_iter().map(|key| key.to_value())).into()
}

impl ResolverObject {
    fn this(&self) -> Value {
        match self.this.upgrade() {
            Some(this) => Value::Object(this),
            None => resolver_value(&self.resolver),
        }
    }

    /// A method that reads; `None` for a method that sets.
    fn read(&self, arguments: &Arguments<'_>) -> Option<Result<Value, Thrown>> {
        let resolver = &self.resolver;
        let option = || arguments.option();
        Some(Ok(match arguments.method {
            "hasDefault" => resolver.has_default(option()).into(),
            "isRequired" => resolver.is_required(option()).into(),
            "getRequiredOptions" => keys(resolver.get_required_options()),
            "isMissing" => resolver.is_missing(option()).into(),
            "getMissingOptions" => keys(resolver.get_missing_options()),
            "isDefined" => resolver.is_defined(option()).into(),
            "getDefinedOptions" => keys(resolver.get_defined_options()),
            "isNested" => resolver.is_nested(option()).into(),
            "isDeprecated" => resolver.is_deprecated(option()).into(),
            "isPrototype" => resolver.is_prototype().into(),
            "getInfo" => match resolver.get_info(option()) {
                Ok(info) => info.map_or(Value::Null, Value::from),
                Err(error) => return Some(Err(error.into())),
            },
            "resolve" => {
                let options = if arguments.values.is_empty() {
                    Ok(PhpArray::new())
                } else {
                    arguments.array(0)
                };
                return Some(options.and_then(|options| Ok(resolver.resolve(&options)?.into())));
            }
            "define" => {
                return Some(
                    resolver
                        .set_defined_key(option())
                        .map(|_| self.configurator(option()))
                        .map_err(Thrown::from),
                );
            }
            _ => return None,
        }))
    }

    /// A method that gives `$this`.
    fn set(&self, arguments: &Arguments<'_>) -> Result<(), Thrown> {
        let resolver = &self.resolver;
        let option = || arguments.option();
        match arguments.method {
            "setDefault" => resolver.set_default(option(), default_value(arguments.get(1)))?,
            "setDefaults" => {
                let defaults = arguments.array(0)?;
                resolver.set_defaults(
                    defaults
                        .iter()
                        .map(|(key, value)| (key.clone(), default_value(value.clone()))),
                )?
            }
            "setRequired" => resolver.set_required(arguments.names(0))?,
            "setDefined" => resolver.set_defined(arguments.names(0))?,
            "setOptions" => resolver.set_options(option(), nested(arguments.closure(1)?))?,
            "setDeprecated" => {
                let message = match arguments.values.get(3) {
                    None => DEFAULT_DEPRECATION_MESSAGE.into(),
                    Some(message) if is_closure(message) => {
                        DeprecationMessage::Closure(option_closure(message.clone()))
                    }
                    Some(message) => DeprecationMessage::Text(to_php_string(message)),
                };
                resolver.set_deprecated(
                    option(),
                    &arguments.text(1),
                    &arguments.text(2),
                    message,
                )?
            }
            "setNormalizer" => {
                resolver.set_normalizer(option(), option_closure(arguments.closure(1)?))?
            }
            "addNormalizer" => resolver.add_normalizer(
                option(),
                option_closure(arguments.closure(1)?),
                arguments.flag(2, false),
            )?,
            "setAllowedValues" => {
                resolver.set_allowed_values(option(), allowed_values(arguments.get(1)))?
            }
            "addAllowedValues" => {
                resolver.add_allowed_values(option(), allowed_values(arguments.get(1)))?
            }
            "setAllowedTypes" => resolver.set_allowed_types(option(), arguments.names(1))?,
            "addAllowedTypes" => resolver.add_allowed_types(option(), arguments.names(1))?,
            "setInfo" => resolver.set_info(option(), &arguments.text(1))?,
            "setPrototype" => resolver.set_prototype(arguments.flag(0, false))?,
            "remove" => resolver.remove(arguments.names(0))?,
            "clear" => resolver.clear()?,
            _ => resolver.set_ignore_undefined(arguments.flag(0, true)),
        };
        Ok(())
    }

    fn configurator(&self, option: Key) -> Value {
        let resolver = self.this();
        Value::Object(Arc::new_cyclic(|this| ConfiguratorObject {
            option,
            resolver,
            this: Weak::clone(this),
        }))
    }
}

impl PhpObject for ResolverObject {
    fn class(&self) -> &str {
        OptionsResolver::CLASS
    }

    fn release(&self) -> Vec<Value> {
        vec![Value::Array(self.resolver.take_resolved())]
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [OptionsResolver::CLASS, OPTIONS, "ArrayAccess", "Countable"]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let first = || arguments.first().cloned().unwrap_or_default();
        match name.to_ascii_lowercase().as_str() {
            "offsetget" => {
                let trigger = arguments.get(1).is_none_or(Value::is_truthy);
                let option = to_php_string(&first());
                return Some(Ok(match self.resolver.offset_get_with(option, trigger) {
                    Ok(value) => value,
                    Err(error) => return Some(Err(error.into())),
                }));
            }
            "offsetexists" => return Some(self.offset_exists(&first())?.map(Value::from)),
            "count" => return Some(self.php_count()?.map(Value::from)),
            _ => {}
        }
        let method = METHODS
            .into_iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        let arguments = Arguments {
            method,
            values: arguments,
        };
        Some(
            self.read(&arguments)
                .unwrap_or_else(|| self.set(&arguments).map(|()| self.this())),
        )
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        let value = self.resolver.offset_get(to_php_string(offset));
        Some(value.map_err(Thrown::from))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let exists = self.resolver.offset_exists(to_php_string(offset));
        Some(exists.map_err(Thrown::from))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        let offset = offset.map_or_default(to_php_string);
        let set = self.resolver.offset_set(offset, value);
        Some(set.map_err(Thrown::from))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        let unset = self.resolver.offset_unset(to_php_string(offset));
        Some(unset.map_err(Thrown::from))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        let count = self.resolver.count();
        Some(
            count
                .map(|count| i64::try_from(count).unwrap_or(i64::MAX))
                .map_err(Thrown::from),
        )
    }
}

/// What `define()` gives: the configurator of one option.
#[derive(Debug)]
struct ConfiguratorObject {
    option: Key,
    resolver: Value,
    this: Weak<Self>,
}

impl ConfiguratorObject {
    /// `$this->resolver->$method(...$arguments)`.
    fn forward(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.resolver.as_object()?.call_method(method, arguments)
    }
}

impl PhpObject for ConfiguratorObject {
    fn class(&self) -> &str {
        CONFIGURATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        CONFIGURES
            .iter()
            .map(|(method, _)| *method)
            .chain(["define", "ignoreUndefined"])
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("define") {
            return self.forward("define", arguments);
        }
        let result = if name.eq_ignore_ascii_case("ignoreUndefined") {
            self.forward("setIgnoreUndefined", arguments)
        } else {
            let (method, setter) = CONFIGURES
                .iter()
                .find(|(method, _)| method.eq_ignore_ascii_case(name))?;
            let mut all = vec![self.option.to_value()];
            if method.starts_with("allowed") {
                // The variadic parameter of the method.
                all.push(PhpArray::list(arguments.iter().cloned()).into());
            } else {
                all.extend(arguments.iter().cloned());
            }
            self.forward(setter, &all)
        }?;
        Some(result.map(|_| {
            self.this
                .upgrade()
                .map_or(Value::Null, |this| Value::Object(this))
        }))
    }
}
