//! Shared helpers: PHP's array reads, PHPUnit's assertions, and the types
//! as `Type::generic(...)` and its siblings build them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_json_schema::{
    Configuration, Error, GeneratorOptions, Parameter, Result, Schema, SchemaDocument,
    SchemaGenerator, SchemaGeneratorInterface, class_name,
};
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpStanExtractor, ReflectionExtractor};
use symfony_type_info::reflection::Function;
use symfony_type_info::{Type, class_table};

use crate::fixtures::{fixture, parameter_constraints};

/// `SchemaGenerator::create()`, with the fixture classes declared.
pub fn create() -> SchemaGenerator {
    create_with(GeneratorOptions::default())
}

/// `SchemaGenerator::create(...)` with extensions.
pub fn create_with(extensions: GeneratorOptions) -> SchemaGenerator {
    fixture("");
    SchemaGenerator::create(extensions)
}

/// `$generator->generate($type)`.
#[track_caller]
pub fn generate(generator: &SchemaGenerator, ty: &Type) -> Schema {
    generator
        .generate(ty, &Configuration::default(), None)
        .unwrap()
}

/// `$generator->generate($type, new Configuration(), $document)`.
#[track_caller]
pub fn generate_in(generator: &SchemaGenerator, ty: &Type, document: &SchemaDocument) -> Schema {
    try_in(generator, ty, document).unwrap()
}

/// [`generate_in`], which can throw.
pub fn try_in(generator: &SchemaGenerator, ty: &Type, document: &SchemaDocument) -> Result<Schema> {
    generator.generate(ty, &Configuration::default(), Some(document))
}

/// `$generator->generate($type, $config)`.
#[track_caller]
pub fn generate_with(generator: &SchemaGenerator, ty: &Type, config: &Configuration) -> Schema {
    generator.generate(ty, config, None).unwrap()
}

/// `$generator->generateForParameters((new \ReflectionMethod($class,
/// $method))->getParameters())`.
#[track_caller]
pub fn generate_for_method(generator: &SchemaGenerator, class: &str, method: &str) -> Schema {
    let entry = class_table::get(class).unwrap();
    let info = entry.info.get_method(method).unwrap();
    let parameters: Vec<_> = info
        .parameters
        .iter()
        .map(|parameter| {
            Parameter::new(Function::Method(info), parameter)
                .with_constraints(parameter_constraints(class, method, &parameter.name))
        })
        .collect();
    generator
        .generate_for_parameters(&parameters, &Configuration::default(), None)
        .unwrap()
}

/// `createReflectionPropertyInfo()`.
pub fn create_reflection_property_info() -> PropertyInfoExtractor {
    let reflection = Arc::new(ReflectionExtractor::default());
    PropertyInfoExtractor::new(
        vec![Arc::clone(&reflection) as _],
        vec![Arc::clone(&reflection) as _],
        vec![],
        vec![Arc::clone(&reflection) as _],
        vec![reflection],
    )
}

/// `createPhpDocPropertyInfo()`.
pub fn create_php_doc_property_info() -> PropertyInfoExtractor {
    let reflection = Arc::new(ReflectionExtractor::default());
    PropertyInfoExtractor::new(
        vec![Arc::clone(&reflection) as _],
        vec![
            Arc::new(PhpStanExtractor::default()),
            Arc::clone(&reflection) as _,
        ],
        vec![],
        vec![Arc::clone(&reflection) as _],
        vec![reflection],
    )
}

// --- Arrays ---

/// A value or an array, or a reference to one.
pub trait Source {
    fn value(self) -> Value;
}

impl Source for Value {
    fn value(self) -> Value {
        self
    }
}

impl Source for &Value {
    fn value(self) -> Value {
        self.clone()
    }
}

impl Source for PhpArray {
    fn value(self) -> Value {
        self.into()
    }
}

impl Source for &PhpArray {
    fn value(self) -> Value {
        self.clone().into()
    }
}

/// `new \ArrayObject()`.
pub fn object() -> Value {
    Value::new_object(php2rs_compatibility_tools::value::object::ArrayObject::new(
        PhpArray::new(),
    ))
}

fn find(array: &Value, path: &[&str]) -> Option<Value> {
    path.iter().try_fold(array.clone(), |value, key| {
        value
            .as_array()?
            .get(&Key::from_bytes(key.as_bytes()))
            .cloned()
    })
}

/// `$array[$path[0]][$path[1]]...`.
#[track_caller]
pub fn at(array: impl Source, path: &[&str]) -> Value {
    let array = array.value();
    find(&array, path).unwrap_or_else(|| panic!("no {path:?} in {}", json(array)))
}

/// `$schema->getDefinitions()[$path[0]]...`.
#[track_caller]
pub fn definition(schema: &Schema, path: &[&str]) -> Value {
    at(schema.get_definitions(), path)
}

/// `$schema->getRoot()[$path[0]]...`.
#[track_caller]
pub fn root(schema: &Schema, path: &[&str]) -> Value {
    at(schema.get_root(), path)
}

/// `\array_key_exists($key, $array)`.
pub fn has_key(array: impl Source, key: &str) -> bool {
    find(&array.value(), &[key]).is_some()
}

/// `array_keys($array)`.
pub fn keys(array: impl Source) -> PhpArray {
    let array = array.value();
    PhpArray::list(
        array
            .as_array()
            .expect("an array")
            .keys()
            .map(Key::to_value),
    )
}

/// `$document->getDefinitionTypes()[$name]`.
pub fn type_of(document: &SchemaDocument, name: &str) -> Type {
    let types = document.get_definition_types();
    types
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no type {name}"))
        .1
}

