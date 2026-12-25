//! Port of PhpDocExtractorTest.php.
//!
//! `EmptyDocBlock` and `OmittedParamTagTypeDocBlock`, declared at the end
//! of the upstream test file, are declared here by hand.
//!
//! Upstream: symfony/property-info Tests/Extractor/PhpDocExtractorTest.php

#![expect(
    clippy::unwrap_used,
    reason = "test helpers and data providers; a failure fails the test"
)]

use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo, PropertyInfo};
use rstest::rstest;
use symfony_property_info::extractor::PhpDocExtractor;
use symfony_property_info::{
    ConstructorArgumentTypeExtractor, Context, PropertyDescriptionExtractor,
    PropertyDocBlockExtractor, PropertyTypeExtractor,
};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::{IsList, Type};

use crate::common::{declare_fixtures, fixture};

const EMPTY_DOC_BLOCK: &str = "Symfony\\Component\\PropertyInfo\\Tests\\Extractor\\EmptyDocBlock";
const OMITTED_PARAM_TAG_TYPE: &str =
    "Symfony\\Component\\PropertyInfo\\Tests\\Extractor\\OmittedParamTagTypeDocBlock";

fn declare_test_classes() {
    if !class_table::exists(EMPTY_DOC_BLOCK) {
        let info = ClassInfo::new(EMPTY_DOC_BLOCK).property(PropertyInfo::new("foo"));
        class_table::declare_with_source(info, ClassKind::Class, ClassSource::default());
    }
    if !class_table::exists(OMITTED_PARAM_TAG_TYPE) {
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
}

/// `setUp()`: `new PhpDocExtractor()`.
fn extractor() -> PhpDocExtractor {
    declare_fixtures();
    declare_test_classes();
    PhpDocExtractor::default()
}

fn prefixes(prefixes: &[&str]) -> Vec<String> {
    prefixes.iter().map(|&p| p.to_owned()).collect()
}

fn get_type(extractor: &PhpDocExtractor, class: &str, property: &str) -> Option<Type> {
    extractor
        .get_type(class, property, &Context::default())
        .unwrap()
}

fn short(extractor: &PhpDocExtractor, class: &str, property: &str) -> Option<String> {
    extractor.get_short_description(class, property, &Context::default())
}

fn long(extractor: &PhpDocExtractor, class: &str, property: &str) -> Option<String> {
    extractor.get_long_description(class, property, &Context::default())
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
fn check_rows(extractor: &PhpDocExtractor, rows: Vec<(String, &str, Option<Type>)>) {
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

fn rows_of(
    class: &str,
    rows: Vec<(&'static str, Option<Type>)>,
) -> Vec<(String, &'static str, Option<Type>)> {
    rows.into_iter()
        .map(|(property, ty)| (class.to_owned(), property, ty))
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

#[test]
fn testGetDocBlock() {
    let extractor = extractor();
    let doc_block = extractor.get_doc_block(&dummy(), "g").unwrap().unwrap();
    assert_eq!("Nullable array.", doc_block.get_summary());

    assert!(
        extractor
            .get_doc_block(&dummy(), "noDocBlock;")
            .unwrap()
            .is_none()
    );

    assert!(
        extractor
            .get_doc_block(&dummy(), "notAvailable")
            .unwrap()
            .is_none()
    );
}

#[test]
fn testReturnNullOnEmptyDocBlock() {
    let extractor = extractor();
    assert_eq!(short(&extractor, EMPTY_DOC_BLOCK, "foo"), None);
}

#[test]
fn testGenerics() {
    let dummy_generic = fixture("DummyGeneric");
    check_rows(
        &extractor(),
        vec![
            (
                dummy(),
                "genericInterface",
                Some(generic(obj("BackedEnum"), vec![Type::string()])),
            ),
            (
                dummy_generic.clone(),
                "basicClass",
                Some(generic(fobj("Clazz"), vec![fobj("Dummy")])),
            ),
            (
                dummy_generic.clone(),
                "basicInterface",
                Some(generic(fobj("IFace"), vec![fobj("Dummy")])),
            ),
            (
                dummy_generic.clone(),
                "twoGenerics",
                Some(generic(fobj("Clazz"), vec![Type::int(), fobj("Dummy")])),
            ),
            (
                dummy_generic.clone(),
                "nullableClass",
                Some(nullable(generic(fobj("Clazz"), vec![fobj("Dummy")]))),
            ),
            (
                dummy_generic.clone(),
                "nullableInterface",
                Some(nullable(generic(fobj("IFace"), vec![fobj("Dummy")]))),
            ),
            // phpdocumentor/reflection-docblock >= 6
            (
                dummy_generic,
                "threeGenerics",
                Some(generic(
                    fobj("Clazz"),
                    vec![Type::int(), fobj("Dummy"), Type::string()],
                )),
            ),
        ],
    );
}

#[test]
fn testParamTagTypeIsOmitted() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, OMITTED_PARAM_TAG_TYPE, "omittedType"),
        None
    );
}

type TypeRow = (
    &'static str,
    Option<Type>,
    Option<&'static str>,
    Option<&'static str>,
);

fn type_provider() -> Vec<TypeRow> {
    vec![
        (
            "foo",
            None,
            Some("Short description."),
            Some("Long description."),
        ),
        ("bar", Some(Type::string()), Some("This is bar"), None),
        ("baz", Some(Type::int()), Some("Should be used."), None),
        ("foo2", Some(Type::float()), None, None),
        ("foo3", Some(Type::callable()), None, None),
        ("foo4", Some(Type::null()), None, None),
        ("foo5", Some(Type::mixed()), None, None),
        (
            "files",
            Some(union(vec![array(obj("SplFileInfo")), Type::resource()])),
            None,
            None,
        ),
        (
            "bal",
            Some(obj("DateTimeImmutable")),
            Some("A short description ignoring template."),
            Some("A long description...\n\n...over several lines."),
        ),
        ("parent", Some(fobj("ParentDummy")), None, None),
        (
            "collection",
            Some(array(obj("DateTimeImmutable"))),
            None,
            None,
        ),
        (
            "nestedCollection",
            Some(array(array(Type::string()))),
            None,
            None,
        ),
        ("mixedCollection", Some(array_any()), None, None),
        (
            "nullableTypedCollection",
            Some(nullable(array(fobj("Dummy")))),
            None,
            None,
        ),
        ("unionWithMixed", Some(Type::mixed()), None, None),
        ("a", Some(Type::int()), Some("A."), None),
        ("b", Some(nullable(fobj("ParentDummy"))), Some("B."), None),
        ("c", Some(nullable(Type::bool())), None, None),
        ("ct", Some(nullable(Type::true_type())), None, None),
        ("cf", Some(nullable(Type::false_type())), None, None),
        ("d", Some(Type::bool()), None, None),
        ("dt", Some(Type::true_type()), None, None),
        ("df", Some(Type::false_type()), None, None),
        ("e", Some(list(Type::resource())), None, None),
        ("f", Some(list(obj("DateTimeImmutable"))), None, None),
        (
            "g",
            Some(nullable(array_any())),
            Some("Nullable array."),
            None,
        ),
        ("h", Some(nullable(Type::string())), None, None),
        (
            "i",
            Some(nullable(union(vec![Type::int(), Type::string()]))),
            None,
            None,
        ),
        ("j", Some(nullable(obj("DateTimeImmutable"))), None, None),
        (
            "nullableCollectionOfNonNullableElements",
            Some(nullable(array(Type::int()))),
            None,
            None,
        ),
        ("donotexist", None, None, None),
        ("staticGetter", None, None, None),
        ("staticSetter", None, None, None),
        ("emptyVar", None, Some("This should not be removed."), None),
        ("arrayWithKeys", Some(dict(Type::string())), None, None),
        ("arrayOfMixed", Some(dict(Type::mixed())), None, None),
        ("listOfStrings", Some(list(Type::string())), None, None),
        ("self", Some(fobj("Dummy")), None, None),
        (
            "collectionAsObject",
            Some(collection(
                fobj("DummyCollection"),
                Type::string(),
                Some(Type::int()),
            )),
            None,
            None,
        ),
    ]
}

/// `testExtract()` on `Dummy`, every row checked.
fn check_extract(rows: Vec<TypeRow>) {
    let extractor = extractor();
    let class = dummy();
    let failures: Vec<String> = rows
        .into_iter()
        .filter_map(|(property, ty, short_description, long_description)| {
            let actual = (
                get_type(&extractor, &class, property),
                short(&extractor, &class, property),
                long(&extractor, &class, property),
            );
            let expected = (
                ty,
                short_description.map(str::to_owned),
                long_description.map(str::to_owned),
            );
            (actual != expected)
                .then(|| format!("{property}: expected {expected:?}, got {actual:?}"))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testExtract() {
    check_extract(type_provider());
}

#[test]
fn testInvalid() {
    let extractor = extractor();
    let class = fixture("InvalidDummy");
    for (property, short_description, long_description) in [
        ("pub", None, None),
        ("stat", None, None),
        ("bar", Some("Bar."), None),
        ("invalidKeyType", None, None),
    ] {
        assert_eq!(
            (None, short_description.map(str::to_owned), long_description),
            (
                get_type(&extractor, &class, property),
                short(&extractor, &class, property),
                long(&extractor, &class, property)
            ),
            "{property}"
        );
    }
}

/// The rows of the type providers that all three prefix tests share.
fn common_prefix_rows() -> Vec<(&'static str, Option<Type>)> {
    vec![
        ("foo", None),
        ("bar", Some(Type::string())),
        ("baz", Some(Type::int())),
        ("foo2", Some(Type::float())),
        ("foo3", Some(Type::callable())),
        ("foo4", Some(Type::null())),
        ("foo5", Some(Type::mixed())),
        (
            "files",
            Some(union(vec![array(obj("SplFileInfo")), Type::resource()])),
        ),
        ("bal", Some(obj("DateTimeImmutable"))),
        ("parent", Some(fobj("ParentDummy"))),
        ("collection", Some(array(obj("DateTimeImmutable")))),
        ("nestedCollection", Some(array(array(Type::string())))),
        ("mixedCollection", Some(array_any())),
        (
            "nullableTypedCollection",
            Some(nullable(array(fobj("Dummy")))),
        ),
        ("unionWithMixed", Some(Type::mixed())),
    ]
}

#[test]
fn testExtractTypesWithNoPrefixes() {
    let no_prefix_extractor =
        PhpDocExtractor::new(None, Some(Vec::new()), Some(Vec::new()), Some(Vec::new()));
    declare_fixtures();
    let mut rows = common_prefix_rows();
    rows.extend([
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
            Some(nullable(union(vec![Type::int(), Type::string()]))),
        ),
        ("j", Some(nullable(obj("DateTimeImmutable")))),
        (
            "nullableCollectionOfNonNullableElements",
            Some(nullable(array(Type::int()))),
        ),
        ("donotexist", None),
        ("staticGetter", None),
        ("staticSetter", None),
    ]);
    check_rows(&no_prefix_extractor, rows_of(&dummy(), rows));
}

#[test]
fn testExtractCollection() {
    let iterator = || obj("Iterator");
    check_extract(vec![
        (
            "iteratorCollection",
            Some(collection(iterator(), Type::string(), None)),
            None,
            None,
        ),
        (
            "iteratorCollectionWithKey",
            Some(collection(iterator(), Type::string(), Some(Type::int()))),
            None,
            None,
        ),
        (
            "nestedIterators",
            Some(collection(
                iterator(),
                collection(iterator(), Type::string(), Some(Type::int())),
                Some(Type::int()),
            )),
            None,
            None,
        ),
        ("arrayWithKeys", Some(dict(Type::string())), None, None),
        (
            "arrayWithKeysAndComplexValue",
            Some(dict(nullable(array_kv(
                nullable(Type::string()),
                Type::int(),
            )))),
            None,
            None,
        ),
    ]);
}

#[test]
fn testExtractTypeWithCustomPrefixes() {
    let custom_extractor = PhpDocExtractor::new(
        None,
        Some(prefixes(&["add", "remove"])),
        Some(prefixes(&["is", "can"])),
        None,
    );
    declare_fixtures();
    let mut rows = common_prefix_rows();
    rows.extend([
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
            Some(nullable(union(vec![Type::int(), Type::string()]))),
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
    ]);
    check_rows(&custom_extractor, rows_of(&dummy(), rows));
}

#[test]
fn testDocBlockFallback() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("DockBlockFallback"),
            vec![
                ("pub", Some(Type::string())),
                ("protAcc", Some(Type::int())),
                ("protMut", Some(Type::bool())),
            ],
        ),
    );
}

#[test]
fn testPropertiesDefinedByTraits() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("TraitUsage\\DummyUsingTrait"),
            vec![
                ("propertyInTraitPrimitiveType", Some(Type::string())),
                (
                    "propertyInTraitObjectSameNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                (
                    "propertyInTraitObjectDifferentNamespace",
                    Some(fobj("Dummy")),
                ),
                ("propertyInExternalTraitPrimitiveType", Some(Type::string())),
                (
                    "propertyInExternalTraitObjectSameNamespace",
                    Some(fobj("Dummy")),
                ),
                (
                    "propertyInExternalTraitObjectDifferentNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                (
                    "redeclaredPropertyInTraitInAnotherNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
            ],
        ),
    );
}

