//! Port of PhpStanExtractorTest.php.
//!
//! Upstream: symfony/property-info Tests/Extractor/PhpStanExtractorTest.php

#![expect(
    clippy::unwrap_used,
    reason = "test helpers and data providers; a failure fails the test"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_rustfony_property_info::extractor::php_stan_extractor::AccessFilter;
use php2rs_rustfony_property_info::extractor::{PhpDocExtractor, PhpStanExtractor};
use php2rs_rustfony_property_info::{
    ConstructorArgumentTypeExtractor, Context, PropertyDescriptionExtractor, PropertyTypeExtractor,
};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{Exception, IsList, Type};

use crate::common::{declare_fixtures, fixture};

/// `PhpStanOmittedParamTagTypeDocBlock`, declared at the end of the
/// upstream test file.
const OMITTED_PARAM_TAG_TYPE: &str =
    "Symfony\\Component\\PropertyInfo\\Tests\\Extractor\\PhpStanOmittedParamTagTypeDocBlock";

fn declare_omitted_param_tag_type() {
    if class_table::exists(OMITTED_PARAM_TAG_TYPE) {
        return;
    }
    let info = ClassInfo::new(OMITTED_PARAM_TAG_TYPE).method(
        MethodInfo::new("setOmittedType")
            .parameter(ParameterInfo::new("omittedTagType").typed("array")),
    );
    let source = ClassSource {
        method_doc_comments: vec![(
            "setOmittedType".to_owned(),
            "/**\n     * The type is omitted here to ensure that the extractor doesn't choke on missing types.\n     */"
                .to_owned(),
        )],
        ..ClassSource::default()
    };
    class_table::declare_with_source(info, ClassKind::Class, source);
}

/// `setUp()`: `new PhpStanExtractor()`.
fn extractor() -> PhpStanExtractor {
    declare_fixtures();
    declare_omitted_param_tag_type();
    PhpStanExtractor::default()
}

fn prefixes(prefixes: &[&str]) -> Vec<String> {
    prefixes.iter().map(|&p| p.to_owned()).collect()
}

fn get_type(extractor: &PhpStanExtractor, class: &str, property: &str) -> Option<Type> {
    extractor
        .get_type(class, property, &Context::default())
        .unwrap()
}

fn dummy() -> String {
    fixture("Dummy")
}

fn obj(class: &str) -> Type {
    Type::object_of(class)
}

fn fobj(name: &str) -> Type {
    Type::object_of(&fixture(name))
}

fn array(value: Type) -> Type {
    Type::array(Some(value), None, IsList::No).unwrap()
}

fn array_kv(value: Type, key: Type) -> Type {
    Type::array(Some(value), Some(key), IsList::No).unwrap()
}

fn array_any() -> Type {
    Type::array(None, None, IsList::No).unwrap()
}

fn list(value: Type) -> Type {
    Type::list(Some(value)).unwrap()
}

fn dict(value: Type) -> Type {
    Type::dict(Some(value)).unwrap()
}

fn union(types: Vec<Type>) -> Type {
    Type::union(types).unwrap()
}

fn nullable(ty: Type) -> Type {
    Type::nullable(ty).unwrap()
}

fn collection(ty: Type, value: Type, key: Option<Type>) -> Type {
    Type::collection(ty, Some(value), key, IsList::No).unwrap()
}

fn generic(main: Type, variables: Vec<Type>) -> Type {
    Type::generic(main, variables).unwrap()
}

/// Runs `class::property` rows and reports every row that differs.
fn check_rows(extractor: &PhpStanExtractor, rows: Vec<(String, &str, Option<Type>)>) {
    let failures: Vec<String> = rows
        .into_iter()
        .filter_map(|(class, property, expected)| {
            let actual = extractor.get_type(&class, property, &Context::default());
            match actual {
                Ok(actual) if actual == expected => None,
                other => Some(format!(
                    "{class}::{property}: expected {expected:?}, got {other:?}"
                )),
            }
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

fn dummy_rows(
    rows: Vec<(&'static str, Option<Type>)>,
) -> Vec<(String, &'static str, Option<Type>)> {
    rows.into_iter()
        .map(|(property, ty)| (dummy(), property, ty))
        .collect()
}

#[test]
fn testAdderWithSeveralRequiredParametersIsIgnored() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &fixture("MultiParameterAdderDocDummy"), "link"),
        None
    );
}

#[test]
fn testRejectedCandidateMethodsAreIgnored() {
    let extractor = extractor();
    let class = fixture("RejectedCandidateDocDummy");
    assert_eq!(get_type(&extractor, &class, "foo"), None);
    assert_eq!(get_type(&extractor, &class, "bar"), None);
}

fn types_provider() -> Vec<(&'static str, Option<Type>)> {
    vec![
        ("foo", None),
        ("bar", Some(Type::string())),
        ("baz", Some(Type::int())),
        ("foo2", Some(Type::float())),
        ("foo3", Some(Type::callable())),
        ("foo5", Some(Type::mixed())),
        (
            "files",
            Some(union(vec![array(obj("SplFileInfo")), Type::resource()])),
        ),
        ("bal", Some(obj("DateTimeImmutable"))),
        ("parent", Some(fobj("ParentDummy"))),
        ("collection", Some(array(obj("DateTimeImmutable")))),
        ("nestedCollection", Some(array(array(Type::string())))),
        ("mixedCollection", Some(array(Type::mixed()))),
        ("a", Some(Type::int())),
        ("b", Some(nullable(fobj("ParentDummy")))),
        ("c", Some(nullable(Type::bool()))),
        ("d", Some(Type::bool())),
        ("e", Some(list(Type::resource()))),
        ("f", Some(list(obj("DateTimeImmutable")))),
        ("g", Some(nullable(array_any()))),
        ("h", Some(nullable(Type::string()))),
        (
            "i",
            Some(union(vec![Type::int(), Type::string(), Type::null()])),
        ),
        ("j", Some(nullable(obj("DateTimeImmutable")))),
        (
            "nullableCollectionOfNonNullableElements",
            Some(nullable(array(Type::int()))),
        ),
        ("donotexist", None),
        ("staticGetter", None),
        ("staticSetter", None),
        ("emptyVar", None),
        ("arrayWithKeys", Some(dict(Type::string()))),
        ("arrayOfMixed", Some(dict(Type::mixed()))),
        ("listOfStrings", Some(list(Type::string()))),
        ("self", Some(fobj("Dummy"))),
        (
            "rootDummyItems",
            Some(array(fobj("RootDummy\\RootDummyItem"))),
        ),
        ("rootDummyItem", Some(fobj("RootDummy\\RootDummyItem"))),
        (
            "collectionAsObject",
            Some(collection(
                fobj("DummyCollection"),
                Type::string(),
                Some(Type::int()),
            )),
        ),
    ]
}

#[test]
fn testExtract() {
    check_rows(&extractor(), dummy_rows(types_provider()));
}

#[test]
fn testParamTagTypeIsOmitted() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, OMITTED_PARAM_TAG_TYPE, "omittedType"),
        None
    );
}

