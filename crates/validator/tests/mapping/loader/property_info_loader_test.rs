//! Port of Symfony\Component\Validator\Tests\Mapping\Loader\PropertyInfoLoaderTest.php.
//!
//! The extractor stubs and the anonymous type extractors are Rust
//! structs: [`Properties`] (`getProperties()`), [`Types`] (`getType()`,
//! one type per call in order) and [`Writable`] (`isWritable()`, one
//! answer per call in order; `null` once they are used, as a PHPUnit stub
//! of `?bool` answers).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/PropertyInfoLoaderTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraint::ConstraintRef;
use php2rs_rustfony_validator::constraints::Names;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::iban::Iban;
use php2rs_rustfony_validator::constraints::not_blank::NotBlank;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::type_constraint::Type as TypeConstraint;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::MetadataFactoryInterface as _;
use php2rs_rustfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use php2rs_rustfony_validator::mapping::loader::{LoaderInterface, PropertyInfoLoader};
use php2rs_rustfony_validator::mapping::{MetadataInterface as _, MetadataRef};
use php2rs_rustfony_validator::validation::create_validator_builder;
use php2rs_rustfony_validator::validator::ValidatorInterface as _;
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyListExtractor, PropertyTypeExtractor,
};
use symfony_type_info::{Exception, IsList, Type};

use crate::class_def::{ClassDef, declare_fixtures, fixture};

/// `getProperties()` of a stub.
struct Properties(Vec<&'static str>);

impl PropertyListExtractor for Properties {
    fn get_properties(
        &self,
        _class: &str,
        _context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        Ok(Some(self.0.iter().map(|p| (*p).to_owned()).collect()))
    }
}

/// A type extractor that answers `types` in order, then the last one
/// again.
struct Types(Mutex<VecDeque<Type>>);

impl Types {
    fn new(types: Vec<Type>) -> Self {
        Self(Mutex::new(types.into()))
    }
}

impl PropertyTypeExtractor for Types {
    fn get_type(
        &self,
        _class: &str,
        _property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        let mut types = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if types.len() > 1 {
            return Ok(types.pop_front());
        }
        Ok(types.front().cloned())
    }
}

/// A type extractor that keeps the properties it is asked for.
#[derive(Default)]
struct RecordingTypes(Mutex<Vec<String>>);

impl PropertyTypeExtractor for RecordingTypes {
    fn get_type(
        &self,
        _class: &str,
        property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(property.to_owned());
        Ok(Some(Type::string()))
    }
}

/// A type extractor that throws.
struct ThrowingTypes;

impl PropertyTypeExtractor for ThrowingTypes {
    fn get_type(
        &self,
        _class: &str,
        _property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        Err(Exception::Logic("The type cannot be extracted.".to_owned()))
    }
}

/// `isWritable()` of a stub: `answers` in order, then `null`.
struct Writable(Mutex<VecDeque<Option<bool>>>);

impl Writable {
    fn new(answers: Vec<Option<bool>>) -> Self {
        Self(Mutex::new(answers.into()))
    }
}

impl PropertyAccessExtractor for Writable {
    fn is_readable(
        &self,
        _class: &str,
        _property: &str,
        _context: &Context,
    ) -> Result<Option<bool>, Exception> {
        Ok(None)
    }

    fn is_writable(
        &self,
        _class: &str,
        _property: &str,
        _context: &Context,
    ) -> Result<Option<bool>, Exception> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .flatten())
    }
}

/// `$validator->getMetadataFor(new $class())` with the property info
/// loader and attribute mapping.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn metadata_for(loader: PropertyInfoLoader, class: &str) -> MetadataRef {
    declare_fixtures();
    let mut builder = php2rs_rustfony_validator::validation::create_validator_builder();
    builder
        .enable_attribute_mapping()
        .expect("enableAttributeMapping")
        .add_loader(Arc::new(loader));
    let validator = builder.get_validator();
    let object = ClassDef::of(&fixture(class))
        .value(&[])
        .expect("an instance");
    validator.get_metadata_for(&object).expect("getMetadataFor")
}