#[test]
fn testMethodsDefinedByTraits() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("TraitUsage\\DummyUsingTrait"),
            vec![
                ("methodInTraitPrimitiveType", Some(Type::string())),
                (
                    "methodInTraitObjectSameNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                ("methodInTraitObjectDifferentNamespace", Some(fobj("Dummy"))),
                ("methodInExternalTraitPrimitiveType", Some(Type::string())),
                (
                    "methodInExternalTraitObjectSameNamespace",
                    Some(fobj("Dummy")),
                ),
                (
                    "methodInExternalTraitObjectDifferentNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                (
                    "methodInTraitInAnotherNamespace",
                    Some(fobj(
                        "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                    )),
                ),
                (
                    "aliasedMethodInTraitInAnotherNamespace",
                    Some(fobj(
                        "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                    )),
                ),
                (
                    "overriddenMethodInTraitInAnotherNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                (
                    "abstractMethodInTraitInAnotherNamespace",
                    Some(fobj(
                        "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                    )),
                ),
                (
                    "overriddenAbstractMethodInTraitInAnotherNamespace",
                    Some(fobj("TraitUsage\\DummyUsedInTrait")),
                ),
                (
                    "mutatorInTraitInAnotherNamespace",
                    Some(fobj(
                        "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
                    )),
                ),
            ],
        ),
    );
}

#[test]
fn testPropertiesStaticType() {
    check_rows(
        &extractor(),
        vec![
            (
                fixture("ParentDummy"),
                "propertyTypeStatic",
                Some(fobj("ParentDummy")),
            ),
            (dummy(), "propertyTypeStatic", Some(fobj("Dummy"))),
        ],
    );
}

#[test]
fn testPropertiesParentType() {
    check_rows(
        &extractor(),
        vec![
            (
                fixture("ParentDummy"),
                "parentAnnotationNoParent",
                Some(obj("parent")),
            ),
            (dummy(), "parentAnnotation", Some(fobj("ParentDummy"))),
        ],
    );
}

#[test]
fn testSelfDocBlockInNestedTypeResolvesClass() {
    let parent_class = fixture("Extractor\\ParentWithSelfDocBlock");
    let child_class = fixture("Extractor\\ChildWithSelfDocBlock");
    let parent = || obj(&parent_class);
    let child = || obj(&child_class);
    check_rows(
        &extractor(),
        vec![
            // self collection
            (
                parent_class.clone(),
                "selfCollectionProp",
                Some(array(parent())),
            ),
            // self collection from child
            (
                child_class.clone(),
                "selfCollectionProp",
                Some(array(parent())),
            ),
            // static collection
            (
                parent_class.clone(),
                "staticCollectionProp",
                Some(dict(parent())),
            ),
            // static collection from child
            (
                child_class.clone(),
                "staticCollectionProp",
                Some(dict(child())),
            ),
            // parent collection
            (
                child_class.clone(),
                "parentCollectionProp",
                Some(list(parent())),
            ),
            // nullable self
            (
                child_class.clone(),
                "nullableSelfProp",
                Some(nullable(parent())),
            ),
            // self or int
            (
                parent_class.clone(),
                "selfOrIntProp",
                Some(union(vec![parent(), Type::int()])),
            ),
            // nullable self or int
            (
                parent_class.clone(),
                "nullableSelfOrIntProp",
                Some(nullable(union(vec![parent(), Type::int()]))),
            ),
            // self or static
            (parent_class.clone(), "selfOrStaticProp", Some(parent())),
            // self or static from child
            (
                child_class.clone(),
                "selfOrStaticProp",
                Some(union(vec![parent(), child()])),
            ),
            // collection of self or int
            (
                parent_class.clone(),
                "selfOrIntCollectionProp",
                Some(array_kv(union(vec![parent(), Type::int()]), Type::int())),
            ),
        ],
    );
}

#[test]
fn testSelfDocBlockResolvesToDeclaringClass() {
    let f = |name: &str| fixture(&format!("Extractor\\{name}"));
    let rows = [
        // parent property
        (
            "ParentWithSelfDocBlock",
            "selfProp",
            "ParentWithSelfDocBlock",
        ),
        // parent property from child
        (
            "ChildWithSelfDocBlock",
            "selfProp",
            "ParentWithSelfDocBlock",
        ),
        // parent accessor
        (
            "ParentWithSelfDocBlock",
            "selfAccessor",
            "ParentWithSelfDocBlock",
        ),
        // parent accessor from child
        (
            "ChildWithSelfDocBlock",
            "selfAccessor",
            "ParentWithSelfDocBlock",
        ),
        // parent mutator
        (
            "ParentWithSelfDocBlock",
            "selfMutator",
            "ParentWithSelfDocBlock",
        ),
        // parent mutator from child
        (
            "ChildWithSelfDocBlock",
            "selfMutator",
            "ParentWithSelfDocBlock",
        ),
        // trait property
        (
            "ClassUsingTraitWithSelfDocBlock",
            "selfTraitProp",
            "ClassUsingTraitWithSelfDocBlock",
        ),
        // trait accessor
        (
            "ClassUsingTraitWithSelfDocBlock",
            "selfTraitAccessor",
            "ClassUsingTraitWithSelfDocBlock",
        ),
        // trait mutator
        (
            "ClassUsingTraitWithSelfDocBlock",
            "selfTraitMutator",
            "ClassUsingTraitWithSelfDocBlock",
        ),
        // trait property from child
        (
            "ChildOfParentUsingTrait",
            "selfTraitProp",
            "ParentUsingTraitWithSelfDocBlock",
        ),
        // trait accessor from child
        (
            "ChildOfParentUsingTrait",
            "selfTraitAccessor",
            "ParentUsingTraitWithSelfDocBlock",
        ),
        // trait mutator from child
        (
            "ChildOfParentUsingTrait",
            "selfTraitMutator",
            "ParentUsingTraitWithSelfDocBlock",
        ),
        // nested trait property
        (
            "ClassUsingNestedTrait",
            "innerSelfProp",
            "ClassUsingNestedTrait",
        ),
        // promoted property
        (
            "ParentWithPromotedSelfDocBlock",
            "promotedSelfProp",
            "ParentWithPromotedSelfDocBlock",
        ),
        // promoted property from child
        (
            "ChildOfParentWithPromotedSelfDocBlock",
            "promotedSelfProp",
            "ParentWithPromotedSelfDocBlock",
        ),
    ];
    check_rows(
        &extractor(),
        rows.into_iter()
            .map(|(class, property, expected)| (f(class), property, Some(obj(&f(expected)))))
            .collect(),
    );
}

#[test]
fn testInheritedPromotedPropertyWithConstructorOverride() {
    // Upstream: `Type::dict(Type::int(), Type::string())`. PHP drops the
    // extra argument (`dict()` has one parameter), so the type is `dict(int)`.
    let expected_items_type = || dict(Type::int());
    check_rows(
        &extractor(),
        vec![
            // parent promoted property
            (
                fixture("Extractor\\ParentWithPromotedPropertyDocBlock"),
                "items",
                Some(expected_items_type()),
            ),
            // child without constructor override
            (
                fixture("Extractor\\ChildWithoutConstructorOverride"),
                "items",
                Some(expected_items_type()),
            ),
            // child with constructor override
            (
                fixture("Extractor\\ChildWithConstructorOverride"),
                "items",
                Some(expected_items_type()),
            ),
        ],
    );
}

#[test]
fn testUnknownPseudoType() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &fixture("PseudoTypeDummy"), "unknownPseudoType"),
        Some(obj(
            "Symfony\\Component\\PropertyInfo\\Tests\\Fixtures\\unknownpseudo"
        ))
    );
}

#[test]
fn testScalarPseudoType() {
    let extractor = extractor();
    assert_eq!(
        get_type(&extractor, &fixture("PseudoTypeDummy"), "scalarPseudoType"),
        Some(obj("scalar"))
    );
}

fn check_constructor_rows(class: &str, rows: Vec<(&str, Option<Type>)>) {
    let extractor = extractor();
    let failures: Vec<String> = rows
        .into_iter()
        .filter_map(|(property, expected)| {
            let actual = extractor.get_type_from_constructor(class, property);
            match actual {
                Ok(actual) if actual == expected => None,
                other => Some(format!("{property}: expected {expected:?}, got {other:?}")),
            }
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testExtractConstructorType() {
    check_constructor_rows(
        &fixture("ConstructorDummy"),
        vec![
            ("date", Some(Type::int())),
            ("timezone", Some(obj("DateTimeZone"))),
            ("dateObject", Some(obj("DateTimeInterface"))),
            ("dateTime", None),
            ("ddd", None),
            ("mixed", Some(Type::mixed())),
        ],
    );
}

#[test]
fn testExtractConstructorTypesWithOnlyVarTags() {
    check_constructor_rows(
        &fixture("ConstructorDummyWithVarTagsDocBlock"),
        vec![
            ("date", Some(Type::int())),
            ("dateObject", Some(obj("DateTimeInterface"))),
            ("objectsArray", Some(array(fobj("ConstructorDummy")))),
            ("dateTime", None),
            ("mixed", None),
            ("timezone", None),
        ],
    );
}

#[test]
fn testExtractConstructorTypesIgnoresTheDocBlockOfAPlainProperty() {
    check_constructor_rows(
        &fixture("ConstructorDummyWithPropertyDocBlock"),
        vec![("date", None), ("objectsArray", None)],
    );
}

#[test]
fn testPseudoType() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("PseudoTypesDummy"),
            vec![
                ("classString", Some(Type::string())),
                ("classStringGeneric", Some(Type::string())),
                ("htmlEscapedString", Some(Type::string())),
                ("lowercaseString", Some(Type::string())),
                ("nonEmptyLowercaseString", Some(Type::string())),
                ("nonEmptyString", Some(Type::string())),
                ("numericString", Some(Type::string())),
                ("traitString", Some(Type::string())),
                ("positiveInt", Some(Type::int())),
                ("true", Some(Type::true_type())),
                ("false", Some(Type::false_type())),
                ("valueOfStrings", None),
                ("valueOfIntegers", None),
                ("valueOfIntEnum", None),
                ("valueOfStringEnum", None),
                ("valueOfNullableIntEnum", None),
                ("valueOfNullableStringEnum", None),
                ("keyOfStrings", None),
                ("keyOfIntegers", None),
                ("arrayKey", None),
                // IntMask and IntMaskOf exist in type-resolver 2
                ("intMask", Some(Type::int())),
                ("intMaskOf", Some(Type::int())),
                ("conditional", None),
                ("offsetAccess", None),
            ],
        ),
    );
}

#[test]
fn testExtractPromotedProperty() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("Php80Dummy"),
            vec![
                ("promoted", None),
                ("promotedAndMutated", Some(Type::string())),
            ],
        ),
    );
}