#[test]
fn testInvalid() {
    let extractor = extractor();
    let class = fixture("InvalidDummy");
    check_rows(
        &extractor,
        ["pub", "stat", "foo", "bar", "baz", "invalidKeyType"]
            .into_iter()
            .map(|property| (class.clone(), property, None))
            .collect(),
    );
}

#[test]
fn testExtractTypesWithNoPrefixes() {
    let extractor = {
        declare_fixtures();
        PhpStanExtractor::new(
            Some(prefixes(&[])),
            Some(prefixes(&[])),
            Some(prefixes(&[])),
            AccessFilter::AllowPrivate,
        )
    };
    let rows = vec![
        ("foo", None),
        ("bar", Some(Type::string())),
        ("baz", Some(Type::int())),
        ("foo2", Some(Type::float())),
        ("foo3", Some(Type::callable())),
        ("foo5", Some(Type::mixed())),
        (
            "files",
            Some(union(vec![array(obj("SplFileInfo")), Type::resource()])),
        ),
        ("bal", Some(obj("DateTimeImmutable"))),
        ("parent", Some(fobj("ParentDummy"))),
        ("collection", Some(array(obj("DateTimeImmutable")))),
        ("nestedCollection", Some(array(array(Type::string())))),
        ("mixedCollection", Some(array(Type::mixed()))),
        ("a", None),
        ("b", None),
        ("c", None),
        ("d", None),
        ("e", None),
        ("f", None),
        ("g", Some(nullable(array_any()))),
        ("h", Some(nullable(Type::string()))),
        (
            "i",
            Some(union(vec![Type::int(), Type::string(), Type::null()])),
        ),
        ("j", Some(nullable(obj("DateTimeImmutable")))),
        (
            "nullableCollectionOfNonNullableElements",
            Some(nullable(array(Type::int()))),
        ),
        ("donotexist", None),
        ("staticGetter", None),
        ("staticSetter", None),
    ];
    check_rows(&extractor, dummy_rows(rows));
}

#[test]
fn testExtractCollection() {
    let iterator = || obj("Iterator");
    let rows = vec![
        (
            "iteratorCollection",
            Some(collection(iterator(), Type::string(), None)),
        ),
        (
            "iteratorCollectionWithKey",
            Some(collection(iterator(), Type::string(), Some(Type::int()))),
        ),
        (
            "nestedIterators",
            Some(collection(
                iterator(),
                collection(iterator(), Type::string(), Some(Type::int())),
                Some(Type::int()),
            )),
        ),
        ("arrayWithKeys", Some(dict(Type::string()))),
        (
            "arrayWithKeysAndComplexValue",
            Some(dict(nullable(array_kv(
                nullable(Type::string()),
                Type::int(),
            )))),
        ),
    ];
    check_rows(&extractor(), dummy_rows(rows));
}

#[test]
fn testExtractTypesWithCustomPrefixes() {
    let extractor = {
        declare_fixtures();
        PhpStanExtractor::new(
            Some(prefixes(&["add", "remove"])),
            Some(prefixes(&["is", "can"])),
            None,
            AccessFilter::AllowPrivate,
        )
    };
    let rows = vec![
        ("foo", None),
        ("bar", Some(Type::string())),
        ("baz", Some(Type::int())),
        ("foo2", Some(Type::float())),
        ("foo3", Some(Type::callable())),
        ("foo5", Some(Type::mixed())),
        (
            "files",
            Some(union(vec![array(obj("SplFileInfo")), Type::resource()])),
        ),
        ("bal", Some(obj("DateTimeImmutable"))),
        ("parent", Some(fobj("ParentDummy"))),
        ("collection", Some(array(obj("DateTimeImmutable")))),
        ("nestedCollection", Some(array(array(Type::string())))),
        ("mixedCollection", Some(array(Type::mixed()))),
        ("a", None),
        ("b", None),
        ("c", Some(nullable(Type::bool()))),
        ("d", Some(Type::bool())),
        ("e", Some(list(Type::resource()))),
        ("f", Some(list(obj("DateTimeImmutable")))),
        ("g", Some(nullable(array_any()))),
        ("h", Some(nullable(Type::string()))),
        (
            "i",
            Some(union(vec![Type::int(), Type::string(), Type::null()])),
        ),
        ("j", Some(nullable(obj("DateTimeImmutable")))),
        (
            "nullableCollectionOfNonNullableElements",
            Some(nullable(array(Type::int()))),
        ),
        (
            "nonNullableCollectionOfNullableElements",
            Some(array(nullable(Type::int()))),
        ),
        (
            "nullableCollectionOfMultipleNonNullableElementTypes",
            Some(nullable(array(union(vec![Type::int(), Type::string()])))),
        ),
        ("donotexist", None),
        ("staticGetter", None),
        ("staticSetter", None),
    ];
    check_rows(&extractor, dummy_rows(rows));
}