/// The class metadata behind a `getMetadataFor()` answer.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn class_metadata(metadata: &MetadataRef) -> &SharedClassMetadata {
    metadata
        .downcast_ref::<SharedClassMetadata>()
        .expect("a ClassMetadata")
}

/// The constraints of the `index`th metadata of `property`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn constraints(metadata: &ClassMetadata, property: &str, index: usize) -> Vec<ConstraintRef> {
    metadata
        .get_property_metadata(property)
        .get(index)
        .expect("the property's metadata")
        .get_constraints()
}

/// `$constraint->type`, of a `Type` constraint.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn type_of(constraint: &ConstraintRef) -> String {
    match &constraint
        .downcast_ref::<TypeConstraint>()
        .expect("a Type constraint")
        .r#type
    {
        Names::One(name) => name.clone(),
        Names::Many(names) => names.join("|"),
    }
}

/// `$constraint->constraints`, of an `All` constraint.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn all_of(constraint: &ConstraintRef) -> Vec<ConstraintRef> {
    constraint
        .downcast_ref::<All>()
        .expect("an All constraint")
        .constraints
        .clone()
}

fn is<T: php2rs_rustfony_validator::Constraint>(constraint: &ConstraintRef) -> bool {
    constraint.downcast_ref::<T>().is_some()
}

#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn nullable(ty: Type) -> Type {
    Type::nullable(ty).expect("a nullable type")
}

#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn array_of(value: Option<Type>) -> Type {
    Type::array(value, None, IsList::No).expect("an array type")
}

const ENTITY: &str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\NestedAttribute\\Entity";

