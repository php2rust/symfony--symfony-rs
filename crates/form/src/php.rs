//! PHP functions the form component calls that php-value does not have,
//! written from PHP's documented and observed behaviour.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use symfony_type_info::class_table::{self, ClassKind};

use crate::callable::Callable;
use crate::exception::Error;

/// `round($value, $places)` in PHP's default mode (half away from zero),
/// for `$places` in `0..=22`: the same algorithm as symfony-stopwatch's
/// `php::round()`.
///
/// The result is `n / 10^places` for the integer `n` whose half-way
/// points, computed as doubles, bracket the value. Values whose scaled
/// magnitude reaches 1e16 are returned unchanged, as PHP does.
pub fn round(value: f64, places: usize) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let Some(&scale) = POWERS_OF_TEN.get(places) else {
        return value;
    };
    let magnitude = value.abs();
    let mut n = (magnitude * scale).round();
    if n >= 1e16 {
        return value;
    }
    // The estimate is at most one away from the bracketing integer.
    if n > 0.0 && magnitude < (n - 0.5) / scale {
        n -= 1.0;
    } else if magnitude >= (n + 0.5) / scale {
        n += 1.0;
    }
    (n / scale).copysign(value)
}

/// Exact powers of ten as doubles.
const POWERS_OF_TEN: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// `number_format($num, $decimals, $decimalSeparator,
/// $thousandsSeparator)`: rounded with [`round`], then written with that
/// many decimals and the separators.
pub fn number_format(
    num: f64,
    decimals: usize,
    decimal_separator: &str,
    thousands_separator: &str,
) -> String {
    let rounded = round(num, decimals);
    let text = format!("{:.*}", decimals, rounded.abs());
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (text.as_str(), None),
    };
    let mut out = String::new();
    if rounded < 0.0 && text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        out.push('-');
    }
    for (i, d) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i) % 3 == 0 {
            out.push_str(thousands_separator);
        }
        out.push(d);
    }
    if let Some(frac) = frac_part {
        out.push_str(decimal_separator);
        out.push_str(frac);
    }
    out
}

/// `isset($container[$key]) ? $container[$key] : null`, for an array or
/// a string container; any other container has no offsets.
///
/// A string offset is one byte, counted from the end when negative.
pub fn isset_offset(container: &Value, key: &Key) -> Option<Value> {
    match container {
        Value::Array(array) => array
            .get(key)
            .filter(|v| !matches!(v, Value::Null))
            .cloned(),
        Value::String(string) => {
            let Key::Int(offset) = key else {
                return None;
            };
            let bytes = string.as_bytes();
            let len = i64::try_from(bytes.len()).ok()?;
            let index = if *offset < 0 { offset + len } else { *offset };
            let index = usize::try_from(index).ok()?;
            bytes
                .get(index)
                .map(|b| Value::String(PhpString::from(vec![*b])))
        }
        _ => None,
    }
}

/// `implode('", "', $keys)`: the keys as one string.
pub fn implode_keys(keys: &[Key]) -> String {
    keys.iter()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect::<Vec<_>>()
        .join("\", \"")
}

/// `(string) $value`: an array is `"Array"` (PHP warns); an object
/// without `__toString()` throws PHP's `Error`.
///
/// # Errors
///
/// PHP's `Error` for an object that cannot be converted.
pub fn string_cast(value: &Value) -> Result<PhpString, Error> {
    if let Some(string) = value.to_php_string_or_stringable() {
        return Ok(string);
    }
    match value {
        Value::Array(_) => Ok(PhpString::from("Array")),
        _ => Err(Error::php(Thrown::new(
            "Error",
            format!(
                "Object of class {} could not be converted to string",
                value.debug_type()
            ),
            0,
        ))),
    }
}

/// `$array[$key]` used as a key: PHP's key conversion of a value.
///
/// # Errors
///
/// PHP's `TypeError` for an array or object key.
pub fn array_key(value: &Value) -> Result<Key, Error> {
    Key::from_value(value).ok_or_else(|| {
        Error::php(Thrown::new(
            "TypeError",
            format!(
                "Cannot access offset of type {} on array",
                value.debug_type()
            ),
            0,
        ))
    })
}

/// `array_search($needle, $haystack, true)`: the first key whose value is
/// identical, or `None` (`false`).
pub fn array_search_strict(needle: &Value, haystack: &PhpArray) -> Option<Key> {
    haystack
        .iter()
        .find(|(_, v)| v.identical(needle))
        .map(|(k, _)| k.clone())
}