#[test]
fn testDocBlockFallback() {
    let class = fixture("DockBlockFallback");
    check_rows(
        &extractor(),
        vec![
            (class.clone(), "pub", Some(Type::string())),
            (class.clone(), "protAcc", Some(Type::int())),
            (class, "protMut", Some(Type::bool())),
        ],
    );
}

#[test]
fn testPropertiesDefinedByTraits() {
    let class = fixture("TraitUsage\\DummyUsingTrait");
    check_rows(
        &extractor(),
        vec![
            (
                class.clone(),
                "propertyInTraitPrimitiveType",
                Some(Type::string()),
            ),
            (
                class.clone(),
                "propertyInTraitObjectSameNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
            (
                class.clone(),
                "propertyInTraitObjectDifferentNamespace",
                Some(fobj("Dummy")),
            ),
            (
                class.clone(),
                "dummyInAnotherNamespace",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
            (
                class,
                "redeclaredPropertyInTraitInAnotherNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
        ],
    );
}

#[test]
fn testPropertiesStaticType() {
    let static_getter = fixture("Extractor\\DummyWithStaticGetterInDifferentNs");
    check_rows(
        &extractor(),
        vec![
            (
                fixture("ParentDummy"),
                "propertyTypeStatic",
                Some(fobj("ParentDummy")),
            ),
            (dummy(), "propertyTypeStatic", Some(fobj("Dummy"))),
            (static_getter.clone(), "static", Some(obj(&static_getter))),
        ],
    );
}

#[test]
fn testPropertiesParentType() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &dummy(), "parentAnnotation"),
        Some(fobj("ParentDummy"))
    );
}

#[test]
fn testPropertiesParentTypeThrowWithoutParent() {
    let extractor = extractor();
    let result = extractor.get_type(
        &fixture("ParentDummy"),
        "parentAnnotationNoParent",
        &Context::default(),
    );
    assert!(matches!(result, Err(Exception::Logic(_))), "{result:?}");
}

fn constructor_types_provider() -> Vec<(&'static str, Option<Type>)> {
    vec![
        ("date", Some(Type::int())),
        ("timezone", Some(obj("DateTimeZone"))),
        ("dateObject", Some(obj("DateTimeInterface"))),
        ("dateTime", None),
        ("ddd", None),
    ]
}

fn check_constructor_rows(rows: Vec<(String, &str, Option<Type>)>) {
    check_constructor_types(&extractor(), rows);
}