/// `$document->getDefinitionClasses()[$name]`.
pub fn class_of(document: &SchemaDocument, name: &str) -> String {
    class_name(&type_of(document, name)).to_owned()
}

/// An expected `getDefinitionTypes()`.
pub fn types(types: &[(&str, &Type)]) -> Vec<(String, Type)> {
    types
        .iter()
        .map(|(name, ty)| ((*name).to_owned(), (*ty).clone()))
        .collect()
}

/// An expected `getDefinitionClasses()`.
pub fn classes(classes: &[(&str, &str)]) -> Vec<(String, String)> {
    classes
        .iter()
        .map(|(name, class)| ((*name).to_owned(), (*class).to_owned()))
        .collect()
}

pub fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

// --- Assertions ---

/// `json_encode($value, \JSON_UNESCAPED_SLASHES)`.
pub fn json(value: impl Source) -> String {
    json_with(value, JSON_UNESCAPED_SLASHES)
}

/// `json_encode($value, $flags)`.
pub fn json_with(value: impl Source, flags: i64) -> String {
    let encoded = encode(&value.value(), flags, 512).expect("no exception");
    encoded.json.expect("a JSON text")
}

/// `assertSame()` of values without objects.
#[track_caller]
pub fn assert_same(expected: impl Into<Value>, actual: impl Into<Value>) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        expected.identical(&actual),
        "expected {}\n     got {}",
        json(expected),
        json(actual)
    );
}

/// `assertSameSchema()`: the same JSON. `assertEquals()` of schemas is
/// checked in the same way: it tells `[]` and an empty `\ArrayObject`
/// apart, and the order of the keywords too.
#[track_caller]
pub fn assert_same_schema(expected: impl Into<Value>, actual: impl Into<Value>) {
    let pretty = JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES;
    assert_eq!(
        json_with(expected.into(), pretty),
        json_with(actual.into(), pretty)
    );
}

/// `assertEqualsCanonicalizing()` of lists.
#[track_caller]
pub fn assert_same_values(expected: &PhpArray, actual: &PhpArray) {
    let sorted = |list: &PhpArray| {
        let mut list: Vec<String> = list.values().map(|v| json(v.clone())).collect();
        list.sort();
        list
    };
    assert_eq!(sorted(expected), sorted(actual));
}

/// `expectException()` and `expectExceptionMessage()`; `class` is the
/// short name of an exception of the component.
#[track_caller]
pub fn assert_error(error: &Error, class: &str, message: &str) {
    let class = format!("Symfony\\Component\\JsonSchema\\Exception\\{class}");
    assert_eq!(class, error.class(), "{error}");
    assert_contains(message, &error.message());
}

/// `assertStringContainsString()`.
#[track_caller]
pub fn assert_contains(needle: &str, text: &str) {
    assert!(text.contains(needle), "no {needle:?} in {text:?}");
}

/// The static constructors of `Type`, by reference.
pub mod ty {
    use php2rs_compatibility_tools::value::Key;
    use symfony_type_info::{IsList, ShapeItem, Type};

    /// `Type::object($class)`.
    pub fn object(class: &str) -> Type {
        Type::object_of(class)
    }

    /// `Type::enum($class)`.
    pub fn enum_of(class: &str) -> Type {
        Type::enum_of(class, None).unwrap()
    }

    fn cloned(types: &[&Type]) -> Vec<Type> {
        types.iter().copied().cloned().collect()
    }

    pub fn generic(main: &Type, variables: &[&Type]) -> Type {
        Type::generic(main.clone(), cloned(variables)).unwrap()
    }

    pub fn union(types: &[&Type]) -> Type {
        Type::union(cloned(types)).unwrap()
    }

    pub fn intersection(types: &[&Type]) -> Type {
        Type::intersection(cloned(types)).unwrap()
    }

    pub fn nullable(ty: &Type) -> Type {
        Type::nullable(ty.clone()).unwrap()
    }

    pub fn list(value: &Type) -> Type {
        Type::list(Some(value.clone())).unwrap()
    }

    pub fn dict(value: &Type) -> Type {
        Type::dict(Some(value.clone())).unwrap()
    }

    pub fn array(value: &Type, key: &Type) -> Type {
        Type::array(Some(value.clone()), Some(key.clone()), IsList::No).unwrap()
    }

    pub fn collection(ty: &Type, value: Option<&Type>) -> Type {
        Type::collection(ty.clone(), value.cloned(), None, IsList::No).unwrap()
    }

    pub fn template(name: &str, bound: Option<&Type>) -> Type {
        Type::template(name, bound.cloned())
    }

    /// The entries of a shape: key, type, and if it is optional.
    pub type Shape<'a> = [(&'a str, &'a Type, bool)];

    fn shape(shape: &Shape<'_>) -> Vec<(Key, ShapeItem)> {
        shape
            .iter()
            .map(|(key, ty, optional)| {
                (
                    Key::from_bytes(key.as_bytes()),
                    ShapeItem::new((*ty).clone(), *optional),
                )
            })
            .collect()
    }

    /// `Type::arrayShape($shape)`.
    pub fn array_shape(entries: &Shape<'_>) -> Type {
        Type::array_shape(shape(entries), true, None, None).unwrap()
    }

    /// An array shape with extra entries.
    pub fn unsealed_shape(entries: &Shape<'_>, key: Option<&Type>, value: Option<&Type>) -> Type {
        Type::array_shape(shape(entries), false, key.cloned(), value.cloned()).unwrap()
    }

    /// `Type::objectShape($shape)`.
    pub fn object_shape(entries: &Shape<'_>) -> Type {
        Type::object_shape(shape(entries))
    }
}