/// `array_filter($array, $callback)`: the elements the callback accepts
/// (truthy), or the truthy elements without one; keys are kept.
///
/// # Errors
///
/// What the callback throws.
pub fn array_filter(array: &PhpArray, callback: Option<&Callable>) -> Result<PhpArray, Error> {
    let mut filtered = PhpArray::new();
    for (key, value) in array.iter() {
        let keep = match callback {
            Some(callback) => callback.call(std::slice::from_ref(value))?.is_truthy(),
            None => value.is_truthy(),
        };
        if keep {
            filtered.insert(key.clone(), value.clone());
        }
    }
    Ok(filtered)
}

/// `iterable $choices` as an array (`iterator_to_array()` for a
/// `\Traversable`).
///
/// # Errors
///
/// A `TypeError` for a value that is not iterable; what traversal throws.
pub fn iterable_to_array(value: &Value) -> Result<PhpArray, Error> {
    match value {
        Value::Array(array) => Ok(array.clone()),
        Value::Object(object) => match object.traverse() {
            Some(pairs) => {
                let mut array = PhpArray::new();
                for (key, value) in pairs.map_err(Error::php)? {
                    array.insert(array_key(&key)?, value);
                }
                Ok(array)
            }
            None => Err(not_iterable(value)),
        },
        _ => Err(not_iterable(value)),
    }
}

fn not_iterable(value: &Value) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "iterator_to_array(): Argument #1 ($iterator) must be of type Traversable|array, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// The classes that `class_exists()` knows besides PHP's own.
static DECLARED_CLASSES: std::sync::LazyLock<std::sync::Mutex<Vec<String>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

/// PHP's own classes and interfaces that forms use as data classes.
const INTERNAL_CLASSES: &[&str] = &[
    "stdClass",
    "ArrayObject",
    "ArrayAccess",
    "Countable",
    "Traversable",
    "IteratorAggregate",
    "Iterator",
    "DateTime",
    "DateTimeImmutable",
    "DateTimeInterface",
    "DateTimeZone",
    "DateInterval",
    "Stringable",
];

/// The PHP declaration of a closure of symfony/form: created in
/// `called_class`, declared in the package's `file` from `start` to `end`
/// line, with the `(type, name)` parameters (an empty type for an untyped
/// parameter). `debug:form` shows it.
pub fn closure_declaration(
    called_class: &str,
    file: &str,
    (start, end): (i64, i64),
    parameters: &[(&str, &str)],
) -> symfony_options_resolver::ClosureDeclaration {
    let mut function = php2rs_compatibility_tools::value::reflection::MethodInfo::new("{closure}");
    for (ty, name) in parameters {
        let parameter = php2rs_compatibility_tools::value::reflection::ParameterInfo::new(name);
        function = function.parameter(if ty.is_empty() {
            parameter
        } else {
            parameter.typed(ty)
        });
    }
    symfony_options_resolver::ClosureDeclaration {
        function,
        called_class: Some(called_class.to_owned()),
        file: format!("symfony/form/{file}"),
        start_line: start,
        end_line: end,
    }
}

/// `Symfony\Component\OptionsResolver\Options`, the type of a closure's
/// first parameter.
pub const OPTIONS: &str = "Symfony\\Component\\OptionsResolver\\Options";

/// Declares a class (or interface) for [`class_exists`]: data classes
/// and form types are classes the program declares. A class of type-info's
/// class table needs no declaration here.
pub fn declare_class(class: &str) {
    let class = class.trim_start_matches('\\').to_owned();
    let mut classes = DECLARED_CLASSES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !classes.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
        classes.push(class);
    }
}

/// `class_exists($class) || interface_exists($class, false)`.
pub fn class_exists(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    INTERNAL_CLASSES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
        || DECLARED_CLASSES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
        || symfony_php_classes::class_exists(class)
        || class_table::get(class).is_some_and(|entry| entry.kind != ClassKind::Trait)
}

/// `$value instanceof $class`.
pub fn instance_of(value: &Value, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    value.as_object().is_some_and(|object| {
        object.class().eq_ignore_ascii_case(class) || object.instance_of(class)
    })
}

/// Makes `clone $object` for the objects of another package, with what
/// `__clone()` throws; `None` for any other object.
pub type Cloner = fn(&Object) -> Option<Result<Object, Thrown>>;

/// The functions given to [`register_cloner`].
static CLONERS: std::sync::RwLock<Vec<Cloner>> = std::sync::RwLock::new(Vec::new());