#[test]
fn testSkipVoidNeverReturnTypeAccessors() {
    let extractor = extractor();
    let class = fixture("VoidNeverReturnTypeDummy");
    // Methods that return void or never should be skipped, so no types
    // should be extracted
    assert_eq!(get_type(&extractor, &class, "voidProperty"), None);
    assert_eq!(get_type(&extractor, &class, "neverProperty"), None);
    // Normal getter should still work
    assert_eq!(
        get_type(&extractor, &class, "normalProperty"),
        Some(Type::string())
    );
}

#[test]
fn testPromotedPropertyDocBlock() {
    let extractor = extractor();
    let class = fixture("Extractor\\PromotedPropertiesWithDocBlock");
    let rows = [
        // description from constructor @param
        (
            "foo",
            Some("Just a foo property"),
            None,
            Some(Type::string()),
        ),
        // promoted property with no docblock
        ("bar", None, None, None),
        // description and type from inline @var
        ("baz", Some("A baz property"), None, Some(Type::string())),
        // inline @var wins over constructor @param
        (
            "qux",
            Some("An overridden qux property"),
            None,
            Some(Type::int()),
        ),
        // long description from inline docblock
        (
            "corge",
            Some("A corge property."),
            Some("A detailed explanation of corge."),
            None,
        ),
    ];
    for (property, short_description, long_description, ty) in rows {
        assert_eq!(
            (
                short_description.map(str::to_owned),
                long_description.map(str::to_owned),
                ty
            ),
            (
                short(&extractor, &class, property),
                long(&extractor, &class, property),
                get_type(&extractor, &class, property)
            ),
            "{property}"
        );
    }
}