#[test]
#[expect(clippy::too_many_lines, reason = "one test, as upstream's")]
fn testLoadClassMetadata() {
    let property_list_extractor = Properties(vec![
        "nullableString",
        "string",
        "scalar",
        "object",
        "collection",
        "collectionOfUnknown",
        "alreadyMappedType",
        "alreadyMappedNotNull",
        "alreadyMappedNotBlank",
        "alreadyPartiallyMappedCollection",
        "readOnly",
        "nonExistentField",
        "noAutoMapping",
    ]);

    let property_type_extractor = Types::new(vec![
        nullable(Type::string()),
        Type::string(),
        Type::union(vec![
            Type::string(),
            Type::int(),
            Type::bool(),
            Type::null(),
        ])
        .expect("union"),
        nullable(Type::object_of(ENTITY)),
        nullable(array_of(Some(Type::object_of(ENTITY)))),
        nullable(array_of(None)),
        nullable(Type::float()), // The existing constraint is float
        nullable(Type::string()),
        nullable(Type::string()),
        nullable(array_of(Some(Type::float()))),
        Type::string(),
        Type::string(),
    ]);

    let property_access_extractor = Writable::new(vec![
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(false),
        Some(true),
        Some(true),
    ]);

    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(property_list_extractor),
        Arc::new(property_type_extractor),
        Arc::new(property_access_extractor),
        Some("{.*}".to_owned()),
    );

    let metadata = metadata_for(property_info_loader, "PropertyInfoLoaderEntity");
    let class_metadata = class_metadata(&metadata).read();

    assert_eq!(
        1,
        class_metadata.get_property_metadata("nullableString").len()
    );
    let nullable_string_constraints = constraints(&class_metadata, "nullableString", 0);
    assert_eq!(1, nullable_string_constraints.len());
    assert_eq!("string", type_of(&nullable_string_constraints[0]));

    assert_eq!(1, class_metadata.get_property_metadata("string").len());
    let string_constraints = constraints(&class_metadata, "string", 0);
    assert_eq!(2, string_constraints.len());
    assert_eq!("string", type_of(&string_constraints[0]));
    assert!(is::<NotNull>(&string_constraints[1]));

    assert_eq!(1, class_metadata.get_property_metadata("scalar").len());
    let scalar_constraints = constraints(&class_metadata, "scalar", 0);
    assert_eq!(1, scalar_constraints.len());
    assert_eq!("scalar", type_of(&scalar_constraints[0]));

    assert_eq!(1, class_metadata.get_property_metadata("object").len());
    let object_constraints = constraints(&class_metadata, "object", 0);
    assert_eq!(1, object_constraints.len());
    assert_eq!(ENTITY, type_of(&object_constraints[0]));

    assert_eq!(1, class_metadata.get_property_metadata("collection").len());
    let collection_constraints = constraints(&class_metadata, "collection", 0);
    assert_eq!(2, collection_constraints.len());
    let all = all_of(&collection_constraints[0]);
    assert!(is::<NotNull>(&all[0]));
    assert_eq!(ENTITY, type_of(&all[1]));

    assert_eq!(
        1,
        class_metadata
            .get_property_metadata("collectionOfUnknown")
            .len()
    );
    let collection_of_unknown_constraints = constraints(&class_metadata, "collectionOfUnknown", 0);
    assert_eq!(1, collection_of_unknown_constraints.len());
    assert_eq!("array", type_of(&collection_of_unknown_constraints[0]));

    assert_eq!(
        1,
        class_metadata
            .get_property_metadata("alreadyMappedType")
            .len()
    );
    let already_mapped_type_constraints = constraints(&class_metadata, "alreadyMappedType", 0);
    assert!(is::<TypeConstraint>(&already_mapped_type_constraints[0]));

    assert_eq!(
        1,
        class_metadata
            .get_property_metadata("alreadyMappedNotNull")
            .len()
    );
    let already_mapped_not_null_constraints =
        constraints(&class_metadata, "alreadyMappedNotNull", 0);
    assert!(is::<NotNull>(&already_mapped_not_null_constraints[0]));

    assert_eq!(
        1,
        class_metadata
            .get_property_metadata("alreadyMappedNotBlank")
            .len()
    );
    let already_mapped_not_blank_constraints =
        constraints(&class_metadata, "alreadyMappedNotBlank", 0);
    assert!(is::<NotBlank>(&already_mapped_not_blank_constraints[0]));

    assert_eq!(
        1,
        class_metadata
            .get_property_metadata("alreadyPartiallyMappedCollection")
            .len()
    );
    let already_partially_mapped_collection_constraints =
        constraints(&class_metadata, "alreadyPartiallyMappedCollection", 0);
    assert_eq!(2, already_partially_mapped_collection_constraints.len());
    let all = all_of(&already_partially_mapped_collection_constraints[0]);
    assert_eq!("string", type_of(&all[0]));
    assert!(is::<Iban>(&all[1]));

    assert_eq!(0, class_metadata.get_property_metadata("readOnly").len());

    let no_auto_mapping_metadata = class_metadata.get_property_metadata("noAutoMapping");
    assert_eq!(1, no_auto_mapping_metadata.len());
    assert_eq!(
        AutoMappingStrategy::Disabled,
        no_auto_mapping_metadata[0].get_auto_mapping_strategy()
    );
    assert_eq!(
        0,
        no_auto_mapping_metadata[0].get_constraints().len(),
        "DisableAutoMapping constraint is not added in the list"
    );
}

#[test]
fn testInheritedAutoMappingStrategy() {
    let property_list_extractor = Properties(vec!["string", "parentNoAutoMapping"]);
    let property_type_extractor = Types::new(vec![Type::string()]);
    let property_access_extractor = Writable::new(vec![Some(true), Some(true)]);

    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(property_list_extractor),
        Arc::new(property_type_extractor),
        Arc::new(property_access_extractor),
        Some("{.*}".to_owned()),
    );
    let metadata = metadata_for(property_info_loader, "PropertyInfoLoaderChildEntity");
    let class_metadata = class_metadata(&metadata).read();

    assert_eq!(2, constraints(&class_metadata, "string", 0).len());

    let parent_no_auto_mapping_metadata =
        class_metadata.get_property_metadata("parentNoAutoMapping");
    assert_eq!(1, parent_no_auto_mapping_metadata.len());
    assert_eq!(
        0,
        parent_no_auto_mapping_metadata[0].get_constraints().len()
    );
    assert_eq!(
        AutoMappingStrategy::Disabled,
        parent_no_auto_mapping_metadata[0].get_auto_mapping_strategy()
    );
}