/// Adds a function that clones the objects of another package, one time
/// for the process.
pub fn register_cloner(cloner: Cloner) {
    CLONERS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(cloner);
}

/// `clone $object`. A `stdClass` and the objects that a function of
/// [`register_cloner`] knows get a shallow copy, as PHP's; other objects
/// get a deep copy (php-value has no shallow clone), and objects that
/// cannot be copied stay shared.
///
/// # Errors
///
/// What `__clone()` throws.
pub fn clone_object(value: &Value) -> Result<Value, Error> {
    let Some(object) = value.as_object() else {
        return Ok(value.clone());
    };
    if object.class().eq_ignore_ascii_case("stdClass") {
        let copy = php2rs_compatibility_tools::value::object::StdClass::object(object.properties());
        return Ok(copy);
    }
    let cloners = CLONERS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if let Some(copy) = cloners.iter().find_map(|cloner| cloner(object)) {
        return copy.map(Value::Object).map_err(Error::php);
    }
    let copy = php2rs_compatibility_tools::value::deep_clone::deep_clone(value);
    Ok(copy.unwrap_or_else(|_| value.clone()))
}

/// `is_countable($value) && 0 === \count($value)`, and
/// `$value instanceof \Traversable && 0 === iterator_count($value)`.
pub fn is_empty_collection(value: &Value) -> Result<bool, Error> {
    match value {
        Value::Array(array) => Ok(array.is_empty()),
        Value::Object(object) => {
            if object.instance_of("Countable")
                && let Some(count) = object.call_method("count", &[])
            {
                let count = count.map_err(Error::php)?;
                return Ok(matches!(count, Value::Int(0)));
            }
            match object.traverse() {
                Some(pairs) => Ok(pairs.map_err(Error::php)?.is_empty()),
                None => Ok(false),
            }
        }
        _ => Ok(false),
    }
}

/// `array_merge(...$arrays)`: integer keys are numbered again, string
/// keys of later arrays replace earlier ones.
pub fn array_merge(arrays: &[&PhpArray]) -> PhpArray {
    let mut result = PhpArray::new();
    for array in arrays {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    // An array has fewer than `i64::MAX` elements.
                    let _ = result.push(value.clone());
                }
                Key::Str(_) => result.insert(key.clone(), value.clone()),
            }
        }
    }
    result
}