fn check_constructor_types(extractor: &PhpStanExtractor, rows: Vec<(String, &str, Option<Type>)>) {
    let failures: Vec<String> = rows
        .into_iter()
        .filter_map(|(class, property, expected)| {
            match extractor.get_type_from_constructor(&class, property) {
                Ok(actual) if actual == expected => None,
                other => Some(format!(
                    "{class}::{property}: expected {expected:?}, got {other:?}"
                )),
            }
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testExtractConstructorTypes() {
    let class = fixture("ConstructorDummy");
    check_constructor_rows(
        constructor_types_provider()
            .into_iter()
            .map(|(property, ty)| (class.clone(), property, ty))
            .collect(),
    );
}

#[test]
fn testExtractConstructorTypesWithUntypedParams() {
    let class = fixture("ConstructorDummyWithUntypedParams");
    let rows = || {
        vec![
            (class.clone(), "name", None),
            (class.clone(), "flags", None),
            (class.clone(), "tags", Some(list(Type::string()))),
        ]
    };
    check_constructor_rows(rows());
    check_rows(&extractor(), rows());
}

#[test]
fn testExtractConstructorTypesReturnNullOnEmptyDocBlock() {
    let class = fixture("ConstructorDummyWithoutDocBlock");
    check_constructor_rows(
        constructor_types_provider()
            .into_iter()
            .map(|(property, _)| (class.clone(), property, None))
            .collect(),
    );
}

#[test]
fn testExtractConstructorTypesWithOnlyVarTags() {
    let class = fixture("ConstructorDummyWithVarTagsDocBlock");
    check_constructor_rows(
        vec![
            ("date", Some(Type::int())),
            ("dateObject", Some(obj("DateTimeInterface"))),
            ("objectsArray", Some(array(fobj("ConstructorDummy")))),
            ("dateTime", None),
            ("mixed", None),
            ("timezone", None),
        ]
        .into_iter()
        .map(|(property, ty)| (class.clone(), property, ty))
        .collect(),
    );
}

#[test]
fn testExtractConstructorTypesIgnoresTheDocBlockOfAPlainProperty() {
    let class = fixture("ConstructorDummyWithPropertyDocBlock");
    check_constructor_rows(vec![
        (class.clone(), "date", None),
        (class, "objectsArray", None),
    ]);
}

fn constructor_types_of_parent_class() -> Vec<(String, &'static str, Option<Type>)> {
    let items = || {
        list(Type::template(
            "T",
            Some(fobj("Extractor\\DummyInDifferentNs")),
        ))
    };
    vec![
        (
            dummy(),
            "rootDummyItem",
            Some(nullable(fobj("RootDummy\\RootDummyItem"))),
        ),
        (
            fixture("DummyWithTemplateAndParent"),
            "items",
            Some(items()),
        ),
        (
            fixture("Extractor\\DummyWithTemplateAndParentInDifferentNs"),
            "items",
            Some(items()),
        ),
    ]
}

#[test]
fn testExtractTypeFromConstructorOfParentClass() {
    check_constructor_rows(constructor_types_of_parent_class());
}

#[test]
fn testExtractorUnionTypes() {
    let class = fixture("DummyUnionType");
    let string_or_int = || union(vec![Type::string(), Type::int()]);
    let rows = vec![
        ("a", Some(string_or_int())),
        ("b", Some(array(string_or_int()))),
        ("c", Some(array(string_or_int()))),
        ("d", Some(array_kv(array(Type::string()), string_or_int()))),
        (
            "e",
            Some(union(vec![
                generic(
                    fobj("Dummy"),
                    vec![
                        array(Type::string()),
                        union(vec![
                            Type::int(),
                            array(
                                Type::collection(
                                    obj("Traversable"),
                                    Some(fobj("DefaultValue")),
                                    None,
                                    IsList::No,
                                )
                                .unwrap(),
                            ),
                        ]),
                    ],
                ),
                fobj("ParentDummy"),
                Type::null(),
            ])),
        ),
        ("f", Some(union(vec![Type::string(), Type::null()]))),
        ("g", Some(array(string_or_int()))),
    ];
    check_rows(
        &extractor(),
        rows.into_iter()
            .map(|(property, ty)| (class.clone(), property, ty))
            .collect(),
    );
}

#[test]
fn testPseudoTypes() {
    let class = fixture("PhpStanPseudoTypesDummy");
    let rows = vec![
        ("classString", Some(Type::string())),
        ("classStringGeneric", Some(Type::string())),
        ("htmlEscapedString", Some(Type::string())),
        ("lowercaseString", Some(Type::string())),
        ("nonEmptyLowercaseString", Some(Type::string())),
        ("nonEmptyString", Some(Type::string())),
        ("numericString", Some(Type::string())),
        ("traitString", Some(Type::string())),
        ("interfaceString", Some(Type::string())),
        ("literalString", Some(Type::string())),
        ("positiveInt", Some(Type::int())),
        ("negativeInt", Some(Type::int())),
        ("nonEmptyArray", Some(array_any())),
        ("nonEmptyList", Some(Type::list(None).unwrap())),
        (
            "scalar",
            Some(union(vec![
                Type::int(),
                Type::float(),
                Type::string(),
                Type::bool(),
            ])),
        ),
        ("number", Some(union(vec![Type::int(), Type::float()]))),
        (
            "numeric",
            Some(union(vec![Type::int(), Type::float(), Type::string()])),
        ),
        ("arrayKey", Some(union(vec![Type::int(), Type::string()]))),
        ("double", Some(Type::float())),
    ];
    check_rows(
        &extractor(),
        rows.into_iter()
            .map(|(property, ty)| (class.clone(), property, ty))
            .collect(),
    );
}

#[test]
fn testDummyNamespace() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &fixture("DummyNamespace"), "dummy"),
        Some(fobj("Dummy"))
    );
}

#[test]
fn testDummyNamespaceWithProperty() {
    let extractor = extractor();
    let php_doc_extractor = PhpDocExtractor::default();
    let php_stan_type = get_type(&extractor, "B\\Dummy", "property").unwrap();
    let php_doc_type = php_doc_extractor
        .get_type("B\\Dummy", "property", &Context::default())
        .unwrap()
        .unwrap();

    assert_eq!(php_stan_type.get_class_name(), Some("A\\Property"));
    assert_eq!(
        php_doc_type.get_class_name(),
        php_stan_type.get_class_name()
    );
}

#[test]
fn testExtractorIntRangeType() {
    let class = fixture("IntRangeDummy");
    check_rows(
        &extractor(),
        vec![
            (class.clone(), "a", Some(Type::int())),
            (class.clone(), "b", Some(nullable(Type::int()))),
            (class, "c", Some(Type::int())),
        ],
    );
}

#[test]
fn testExtractorLiteralType() {
    let extractor = extractor();
    let expected = Type::array_shape(
        vec![(Key::from("quoted key"), Type::string().into())],
        true,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        get_type(&extractor, &fixture("LiteralDummy"), "shape"),
        Some(expected)
    );
}

#[test]
fn testExtractPhp80Type() {
    let php80 = fixture("Php80Dummy");
    check_rows(
        &extractor(),
        vec![
            (php80.clone(), "promotedAndMutated", Some(Type::string())),
            (php80.clone(), "promoted", None),
            (php80, "collection", Some(array(Type::string()))),
            (fixture("Php80PromotedDummy"), "promoted", None),
        ],
    );
}

#[test]
fn testAllowPrivateAccess() {
    declare_fixtures();
    let class = fixture("DummyPropertyAndGetterWithDifferentTypes");
    for (access, expected) in [
        (AccessFilter::AllowPrivate, Type::string()),
        (
            AccessFilter::PublicOnly,
            array_kv(Type::string(), Type::int()),
        ),
    ] {
        let extractor = PhpStanExtractor::new(None, None, None, access);
        assert_eq!(
            get_type(&extractor, &class, "foo"),
            Some(expected),
            "{access:?}"
        );
    }
}