/// `regexpProvider()`.
fn regexp_provider() -> Vec<(bool, Option<String>)> {
    let quote = |s: &str| {
        String::from_utf8_lossy(&php2rs_compatibility_tools::regex::preg_quote(
            s.as_bytes(),
            None,
        ))
        .into_owned()
    };
    let entity = fixture("PropertyInfoLoaderEntity");
    vec![
        (false, None),
        (true, Some("{.*}".to_owned())),
        (
            true,
            Some(format!("{{^{}$|^{}$}}", quote(&entity), quote(ENTITY))),
        ),
        (false, Some(format!("{{^{}$}}", quote(ENTITY)))),
    ]
}

#[test]
fn testClassValidator() {
    declare_fixtures();
    for (expected, class_validator_regexp) in regexp_provider() {
        let property_list_extractor = Properties(vec!["string"]);
        let property_type_extractor = Types::new(vec![Type::string()]);
        let property_access_extractor = Writable::new(Vec::new());

        let property_info_loader = PropertyInfoLoader::new(
            Arc::new(property_list_extractor),
            Arc::new(property_type_extractor),
            Arc::new(property_access_extractor),
            class_validator_regexp.clone(),
        );

        let mut class_metadata = ClassMetadata::new(&fixture("PropertyInfoLoaderEntity"));
        assert_eq!(
            expected,
            property_info_loader
                .load_class_metadata(&mut class_metadata)
                .expect("loadClassMetadata"),
            "{class_validator_regexp:?}"
        );
    }
}

#[test]
fn testClassNoAutoMapping() {
    let property_list_extractor = Properties(vec!["string", "autoMappingExplicitlyEnabled"]);
    let property_type_extractor = Types::new(vec![Type::string()]);
    let property_access_extractor = Writable::new(Vec::new());

    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(property_list_extractor),
        Arc::new(property_type_extractor),
        Arc::new(property_access_extractor),
        Some("{.*}".to_owned()),
    );
    let metadata = metadata_for(
        property_info_loader,
        "PropertyInfoLoaderNoAutoMappingEntity",
    );
    let class_metadata = class_metadata(&metadata).read();
    assert_eq!(0, class_metadata.get_property_metadata("string").len());
    assert_eq!(
        2,
        constraints(&class_metadata, "autoMappingExplicitlyEnabled", 0).len()
    );
    assert_eq!(
        AutoMappingStrategy::Enabled,
        class_metadata.get_property_metadata("autoMappingExplicitlyEnabled")[0]
            .get_auto_mapping_strategy()
    );
}

#[test]
fn testTypesAreOnlyExtractedForAutoMappedProperties() {
    let property_type_extractor = Arc::new(RecordingTypes::default());

    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(Properties(vec!["string", "autoMappingExplicitlyEnabled"])),
        property_type_extractor.clone(),
        Arc::new(Writable::new(Vec::new())),
        None,
    );
    metadata_for(
        property_info_loader,
        "PropertyInfoLoaderNoAutoMappingEntity",
    );

    assert_eq!(
        *property_type_extractor
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        ["autoMappingExplicitlyEnabled"]
    );
}