#[test]
fn testAbstractMethodInTraitAfterUseDocBlock() {
    assert_eq!(
        Some(fobj(
            "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace"
        )),
        get_type(
            &extractor(),
            &fixture("TraitUsage\\DummyUsingTraitWithUseDocBlock"),
            "abstractMethodInTraitInAnotherNamespace"
        )
    );
}

#[test]
fn testConstructorDefinedByTrait() {
    check_constructor_rows(
        &fixture("TraitUsage\\DummyUsingTrait"),
        vec![(
            "dummyInConstructor",
            Some(fobj(
                "TraitUsage\\AnotherNamespace\\DummyInAnotherNamespace",
            )),
        )],
    );
}

#[test]
fn testIntersectionTypesAreIgnored() {
    check_rows(
        &extractor(),
        rows_of(
            &fixture("DummyIntersectionType"),
            vec![
                ("objects", None),
                ("arrayShapes", None),
                ("nullable", None),
                ("orNull", None),
                ("orString", None),
                ("collection", Some(array_any())),
            ],
        ),
    );
}

/// `Type::iterable($value, $key)`.
fn iterable(value: Option<Type>, key: Option<Type>) -> Type {
    Type::iterable(value, key).unwrap()
}

fn iterable_of_dummies() -> Type {
    iterable(Some(fobj("Dummy")), Some(Type::int()))
}

#[rstest]
#[case("keyAndValue", iterable_of_dummies())]
#[case("value", iterable(Some(fobj("Dummy")), None))]
#[case("plain", iterable(None, None))]
#[case("nullable", nullable(iterable_of_dummies()))]
#[case("nested", iterable(Some(iterable_of_dummies()), Some(Type::string())))]
#[case("arrayKey", iterable(Some(fobj("Dummy")), None))]
fn testIterableTypes(#[case] property: &str, #[case] ty: Type) {
    assert_eq!(
        Some(ty),
        get_type(&extractor(), &fixture("DummyIterableType"), property)
    );
}