#[test]
fn testGenericInterface() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &dummy(), "genericInterface"),
        Some(generic(obj("BackedEnum"), vec![Type::string()]))
    );
}

#[test]
fn testGenerics() {
    let class = fixture("DummyGeneric");
    let clazz = || fobj("Clazz");
    let iface = || fobj("IFace");
    let rows = vec![
        ("basicClass", Some(generic(clazz(), vec![fobj("Dummy")]))),
        (
            "nullableClass",
            Some(nullable(generic(clazz(), vec![fobj("Dummy")]))),
        ),
        (
            "basicInterface",
            Some(generic(iface(), vec![fobj("Dummy")])),
        ),
        (
            "nullableInterface",
            Some(nullable(generic(iface(), vec![fobj("Dummy")]))),
        ),
        (
            "twoGenerics",
            Some(generic(clazz(), vec![Type::int(), fobj("Dummy")])),
        ),
        (
            "threeGenerics",
            Some(generic(
                clazz(),
                vec![Type::int(), fobj("Dummy"), Type::string()],
            )),
        ),
    ];
    check_rows(
        &extractor(),
        rows.into_iter()
            .map(|(property, ty)| (class.clone(), property, ty))
            .collect(),
    );
}

#[test]
fn testGetDescriptions() {
    let extractor = extractor();
    let rows: [(&str, Option<&str>, Option<&str>); 5] = [
        ("foo", Some("Short description."), Some("Long description.")),
        ("bar", Some("This is bar"), None),
        ("baz", Some("Should be used."), None),
        (
            "bal",
            Some("A short description ignoring template."),
            Some("A long description...\n\n...over several lines."),
        ),
        ("foo2", None, None),
    ];
    for (property, short_description, long_description) in rows {
        assert_eq!(
            extractor
                .get_short_description(&dummy(), property, &Context::default())
                .as_deref(),
            short_description,
            "{property}"
        );
        assert_eq!(
            extractor
                .get_long_description(&dummy(), property, &Context::default())
                .as_deref(),
            long_description,
            "{property}"
        );
    }
}

#[test]
fn testSkipVoidNeverReturnTypeAccessors() {
    let extractor = extractor();
    let class = fixture("VoidNeverReturnTypeDummy");
    assert_eq!(get_type(&extractor, &class, "voidProperty"), None);
    assert_eq!(get_type(&extractor, &class, "neverProperty"), None);
    assert_eq!(
        get_type(&extractor, &class, "normalProperty"),
        Some(Type::string())
    );
}

/// Name, property, short and long description, type.
type PromotedRow = (
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<Type>,
);

#[test]
fn testPromotedPropertyDocBlock() {
    let extractor = extractor();
    let class = fixture("Extractor\\PromotedPropertiesWithDocBlock");
    let rows: [PromotedRow; 5] = [
        (
            "description from constructor @param",
            "foo",
            Some("Just a foo property"),
            None,
            Some(Type::string()),
        ),
        (
            "promoted property with no docblock",
            "bar",
            None,
            None,
            None,
        ),
        (
            "description and type from inline @var",
            "baz",
            Some("A baz property"),
            None,
            Some(Type::string()),
        ),
        (
            "inline @var wins over constructor @param",
            "qux",
            Some("An overridden qux property"),
            None,
            Some(Type::int()),
        ),
        (
            "long description from inline docblock",
            "corge",
            Some("A corge property."),
            Some("A detailed explanation of corge."),
            None,
        ),
    ];
    for (name, property, short_description, long_description, ty) in rows {
        assert_eq!(
            extractor
                .get_short_description(&class, property, &Context::default())
                .as_deref(),
            short_description,
            "{name}"
        );
        assert_eq!(
            extractor
                .get_long_description(&class, property, &Context::default())
                .as_deref(),
            long_description,
            "{name}"
        );
        assert_eq!(get_type(&extractor, &class, property), ty, "{name}");
    }
}