#[test]
fn testTypeExtractorFailureDoesNotBreakLoadingWithoutAutoMapping() {
    declare_fixtures();
    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(Properties(vec!["nullableString", "string"])),
        Arc::new(ThrowingTypes),
        Arc::new(Writable::new(Vec::new())),
        None,
    );

    let mut class_metadata = ClassMetadata::new(&fixture("PropertyInfoLoaderEntity"));
    assert!(
        !property_info_loader
            .load_class_metadata(&mut class_metadata)
            .expect("loadClassMetadata")
    );
}

#[test]
fn testSkipWriteOnlyVirtualProperties() {
    declare_fixtures();
    let class = fixture("WriteOnlyVirtualPropertyEntity");
    let quoted = String::from_utf8_lossy(&php2rs_compatibility_tools::regex::preg_quote(
        class.as_bytes(),
        None,
    ))
    .into_owned();
    let property_info_loader = PropertyInfoLoader::new(
        Arc::new(Properties(vec![
            "name",
            "writeOnlyChild",
            "writeOnlyString",
        ])),
        Arc::new(Types::new(vec![Type::string()])),
        Arc::new(Writable::new(vec![Some(true); 3])),
        Some(format!("{{^{quoted}$}}")),
    );
    let mut builder = create_validator_builder();
    builder.add_loader(Arc::new(property_info_loader));
    let validator = builder.get_validator();

    let entity = ClassDef::of(&class).value(&[]).expect("an instance");

    assert_eq!(
        validator
            .validate(&entity, None, None)
            .expect("validate")
            .count(),
        0
    );

    let metadata = validator.get_metadata_for(&entity).expect("getMetadataFor");
    let metadata = class_metadata(&metadata).read();
    assert!(metadata.has_property_metadata("name"));
    assert!(!metadata.has_property_metadata("writeOnlyChild"));
    assert!(!metadata.has_property_metadata("writeOnlyString"));
}

/// `unionTypeProvider()`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn union_type_provider() -> Result<Vec<(Type, Value, usize)>, Exception> {
    let date_type = || Type::object_of("DateTimeImmutable");
    let date = || Value::new_object(DateTimeImmutable::new("now", None).expect("a date"));
    let list = |values: Vec<Value>| Value::Array(PhpArray::list(values));
    let int_or_date = || Type::union(vec![Type::int(), date_type()]);
    Ok(vec![
        // scalar and object
        (int_or_date()?, date(), 0),
        // scalar and array
        (
            Type::union(vec![Type::string(), array_of(None)])?,
            list(Vec::new()),
            0,
        ),
        // collection of scalar and object
        (Type::list(Some(int_or_date()?))?, list(vec![date()]), 0),
        // scalars with literal rejects object
        (
            Type::union(vec![Type::int(), Type::true_type()])?,
            date(),
            1,
        ),
        // collection of scalars rejects object
        (
            Type::list(Some(Type::union(vec![Type::int(), Type::string()])?))?,
            list(vec![date()]),
            1,
        ),
        // collection of nullable scalar accepts null
        (
            Type::list(Some(nullable(Type::int())))?,
            list(vec![Value::Int(1), Value::Null]),
            0,
        ),
        // collection of nullable scalar rejects object
        (
            Type::list(Some(nullable(Type::int())))?,
            list(vec![date()]),
            1,
        ),
    ])
}

#[test]
fn testUnionType() {
    declare_fixtures();
    for (ty, value, expected_violation_count) in union_type_provider().expect("the types") {
        let name = ty.to_string();
        let mut builder = create_validator_builder();
        builder.add_loader(Arc::new(PropertyInfoLoader::new(
            Arc::new(Properties(vec!["scalar"])),
            Arc::new(Types::new(vec![ty])),
            Arc::new(Writable::new(vec![Some(true)])),
            Some("{.*}".to_owned()),
        )));
        let violations = builder
            .get_validator()
            .validate_property_value(
                &Value::from(fixture("PropertyInfoLoaderEntity")),
                "scalar",
                &value,
                None,
            )
            .expect("validatePropertyValue");
        assert_eq!(violations.count(), expected_violation_count, "{name}");
    }
}
