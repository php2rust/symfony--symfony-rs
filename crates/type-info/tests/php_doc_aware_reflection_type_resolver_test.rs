//! Port of PhpDocAwareReflectionTypeResolverTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/PhpDocAwareReflectionTypeResolverTest.php

use std::sync::Arc;

use php_value::Key;
use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use symfony_type_info::class_table::{ClassKind, ClassSource};
use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{
    PhpDocAwareReflectionTypeResolver, StringTypeResolver, TypeResolver, TypeResolverInterface,
};
use symfony_type_info::{IsList, Type, class_table};

use crate::common::{ABSTRACT_DUMMY, DUMMY, DUMMY_IN_DIFFERENT_NS, NAMESPACE, TestResult, class};

const DUMMY_WITH_PHP_DOC: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyWithPhpDoc";

fn resolver(type_context_factory: TypeContextFactory) -> PhpDocAwareReflectionTypeResolver {
    PhpDocAwareReflectionTypeResolver::new(
        Arc::new(TypeResolver::create(None)),
        Arc::new(StringTypeResolver::default()),
        Arc::new(type_context_factory),
    )
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn quoted_keys_shape() -> Type {
    Type::array_shape(
        vec![
            (Key::from("it's"), Type::int().into()),
            (Key::from("quoted key"), Type::int().into()),
        ],
        true,
        None,
        None,
    )
    .unwrap()
}

#[test]
fn testReadPhpDoc() -> TestResult {
    let resolver = resolver(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ));
    let reflection = class(DUMMY_WITH_PHP_DOC);
    let property = |name: &str| reflection.get_property(name).unwrap();
    let get_next_dummy = reflection.get_method("getNextDummy").unwrap();

    let cases: Vec<(Type, Subject<'_>)> = vec![
        (
            Type::array(Some(Type::object_of(DUMMY)), None, IsList::No)?,
            Subject::Property(property("arrayOfDummies")),
        ),
        (Type::bool(), Subject::Property(property("promoted"))),
        (Type::string(), Subject::Property(property("promotedVar"))),
        (
            Type::string(),
            Subject::Property(property("promotedVarAndParam")),
        ),
        (
            Type::object_of(DUMMY),
            Subject::Function(Function::Method(get_next_dummy)),
        ),
        (
            Type::object_of(DUMMY),
            Subject::Parameter {
                function: Function::Method(get_next_dummy),
                parameter: &get_next_dummy.parameters[0],
            },
        ),
        (Type::int(), Subject::Property(property("aliasedInt"))),
        (
            quoted_keys_shape(),
            Subject::Property(property("arrayShapeWithQuotedKeys")),
        ),
        (
            quoted_keys_shape(),
            Subject::Property(property("aliasedArrayShapeWithQuotedKeys")),
        ),
        (Type::string(), Subject::Property(property("literal"))),
    ];
    for (expected, reflector) in cases {
        assert_eq!(expected, resolver.resolve(&reflector, None)?);
    }
    Ok(())
}

/// The rows of `testReadPhpDoc()` for members written in a trait.
#[test]
fn read_php_doc_of_trait_members() -> TestResult {
    let resolver = resolver(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ));
    let using_trait = format!("{NAMESPACE}\\DummyUsingTraitInDifferentNs");
    let reflection = class(&using_trait);
    let get_next_dummy = reflection.get_method("getNextDummy").unwrap();
    let in_different_ns = || Type::object_of(DUMMY_IN_DIFFERENT_NS);
    for (expected, name) in [
        (Type::list(Some(Type::template("T", None)))?, "items"),
        (Type::list(Some(in_different_ns()))?, "dummies"),
        (Type::object_of(&using_trait), "self"),
        (Type::object_of(ABSTRACT_DUMMY), "parent"),
    ] {
        let property = Subject::Property(reflection.get_property(name).unwrap());
        assert_eq!(expected, resolver.resolve(&property, None)?, "{name}");
    }
    let function = Function::Method(get_next_dummy);
    assert_eq!(
        in_different_ns(),
        resolver.resolve(&Subject::Function(function), None)?
    );
    let parameter = Subject::Parameter {
        function: Function::Method(get_next_dummy),
        parameter: &get_next_dummy.parameters[0],
    };
    assert_eq!(in_different_ns(), resolver.resolve(&parameter, None)?);

    let reflection = class(&format!("{NAMESPACE}\\DummyUsingTraitWithUses"));
    for (expected, name) in [
        (in_different_ns(), "dummy"),
        (Type::object_of(DUMMY), "dummyFromTrait"),
    ] {
        let property = Subject::Property(reflection.get_property(name).unwrap());
        assert_eq!(expected, resolver.resolve(&property, None)?, "{name}");
    }
    Ok(())
}

#[test]
fn testConditionalReturnType() -> TestResult {
    let fixture = ClassInfo::new("class@anonymous\0testConditionalReturnType").method(
        MethodInfo::new("items")
            .returns("array")
            .parameter(ParameterInfo::new("grouped").typed("bool")),
    );
    class_table::declare_with_source(
        fixture.clone(),
        ClassKind::Class,
        ClassSource {
            method_doc_comments: vec![(
                "items".to_owned(),
                "/**\n * @return ($grouped is true ? array<string, list<int>> : list<int>)\n */"
                    .to_owned(),
            )],
            ..ClassSource::default()
        },
    );
    let resolver = resolver(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ));
    let ints = || Type::list(Some(Type::int()));
    let items = Function::Method(fixture.get_method("items").unwrap());
    assert_eq!(
        Type::union(vec![
            Type::array(Some(ints()?), Some(Type::string()), IsList::No)?,
            ints()?,
        ])?,
        resolver.resolve(&Subject::Function(items), None)?
    );
    Ok(())
}

#[test]
fn testFallbackWhenNoPhpDoc() -> TestResult {
    let resolver = resolver(TypeContextFactory::new());
    let reflection = class(DUMMY);
    let set_id = reflection.get_method("setId").unwrap();

    assert_eq!(
        Type::int(),
        resolver.resolve(
            &Subject::Property(reflection.get_property("id").unwrap()),
            None
        )?
    );
    assert_eq!(
        Type::int(),
        resolver.resolve(
            &Subject::Function(Function::Method(reflection.get_method("getId").unwrap())),
            None
        )?
    );
    assert_eq!(
        Type::int(),
        resolver.resolve(
            &Subject::Parameter {
                function: Function::Method(set_id),
                parameter: &set_id.parameters[0],
            },
            None
        )?
    );
    Ok(())
}