#[test]
fn testMethodsDefinedByTraits() {
    let class = fixture("TraitUsage\\DummyUsingTrait");
    check_rows(
        &extractor(),
        vec![
            (
                class.clone(),
                "methodInTraitPrimitiveType",
                Some(Type::string()),
            ),
            (
                class.clone(),
                "methodInTraitObjectSameNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
            (
                class.clone(),
                "methodInTraitObjectDifferentNamespace",
                Some(fobj("Dummy")),
            ),
            (
                class.clone(),
                "methodInExternalTraitPrimitiveType",
                Some(Type::string()),
            ),
            (
                class.clone(),
                "methodInExternalTraitObjectSameNamespace",
                Some(fobj("Dummy")),
            ),
            (
                class.clone(),
                "methodInExternalTraitObjectDifferentNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
            (
                class.clone(),
                "methodInTraitInAnotherNamespace",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
            (
                class.clone(),
                "aliasedMethodInTraitInAnotherNamespace",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
            (
                class.clone(),
                "overriddenMethodInTraitInAnotherNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
            (
                class.clone(),
                "abstractMethodInTraitInAnotherNamespace",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
            (
                class.clone(),
                "overriddenAbstractMethodInTraitInAnotherNamespace",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
            (
                class.clone(),
                "templateInTraitInAnotherNamespace",
                Some(list(Type::template("T", None))),
            ),
            (
                class,
                "mutatorInTraitInAnotherNamespace",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
        ],
    );
}

#[test]
fn testConstructorDefinedByTrait() {
    let class = fixture("TraitUsage\\DummyUsingTrait");
    check_constructor_rows(vec![
        (
            class.clone(),
            "dummyInConstructor",
            Some(fobj(
                "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
            )),
        ),
        (
            class,
            "templateInConstructor",
            Some(list(Type::template("T", None))),
        ),
    ]);
}

#[test]
fn testExtractConstructorTypesReturnNullOnUnsupportedType() {
    check_constructor_rows(vec![(
        fixture("ConstructorDummyWithUnsupportedType"),
        "flags",
        None,
    )]);
}

#[test]
fn testClassImportsWinOverTraitAndParentImports() {
    let class = fixture("TraitUsage\\DummyImportingDummy");
    check_rows(
        &extractor(),
        vec![
            (class.clone(), "dummy", Some(fobj("Dummy"))),
            (
                class.clone(),
                "dummyFromTrait",
                Some(fobj(
                    "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                )),
            ),
            (
                class,
                "dummyFromParent",
                Some(fobj("TraitUsage\\DummyUsedInTrait")),
            ),
        ],
    );
}

#[test]
fn testInheritedPromotedPropertyWithConstructorOverride() {
    let expected_type = || Some(dict(Type::int()));
    check_rows(
        &extractor(),
        [
            "ParentWithPromotedPropertyDocBlock",
            "ChildWithoutConstructorOverride",
            "ChildWithConstructorOverride",
        ]
        .into_iter()
        .map(|class| {
            (
                fixture(&format!("Extractor\\{class}")),
                "items",
                expected_type(),
            )
        })
        .collect(),
    );
}

#[test]
fn testExtraTypeAliases() {
    declare_fixtures();
    let extra_type_aliases: Vec<(String, String)> = [
        ("Email", "non-empty-string"),
        ("Unresolvable", "NoSuchClass"),
    ]
    .map(|(name, ty)| (name.to_owned(), ty.to_owned()))
    .to_vec();
    let string_type_resolver = Arc::new(StringTypeResolver::new(extra_type_aliases.clone()));
    let type_context_factory = Arc::new(TypeContextFactory::with_string_type_resolver(
        Arc::clone(&string_type_resolver),
        extra_type_aliases,
    ));
    let extractor = PhpStanExtractor::with_type_resolver(
        None,
        None,
        None,
        AccessFilter::AllowPrivate,
        string_type_resolver,
        type_context_factory,
    );
    let class = fixture("TypeAliasDummy");
    assert_eq!(Some(Type::string()), get_type(&extractor, &class, "email"));
    assert_eq!(
        Some(list(Type::string())),
        get_type(&extractor, &class, "emails")
    );
    assert_eq!(
        Some(Type::string()),
        extractor
            .get_type_from_constructor(&class, "email")
            .unwrap()
    );
}

/// `Type::list(Type::object(PhpDocInheritance\Item::class))`.
fn items() -> Type {
    list(fobj("PhpDocInheritance\\Item"))
}

#[test]
fn testExtractInheritedTemplateTypes() {
    let rows = vec![
        (
            fixture("InheritedTemplates\\DummyEnvelope"),
            "data",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\DummyEnvelope"),
            "value",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\DummyEnvelope"),
            "payload",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\ChildEnvelope"),
            "data",
            Some(Type::template("U", None)),
        ),
        (
            fixture("InheritedTemplates\\DummyGrandChildEnvelope"),
            "data",
            Some(list(fobj("Dummy"))),
        ),
        (
            fixture("InheritedTemplates\\DummyItemUser"),
            "item",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\DummyItemUser"),
            "itemValue",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\ItemUser"),
            "item",
            Some(Type::template("U", None)),
        ),
        (
            fixture("InheritedTemplates\\ItemUser"),
            "itemValue",
            Some(Type::template("U", None)),
        ),
    ];
    check_rows(&extractor(), rows);
}

#[test]
fn testExtractInheritedTemplateTypeFromConstructor() {
    check_constructor_rows(vec![
        (
            fixture("InheritedTemplates\\DummyEnvelope"),
            "payload",
            Some(fobj("Dummy")),
        ),
        (
            fixture("InheritedTemplates\\DummyGrandChildEnvelope"),
            "payload",
            Some(list(fobj("Dummy"))),
        ),
    ]);
}

#[test]
fn testExtractConstructorTypesOfSeveralClassesWithOneExtractor() {
    let cases = || {
        let class = fixture("ConstructorDummy");
        let mut cases = vec![
            (class.clone(), "timezone", Some(obj("DateTimeZone"))),
            (class.clone(), "date", Some(Type::int())),
            (class.clone(), "dateTime", None),
            (fixture("ConstructorDummyWithoutDocBlock"), "date", None),
        ];
        cases.extend(constructor_types_of_parent_class());
        cases.push((class, "dateObject", Some(obj("DateTimeInterface"))));
        cases
    };
    let extractor = extractor();
    check_constructor_types(&extractor, cases());
    check_constructor_types(&extractor, cases());

    let class = fixture("Extractor\\PromotedPropertiesWithDocBlock");
    check_rows(
        &extractor,
        vec![
            (class.clone(), "foo", Some(Type::string())),
            (class.clone(), "bar", None),
            (class.clone(), "baz", Some(Type::string())),
            (class.clone(), "qux", Some(Type::int())),
            (class, "corge", None),
        ],
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's data provider, case by case"
)]
fn testInheritedTypes() {
    let rows = vec![
        // parent method
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "items",
            Some(items()),
        ),
        // parent method without native types
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "untyped",
            Some(items()),
        ),
        // native type added by the override
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "addedNative",
            Some(items()),
        ),
        // native type that fits the inherited type
        (
            fixture("PhpDocInheritance\\AddsNativeTypes"),
            "collection",
            Some(nullable(
                Type::collection(
                    obj("Traversable"),
                    Some(fobj("PhpDocInheritance\\Item")),
                    Some(Type::int()),
                    IsList::No,
                )
                .unwrap(),
            )),
        ),
        // native type more precise than mixed
        (fixture("PhpDocInheritance\\AddsNativeTypes"), "id", None),
        // native type more precise than the inherited types of the accessor
        // and of the mutator
        (fixture("PhpDocInheritance\\AddsNativeTypes"), "owner", None),
        // native array more precise than an inherited iterable
        (fixture("PhpDocInheritance\\AddsNativeTypes"), "lines", None),
        // docblock with a description only
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "described",
            Some(items()),
        ),
        // docblock with another tag
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "deprecated",
            Some(items()),
        ),
        // inheritDoc
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "inheritDoc",
            Some(items()),
        ),
        // own tag
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "own",
            Some(dict(fobj("PhpDocInheritance\\Item"))),
        ),
        // nullable native type made non-nullable
        (fixture("PhpDocInheritance\\ChildDummy"), "nullable", None),
        // iterable native type made an array
        (fixture("PhpDocInheritance\\ChildDummy"), "iterable", None),
        // native self type
        (fixture("PhpDocInheritance\\ChildDummy"), "nativeSelf", None),
        // unsupported type
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "unsupported",
            None,
        ),
        // private parent method
        (fixture("PhpDocInheritance\\ChildDummy"), "private", None),
        // parent mutator
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "tags",
            Some(items()),
        ),
        // parent mutator with a renamed parameter
        (
            fixture("PhpDocInheritance\\ChildDummy"),
            "renamed",
            Some(items()),
        ),
        // parent mutator with a wider parameter
        (fixture("PhpDocInheritance\\ChildDummy"), "widened", None),
        // grandparent method
        (
            fixture("PhpDocInheritance\\GrandChildDummy"),
            "items",
            Some(items()),
        ),
        // chain of overrides
        (
            fixture("PhpDocInheritance\\GrandChildDummy"),
            "chain",
            Some(items()),
        ),
        // interface method
        (
            fixture("PhpDocInheritance\\ImplementsInterface"),
            "items",
            Some(items()),
        ),
        // interface mutator
        (
            fixture("PhpDocInheritance\\ImplementsInterface"),
            "tags",
            Some(items()),
        ),
        // interface of the parent
        (
            fixture("PhpDocInheritance\\ChildOfImplementing"),
            "items",
            Some(items()),
        ),
        // interface of the parent, not overridden
        (
            fixture("PhpDocInheritance\\ChildOfImplementing"),
            "tags",
            Some(items()),
        ),
        // first interface
        (
            fixture("PhpDocInheritance\\ImplementsAB"),
            "items",
            Some(list(fobj("PhpDocInheritance\\A"))),
        ),
        // first interface in another order
        (
            fixture("PhpDocInheritance\\ImplementsBA"),
            "items",
            Some(list(fobj("PhpDocInheritance\\B"))),
        ),
        // first documented interface
        (
            fixture("PhpDocInheritance\\ImplementsUndocumentedFirst"),
            "items",
            Some(list(fobj("PhpDocInheritance\\B"))),
        ),
        // parent interface
        (
            fixture("PhpDocInheritance\\ImplementsSub"),
            "items",
            Some(list(fobj("PhpDocInheritance\\A"))),
        ),
        // parent before interface
        (
            fixture("PhpDocInheritance\\ParentAImplementsB"),
            "items",
            Some(list(fobj("PhpDocInheritance\\A"))),
        ),
        // interface after a parent docblock without tag
        (
            fixture("PhpDocInheritance\\DescribedParentAndInterface"),
            "items",
            Some(items()),
        ),
        // abstract trait method
        (
            fixture("PhpDocInheritance\\ImplementsAbstractTrait"),
            "items",
            Some(items()),
        ),
        // private abstract trait method
        (
            fixture("PhpDocInheritance\\ImplementsAbstractTrait"),
            "hidden",
            Some(items()),
        ),
        // self in an abstract trait method
        (
            fixture("PhpDocInheritance\\ImplementsAbstractTrait"),
            "selves",
            Some(list(fobj("PhpDocInheritance\\ImplementsAbstractTrait"))),
        ),
        // native self type of an abstract trait method
        (
            fixture("PhpDocInheritance\\ImplementsAbstractTrait"),
            "nativeSelf",
            Some(fobj("PhpDocInheritance\\ImplementsAbstractTrait")),
        ),
        // concrete trait method
        (
            fixture("PhpDocInheritance\\OverridesConcreteTrait"),
            "items",
            None,
        ),
        // trait method overriding a parent method
        (
            fixture("PhpDocInheritance\\UndocumentedTraitWithParent"),
            "items",
            Some(list(fobj("PhpDocInheritance\\A"))),
        ),
        // trait method implementing an interface method
        (
            fixture("PhpDocInheritance\\UndocumentedTraitWithInterface"),
            "items",
            Some(items()),
        ),
        // parent before abstract trait method
        (
            fixture("PhpDocInheritance\\ParentVsAbstractTrait"),
            "items",
            Some(list(fobj("PhpDocInheritance\\A"))),
        ),
        // interface before abstract trait method
        (
            fixture("PhpDocInheritance\\InterfaceVsAbstractTrait"),
            "items",
            Some(list(fobj("PhpDocInheritance\\B"))),
        ),
        // abstract trait method replaced by the parent method
        (
            fixture("PhpDocInheritance\\ParentKeptOverAbstractTrait"),
            "items",
            None,
        ),
        // parent method declared by a trait
        (
            fixture("PhpDocInheritance\\ChildOfParentUsingDocumentedTrait"),
            "items",
            Some(items()),
        ),
        // class imported by the parent
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "thing",
            Some(fobj("PhpDocInheritance\\Model\\Sub\\Thing")),
        ),
        // class in the namespace of the parent
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "widget",
            Some(fobj("PhpDocInheritance\\Model\\Widget")),
        ),
        // self
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "self",
            Some(fobj("PhpDocInheritance\\Model\\ParentInModel")),
        ),
        // static
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "static",
            Some(fobj("PhpDocInheritance\\Entity\\ChildInEntity")),
        ),
        // $this
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "this",
            Some(fobj("PhpDocInheritance\\Entity\\ChildInEntity")),
        ),
        // list of self
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "selfList",
            Some(list(fobj("PhpDocInheritance\\Model\\ParentInModel"))),
        ),
        // parent
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "parentObject",
            Some(fobj("PhpDocInheritance\\Model\\GrandParentInModel")),
        ),
        // type alias of the parent
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "aliased",
            Some(items()),
        ),
        // parent method declared by a trait in another namespace
        (
            fixture("PhpDocInheritance\\Entity\\ChildInEntity"),
            "gadget",
            Some(fobj("PhpDocInheritance\\Model\\Sub\\Gadget")),
        ),
        // unbound template
        (
            fixture("PhpDocInheritance\\UnboundChild"),
            "items",
            Some(list(Type::template("TItem", None))),
        ),
        // promoted property of the parent
        (
            fixture("PhpDocInheritance\\ChildWithoutParameter"),
            "items",
            Some(items()),
        ),
        // promoted property documented by the parent constructor
        (
            fixture("PhpDocInheritance\\ChildPromotingOwn"),
            "items",
            Some(items()),
        ),
        // promoted property documented nowhere
        (
            fixture("PhpDocInheritance\\ChildPromotingOwn"),
            "name",
            None,
        ),
        // promoted property promoted again
        (
            fixture("PhpDocInheritance\\ChildPromotingAgain"),
            "items",
            Some(items()),
        ),
        // property redeclaring a promoted property
        (
            fixture("PhpDocInheritance\\ChildRedeclaringPromotedProperty"),
            "items",
            Some(items()),
        ),
        // promoted property declared by the parent
        (
            fixture("PhpDocInheritance\\ChildPromotingParentProperty"),
            "items",
            None,
        ),
        // typed property
        (
            fixture("PhpDocInheritance\\ChildWithProperties"),
            "typed",
            Some(items()),
        ),
        // untyped property
        (
            fixture("PhpDocInheritance\\ChildWithProperties"),
            "untyped",
            Some(items()),
        ),
        // protected property made public
        (
            fixture("PhpDocInheritance\\ChildWithProperties"),
            "widened",
            Some(items()),
        ),
        // private parent property
        (
            fixture("PhpDocInheritance\\ChildWithProperties"),
            "private",
            None,
        ),
        // trait property declared again
        (
            fixture("PhpDocInheritance\\ChildWithProperties"),
            "fromTrait",
            None,
        ),
        // interface property
        (
            fixture("PhpDocInheritance\\ImplementsPropertyInterface"),
            "items",
            Some(items()),
        ),
        // abstract property
        (
            fixture("PhpDocInheritance\\ImplementsAbstractProperty"),
            "items",
            Some(items()),
        ),
        // property after a docblock on the use statement
        (
            fixture("PhpDocInheritance\\AfterUseDocBlockProperty"),
            "typed",
            Some(items()),
        ),
    ];
    check_rows(&extractor(), rows);
}

