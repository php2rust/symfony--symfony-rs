//! Port of TypeContextFactoryTest.php.
//!
//! Templates and type aliases come from the fixtures' doc comments
//! (`tests/data/fixtures.json`). PHPUnit's `assertEquals()` on
//! templates and type aliases ignores key order; so do [`same_entries`].
//!
//! Upstream: symfony/type-info Tests/TypeContext/TypeContextFactoryTest.php

use std::sync::Arc;

use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{Exception, Type};

use crate::common::{
    ABSTRACT_DUMMY, DUMMY, DUMMY_WITH_USES, DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS, NAMESPACE,
    TestResult, class,
};

/// `setUp()`: `new TypeContextFactory(new StringTypeResolver())`.
fn type_context_factory() -> TypeContextFactory {
    TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    )
}

const FIXTURES: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\";

/// `Fixture::class`.
fn fixture(name: &str) -> String {
    crate::common::fixtures();
    format!("{FIXTURES}{name}")
}

/// `assertEquals()` of two maps: the same keys with equal values, in any
/// order.
fn same_entries(expected: &[(&str, Type)], actual: &[(String, Type)]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .all(|(k, v)| actual.iter().any(|(ak, av)| ak == k && av == v))
}

#[track_caller]
fn assert_entries(expected: &[(&str, Type)], actual: &[(String, Type)]) {
    assert!(
        same_entries(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// The subjects the tests reflect: the class, a property, a method and
/// one of its parameters.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn each_reflection(
    class_name: &str,
    property: &str,
    method: &str,
    parameter: &str,
    check: &dyn Fn(&Subject<'_>),
) {
    let info = class(class_name);
    let property = info.get_property(property).unwrap();
    let get_method = info.get_method(method).unwrap();
    check(&Subject::Class(&info));
    check(&Subject::Property(property));
    check(&Subject::Function(Function::Method(get_method)));
    let parameter = get_method
        .parameters
        .iter()
        .find(|p| p.name == parameter)
        .unwrap_or_else(|| panic!("no parameter {parameter}"));
    check(&Subject::Parameter {
        function: Function::Method(get_method),
        parameter,
    });
}

#[test]
fn testCollectClassNames() -> TestResult {
    let factory = type_context_factory();
    class(DUMMY);
    let type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    assert_eq!(type_context.called_class_name, DUMMY);
    assert_eq!(type_context.declaring_class_name, ABSTRACT_DUMMY);

    let info = class(DUMMY);
    let subjects = [
        Subject::Class(&info),
        Subject::Property(info.get_property("id").unwrap()),
        Subject::Function(Function::Method(info.get_method("getId").unwrap())),
        Subject::Parameter {
            function: Function::Method(info.get_method("setId").unwrap()),
            parameter: &info.get_method("setId").unwrap().parameters[0],
        },
    ];
    for subject in &subjects {
        let type_context = factory.create_from_reflection(subject).unwrap().unwrap();
        assert_eq!(type_context.called_class_name, DUMMY);
        assert_eq!(type_context.declaring_class_name, DUMMY);
    }
    Ok(())
}

#[test]
fn testCacheResultWhenToStringTypeResolver() -> TestResult {
    class(DUMMY);
    let factory = type_context_factory();
    let type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    let cached_type_context = factory.create_from_class_name(DUMMY, Some(ABSTRACT_DUMMY))?;
    assert!(Arc::ptr_eq(&type_context, &cached_type_context));
    Ok(())
}

#[test]
fn testCollectNamespace() -> TestResult {
    let factory = type_context_factory();
    class(DUMMY);
    assert_eq!(
        factory
            .create_from_class_name(DUMMY, None)?
            .namespace
            .as_deref(),
        Some(NAMESPACE)
    );
    let info = class(DUMMY);
    let set_id = info.get_method("setId").unwrap();
    for subject in [
        Subject::Class(&info),
        Subject::Property(info.get_property("id").unwrap()),
        Subject::Function(Function::Method(info.get_method("getId").unwrap())),
        Subject::Parameter {
            function: Function::Method(set_id),
            parameter: &set_id.parameters[0],
        },
    ] {
        assert_eq!(
            factory
                .create_from_reflection(&subject)
                .unwrap()
                .unwrap()
                .namespace
                .as_deref(),
            Some(NAMESPACE)
        );
    }
    Ok(())
}

fn uses(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, c)| ((*a).to_owned(), (*c).to_owned()))
        .collect()
}

#[test]
fn testCollectUses() -> TestResult {
    let factory = type_context_factory();
    class(DUMMY);
    assert_eq!(factory.create_from_class_name(DUMMY, None)?.uses, []);

    let expected = uses(&[
        ("Type", "Symfony\\Component\\TypeInfo\\Type"),
        ("TI", "Symfony\\Component\\TypeInfo\\TypeIdentifier"),
        ("DateTimeInterface", "DateTimeInterface"),
        ("DateTime", "DateTimeImmutable"),
    ]);
    assert_eq!(
        factory.create_from_class_name(DUMMY_WITH_USES, None)?.uses,
        expected
    );
    each_reflection(
        DUMMY_WITH_USES,
        "createdAt",
        "setCreatedAt",
        "createdAt",
        &|subject| {
            assert_eq!(
                factory
                    .create_from_reflection(subject)
                    .unwrap()
                    .unwrap()
                    .uses,
                expected
            );
        },
    );
    Ok(())
}

#[test]
fn testCollectUsesWindowsLineEndings() -> TestResult {
    let file = include_str!("Fixtures/DummyWithUsesWindowsLineEndings.php");
    assert_eq!(
        file.split_inclusive('\n').count(),
        file.matches("\r\n").count()
    );
    let factory = type_context_factory();
    let expected = uses(&[
        ("Type", "Symfony\\Component\\TypeInfo\\Type"),
        ("DateTimeInterface", "DateTimeInterface"),
        ("DateTime", "DateTimeImmutable"),
    ]);
    class(DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS);
    assert_eq!(
        factory
            .create_from_class_name(DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS, None)?
            .uses,
        expected
    );
    each_reflection(
        DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS,
        "createdAt",
        "setCreatedAt",
        "createdAt",
        &|subject| {
            assert_eq!(
                factory
                    .create_from_reflection(subject)
                    .unwrap()
                    .unwrap()
                    .uses,
                expected
            );
        },
    );
    Ok(())
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn int_or(other: Type) -> Type {
    Type::union(vec![Type::int(), other]).unwrap()
}

#[test]
fn testCollectTemplates() -> TestResult {
    let factory = type_context_factory();
    for name in [
        "DummyWithTemplates",
        "DummyWithPhpstanTemplates",
        "DummyWithPsalmTemplates",
    ] {
        let class_name = fixture(name);
        let class_templates = [("T", int_or(Type::string())), ("U", Type::mixed())];
        assert_entries(
            &class_templates,
            &factory.create_from_class_name(&class_name, None)?.templates,
        );
        let info = class(&class_name);
        for subject in [
            Subject::Class(&info),
            Subject::Property(info.get_property("price").unwrap()),
        ] {
            assert_entries(
                &class_templates,
                &factory.create_from_reflection(&subject)?.unwrap().templates,
            );
        }
        let get_price = info.get_method("getPrice").unwrap();
        let method_templates = [
            ("T", int_or(Type::float())),
            ("U", Type::mixed()),
            ("V", Type::mixed()),
        ];
        for subject in [
            Subject::Function(Function::Method(get_price)),
            Subject::Parameter {
                function: Function::Method(get_price),
                parameter: get_price
                    .parameters
                    .iter()
                    .find(|p| p.name == "inCents")
                    .unwrap(),
            },
        ] {
            assert_entries(
                &method_templates,
                &factory.create_from_reflection(&subject)?.unwrap().templates,
            );
        }
    }
    Ok(())
}

#[test]
fn testCollectTemplatesWithParent() -> TestResult {
    let factory = type_context_factory();
    let expected = [(
        "T",
        Type::object_of(&fixture("AnotherNamespace\\DummyInDifferentNs")),
    )];
    for name in [
        "DummyWithTemplateAndParent",
        "AnotherNamespace\\DummyWithTemplateAndParentInDifferentNs",
    ] {
        let info = class(&fixture(name));
        assert_entries(
            &expected,
            &factory
                .create_from_reflection(&Subject::Class(&info))?
                .unwrap()
                .templates,
        );
    }
    Ok(())
}

#[test]
fn testDoNotCollectTemplatesWhenToStringTypeResolver() -> TestResult {
    let type_context_factory = TypeContextFactory::new();
    assert_eq!(
        type_context_factory
            .create_from_class_name(&fixture("DummyWithTemplates"), None)?
            .templates,
        []
    );
    Ok(())
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn shape(types: Vec<Type>) -> Type {
    Type::array_shape(
        types
            .into_iter()
            .enumerate()
            .map(|(i, t)| (php_value::Key::Int(i64::try_from(i).unwrap()), t.into()))
            .collect(),
        true,
        None,
        None,
    )
    .unwrap()
}

fn dummy_with_type_aliases_aliases() -> Vec<(&'static str, Type)> {
    let custom_array = || shape(vec![Type::int(), Type::string(), Type::bool()]);
    vec![
        ("CustomString", Type::string()),
        ("CustomInt", Type::int()),
        ("CustomArray", custom_array()),
        ("AliasedCustomInt", Type::int()),
        ("PsalmCustomString", Type::string()),
        ("PsalmCustomInt", Type::int()),
        ("PsalmCustomArray", custom_array()),
        ("PsalmAliasedCustomInt", Type::int()),
    ]
}

#[test]
fn testCollectTypeAliases() -> TestResult {
    let cases: Vec<(Vec<(&str, Type)>, &str)> = vec![
        (dummy_with_type_aliases_aliases(), "DummyWithTypeAliases"),
        (dummy_with_type_aliases_aliases(), "DummyWithTypeAliases"),
        (dummy_with_type_aliases_aliases(), "DummyWithTypeAliases"),
        (
            vec![("CustomInt", Type::int())],
            "DummyWithImportedOnlyTypeAliases",
        ),
        (
            vec![("AliasWithTemplate", Type::template("T", None))],
            "DummyWithTemplateTypeAlias",
        ),
    ];
    for (expected_type_aliases, class_name) in cases {
        let factory = type_context_factory();
        assert_entries(
            &expected_type_aliases,
            &factory
                .create_from_class_name(&fixture(class_name), None)?
                .type_aliases,
        );
    }
    Ok(())
}

#[test]
fn testCollectTypeAliasesWithExtraTypeAliases() -> TestResult {
    // PHP resolves the extra aliases' Type objects as strings.
    let type_context_factory = TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        vec![
            ("Custom".to_owned(), Type::int().to_string()),
            // will be overridden by the resolved type alias
            (
                "CustomArray".to_owned(),
                Type::list(Some(Type::bool()))?.to_string(),
            ),
        ],
    );

    assert_entries(
        &[
            ("Custom", Type::int()),
            ("CustomArray", Type::list(Some(Type::bool()))?),
        ],
        &type_context_factory
            .create_from_class_name(DUMMY, None)?
            .type_aliases,
    );

    let mut expected = vec![("Custom", Type::int())];
    expected.extend(dummy_with_type_aliases_aliases());
    assert_entries(
        &expected,
        &type_context_factory
            .create_from_class_name(&fixture("DummyWithTypeAliases"), None)?
            .type_aliases,
    );
    Ok(())
}

#[test]
fn testDoNotCollectTypeAliasesWhenToStringTypeResolver() -> TestResult {
    let type_context_factory = TypeContextFactory::new();
    assert_eq!(
        type_context_factory
            .create_from_class_name(&fixture("DummyWithTypeAliases"), None)?
            .type_aliases,
        []
    );
    Ok(())
}

#[track_caller]
fn assert_logic_exception(class_name: &str, message: &str) {
    match type_context_factory().create_from_class_name(&fixture(class_name), None) {
        Err(Exception::Logic(m)) => assert_eq!(m, message),
        other => panic!("expected a LogicException, got {other:?}"),
    }
}

#[test]
fn testThrowWhenImportingInvalidAlias() {
    assert_logic_exception(
        "DummyWithInvalidTypeAliasImport",
        &format!(
            "Cannot find any \"Invalid\" type alias in \"{}\".",
            fixture("DummyWithTypeAliases")
        ),
    );
}

#[test]
fn testThrowWhenCannotResolveTypeAlias() {
    assert_logic_exception(
        "DummyWithInvalidTypeAlias",
        "Cannot resolve \"Invalid\" type alias.",
    );
}

#[test]
fn testThrowWhenTypeAliasNotImportedFromValidClassName() {
    assert_logic_exception(
        "DummyWithTypeAliasImportedFromInvalidClassName",
        "Type alias \"Invalid\" is not imported from a valid class name.",
    );
}

#[test]
fn testThrowWhenImportingRecursiveTypeAliases() {
    assert_logic_exception(
        "DummyWithRecursiveTypeAliases",
        "Cannot resolve \"Bar\" type alias.",
    );
}

#[test]
fn testThrowWhenImportingTypeAliasesCyclically() {
    assert_logic_exception(
        "DummyWithMutuallyImportedTypeAliasesA",
        &format!(
            "Cannot import \"Foo\" type alias from \"{}\" as it is recursive.",
            fixture("DummyWithMutuallyImportedTypeAliasesA")
        ),
    );
}