/// `array_replace($array, ...$replacements)`.
pub fn array_replace(array: &PhpArray, replacements: &[&PhpArray]) -> PhpArray {
    let mut result = array.clone();
    for replacement in replacements {
        for (key, value) in replacement.iter() {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `array_replace_recursive($array, $replacement)`: where both hold an
/// array under a key, the arrays are replaced recursively.
pub fn array_replace_recursive(array: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut result = array.clone();
    for (key, value) in replacement.iter() {
        let merged = match (result.get(key), value) {
            (Some(Value::Array(base)), Value::Array(value)) => {
                Value::Array(array_replace_recursive(base, value))
            }
            _ => value.clone(),
        };
        result.insert(key.clone(), merged);
    }
    result
}

/// How [`new_instance`] and [`new_instance_args`] make an object.
#[derive(Clone)]
enum ClassConstructor {
    /// Gives the object before `__construct()` runs.
    Object(std::sync::Arc<dyn Fn() -> Value + Send + Sync>),
    /// `new $class(...$arguments)`.
    Constructed(std::sync::Arc<Construct>),
}

/// `new $class(...$arguments)`: the object after `__construct()`.
type Construct = dyn Fn(&[Value]) -> Result<Object, Thrown> + Send + Sync;

/// The classes [`new_instance`] can make, by lower-case name.
static CONSTRUCTORS: std::sync::LazyLock<std::sync::Mutex<Vec<(String, ClassConstructor)>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

fn add_constructor(class: &str, constructor: ClassConstructor) {
    let class = class.trim_start_matches('\\');
    declare_class(class);
    let key = class.to_ascii_lowercase();
    let mut constructors = CONSTRUCTORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(entry) = constructors.iter_mut().find(|(name, _)| *name == key) {
        entry.1 = constructor;
    } else {
        constructors.push((key, constructor));
    }
}

/// Declares a class that `new $class()` can make (a data class).
///
/// For a class whose constructor takes arguments, `constructor` gives the
/// object before `__construct()` runs ([`new_instance_args`]). A class
/// declared with symfony-php-classes needs no call of this function.
pub fn register_class(class: &str, constructor: impl Fn() -> Value + Send + Sync + 'static) {
    add_constructor(
        class,
        ClassConstructor::Object(std::sync::Arc::new(constructor)),
    );
}

/// Declares a class whose objects `construct` makes from the arguments of
/// `new $class(...$arguments)`, with what `__construct()` does and throws.
pub fn register_constructor(
    class: &str,
    construct: impl Fn(&[Value]) -> Result<Object, Thrown> + Send + Sync + 'static,
) {
    add_constructor(
        class,
        ClassConstructor::Constructed(std::sync::Arc::new(construct)),
    );
}

/// `new $class(...$arguments)`: the object of a class given to
/// [`register_class`] or [`register_constructor`], or declared with
/// symfony-php-classes, its constructor run with the arguments.
///
/// # Errors
///
/// As [`new_instance`], and what the constructor throws.
pub fn new_instance_args(class: &str, arguments: &[Value]) -> Result<Value, Error> {
    match class_constructor(class) {
        Some(ClassConstructor::Object(constructor)) => {
            let instance = constructor();
            if let Some(object) = instance.as_object() {
                php2rs_compatibility_tools::value::reflection::engine::call(
                    object,
                    "__construct",
                    arguments,
                )
                .map_err(Error::php)?;
            }
            return Ok(instance);
        }
        Some(ClassConstructor::Constructed(construct)) => {
            return construct(arguments).map(Value::Object).map_err(Error::php);
        }
        None => {}
    }
    if symfony_php_classes::class_exists(class) {
        return symfony_php_classes::new_instance(class, arguments)
            .map(Value::Object)
            .map_err(Error::php);
    }
    new_instance(class)
}

/// The constructor given to [`register_class`] or [`register_constructor`].
fn class_constructor(class: &str) -> Option<ClassConstructor> {
    let key = class.trim_start_matches('\\').to_ascii_lowercase();
    CONSTRUCTORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find_map(|(name, constructor)| (*name == key).then(|| constructor.clone()))
}

/// `new $class()`: `stdClass`, `ArrayObject`, a class given to
/// [`register_class`] or [`register_constructor`], or one declared with symfony-php-classes.
///
/// # Errors
///
/// PHP's `Error` `Class "..." not found` for any other class, and what a
/// constructor of [`register_constructor`] throws.
pub fn new_instance(class: &str) -> Result<Value, Error> {
    let class = class.trim_start_matches('\\');
    if class.eq_ignore_ascii_case("stdClass") {
        return Ok(php2rs_compatibility_tools::value::object::StdClass::object(
            PhpArray::new(),
        ));
    }
    if class.eq_ignore_ascii_case("ArrayObject") {
        return Ok(Value::new_object(
            php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
        ));
    }
    match class_constructor(class) {
        Some(ClassConstructor::Object(constructor)) => return Ok(constructor()),
        Some(ClassConstructor::Constructed(construct)) => {
            return construct(&[]).map(Value::Object).map_err(Error::php);
        }
        None => {}
    }
    if symfony_php_classes::class_exists(class) {
        return symfony_php_classes::new_instance(class, &[])
            .map(Value::Object)
            .map_err(Error::php);
    }
    Err(Error::php(Thrown::new(
        "Error",
        format!("Class \"{class}\" not found"),
        0,
    )))
}

/// The cases of an enum, in declaration order: `$class::cases()`.
pub type EnumCases = fn() -> Vec<Value>;

/// The enums the program declares, by lower-case name: backed or not,
/// and their cases.
static ENUMS: std::sync::LazyLock<std::sync::Mutex<Vec<(String, bool, EnumCases)>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

/// Declares `enum $class` (`backed`: `enum $class: int|string`) for
/// [`enum_exists`] and [`enum_cases`]. PHP knows every enum it loads.
pub fn register_enum(class: &str, backed: bool, cases: EnumCases) {
    let class = class.trim_start_matches('\\');
    declare_class(class);
    let key = class.to_ascii_lowercase();
    let mut enums = ENUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    enums.retain(|(name, ..)| *name != key);
    enums.push((key, backed, cases));
}

/// The declaration of an enum: backed or not, and its cases.
fn enum_declaration(class: &str) -> Option<(bool, EnumCases)> {
    let key = class.trim_start_matches('\\').to_ascii_lowercase();
    ENUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find_map(|(name, backed, cases)| (*name == key).then_some((*backed, *cases)))
}

/// `enum_exists($class)`.
pub fn enum_exists(class: &str) -> bool {
    enum_declaration(class).is_some()
}

/// `is_a($class, \BackedEnum::class, true)`.
pub fn is_backed_enum(class: &str) -> bool {
    enum_declaration(class).is_some_and(|(backed, _)| backed)
}

/// `$class::cases()` of a declared enum.
pub fn enum_cases(class: &str) -> Option<Vec<Value>> {
    enum_declaration(class).map(|(_, cases)| cases())
}

/// `new \DateInterval($duration)`.
///
/// # Errors
///
/// PHP's `DateMalformedIntervalStringException` for a bad duration; an
/// `Unsupported` error for a duration php-value does not read.
pub fn new_date_interval(
    duration: &[u8],
) -> Result<php2rs_compatibility_tools::value::date_interval::DateInterval, Error> {
    match php2rs_compatibility_tools::value::date_interval::DateInterval::new(duration) {
        Ok(Ok(interval)) => Ok(interval),
        Ok(Err(message)) => Err(Error::php(Thrown::new(
            "DateMalformedIntervalStringException",
            message,
            0,
        ))),
        Err(unsupported) => Err(Error::php(Thrown::new(
            "Unsupported",
            format!("DateInterval: {}", unsupported.0),
            0,
        ))),
    }
}

/// `$value instanceof \DateInterval`: the interval.
pub fn date_interval_of(
    value: &Value,
) -> Option<&php2rs_compatibility_tools::value::date_interval::DateInterval> {
    value
        .as_object()?
        .downcast_ref::<php2rs_compatibility_tools::value::date_interval::DateInterval>()
}

/// An error of the intl classes, as PHP throws it: `IntlException` or
/// `ValueError`. A call this port does not do is a `RuntimeException`.
pub fn intl_error(error: php2rs_compatibility_tools::intl_format::Error) -> Error {
    match error {
        php2rs_compatibility_tools::intl_format::Error::IntlException(message) => {
            Error::php(Thrown::new("IntlException", message, 0))
        }
        php2rs_compatibility_tools::intl_format::Error::ValueError(message) => {
            Error::php(Thrown::new("ValueError", message, 0))
        }
        php2rs_compatibility_tools::intl_format::Error::Unsupported(message) => {
            Error::new(crate::exception::Class::Runtime, message)
        }
    }
}

#[expect(clippy::float_cmp, reason = "PHP compares the doubles exactly")]
/// PHP 8.4 `round($value, 0, $mode)` for `PHP_ROUND_HALF_UP` (1),
/// `PHP_ROUND_HALF_DOWN` (2) and `PHP_ROUND_HALF_EVEN` (3).
pub fn round_half(value: f64, mode: i32) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let integral = value.trunc();
    if integral == value || integral.abs() >= 1e16 {
        return value;
    }
    let edge = integral.abs() + 0.5;
    let magnitude = value.abs();
    let away = match mode {
        2 => magnitude > edge,
        3 => magnitude > edge || (magnitude == edge && (integral % 2.0).abs() == 1.0),
        _ => magnitude >= edge,
    };
    if away {
        integral + 1.0_f64.copysign(value)
    } else {
        integral
    }
}

/// PHP's `HALF_UP` round mode.
pub const PHP_ROUND_HALF_UP: i32 = 1;
/// PHP's `HALF_DOWN` round mode.
pub const PHP_ROUND_HALF_DOWN: i32 = 2;
/// PHP's `HALF_EVEN` round mode.
pub const PHP_ROUND_HALF_EVEN: i32 = 3;

/// `mb_strlen(substr($text, 0, $offset), 'UTF-8')`: the characters
/// before a byte offset (a partial character counts as one).
pub fn byte_offset_to_chars(text: &str, offset: i64) -> usize {
    let bytes = text.as_bytes();
    let end = usize::try_from(offset.max(0))
        .unwrap_or(usize::MAX)
        .min(bytes.len());
    bytes[..end].iter().filter(|&&b| (b & 0xc0) != 0x80).count()
}

/// `trim($text, $characters)`: the bytes of `characters` cut from both
/// ends.
pub fn trim_bytes(text: &str, characters: &[u8]) -> String {
    let bytes = text.as_bytes();
    let start = bytes
        .iter()
        .position(|b| !characters.contains(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !characters.contains(b))
        .map_or(start, |p| p + 1);
    String::from_utf8_lossy(&bytes[start..end.max(start)]).into_owned()
}