#[test]
fn testInheritedBoundTemplateTypes() {
    let rows = vec![
        // abstract trait method after a docblock on the use statement
        (
            fixture("PhpDocInheritance\\AfterUseDocBlock"),
            "items",
            Some(items()),
        ),
        // template bound by the class
        (
            fixture("PhpDocInheritance\\BoundChild"),
            "items",
            Some(items()),
        ),
        // template bound by an implementation
        (
            fixture("PhpDocInheritance\\BoundImplementation"),
            "items",
            Some(items()),
        ),
        // template bound by a parent for its trait
        (
            fixture("PhpDocInheritance\\ChildOfParentUsingGenericTrait"),
            "items",
            Some(items()),
        ),
        // template bound through a parent
        (
            fixture("PhpDocInheritance\\BoundLeaf"),
            "items",
            Some(items()),
        ),
    ];
    check_rows(&extractor(), rows);
}

#[test]
fn testInheritedConstructorTypes() {
    check_constructor_rows(vec![
        // promoted property
        (
            fixture("PhpDocInheritance\\ChildPromotingOwn"),
            "items",
            Some(items()),
        ),
        // promoted property promoted again
        (
            fixture("PhpDocInheritance\\ChildPromotingAgain"),
            "items",
            Some(items()),
        ),
        // parameter
        (
            fixture("PhpDocInheritance\\ChildPlain"),
            "items",
            Some(items()),
        ),
        // parameter at another position
        (
            fixture("PhpDocInheritance\\ChildReordered"),
            "items",
            Some(items()),
        ),
        // abstract parent constructor
        (
            fixture("PhpDocInheritance\\ImplementsAbstractConstructor"),
            "items",
            Some(items()),
        ),
        // interface constructor
        (
            fixture("PhpDocInheritance\\ImplementsConstructorInterface"),
            "items",
            Some(items()),
        ),
    ]);
}
