//! Port of PhpDocAwareReflectionTypeResolverTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/PhpDocAwareReflectionTypeResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_rustfony_type_info::class_table::{ClassKind, ClassSource};
use php2rs_rustfony_type_info::reflection::{Function, Subject};
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{
    PhpDocAwareReflectionTypeResolver, StringTypeResolver, TypeResolver, TypeResolverInterface,
};
use php2rs_rustfony_type_info::{Exception, IsList, Type, class_table};
use rstest::rstest;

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

/// The rows of `testReadPhpDoc()` for the fixtures of `PhpDocInheritance`:
/// what is resolved, the expected type, the class and its member.
type InheritanceRows = Vec<(&'static str, Type, &'static str, MemberName)>;

#[derive(Debug, Clone, Copy)]
enum MemberName {
    Method(&'static str),
    /// A method and its parameter.
    Parameter(&'static str, &'static str),
    Property(&'static str),
}

fn object(name: &str) -> Type {
    Type::object_of(&format!("{NAMESPACE}\\PhpDocInheritance\\{name}"))
}

fn list_of(name: &str) -> Result<Type, Exception> {
    Type::list(Some(object(name)))
}

fn items() -> Result<Type, Exception> {
    list_of("Item")
}

#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn parent_members() -> Result<InheritanceRows, Exception> {
    use MemberName::{Method, Parameter};
    Ok(vec![
        ("parent method", items()?, "ChildDummy", Method("getItems")),
        (
            "parent method without native types",
            items()?,
            "ChildDummy",
            Method("getUntyped"),
        ),
        (
            "native type added by the override",
            items()?,
            "ChildDummy",
            Method("getAddedNative"),
        ),
        (
            "native type that fits the inherited type",
            Type::nullable(Type::collection(
                Type::object_of("Traversable"),
                Some(object("Item")),
                Some(Type::int()),
                IsList::No,
            )?)?,
            "AddsNativeTypes",
            Method("getCollection"),
        ),
        (
            "native type more precise than mixed",
            Type::nullable(Type::int())?,
            "AddsNativeTypes",
            Method("getId"),
        ),
        (
            "native class more precise than an inherited object",
            Type::nullable(object("Item"))?,
            "AddsNativeTypes",
            Method("getOwner"),
        ),
        (
            "native array more precise than an inherited iterable",
            Type::array(None, None, IsList::No)?,
            "AddsNativeTypes",
            Method("getLines"),
        ),
        (
            "docblock with a description only",
            items()?,
            "ChildDummy",
            Method("getDescribed"),
        ),
        (
            "docblock with another tag",
            items()?,
            "ChildDummy",
            Method("getDeprecated"),
        ),
        (
            "inheritDoc",
            items()?,
            "ChildDummy",
            Method("getInheritDoc"),
        ),
        (
            "own tag",
            Type::dict(Some(object("Item")))?,
            "ChildDummy",
            Method("getOwn"),
        ),
        (
            "nullable native type made non-nullable",
            Type::array(None, None, IsList::No)?,
            "ChildDummy",
            Method("getNullable"),
        ),
        (
            "iterable native type made an array",
            Type::array(None, None, IsList::No)?,
            "ChildDummy",
            Method("getIterable"),
        ),
        (
            "native self type",
            object("ChildDummy"),
            "ChildDummy",
            Method("getNativeSelf"),
        ),
        (
            "unsupported type",
            Type::union(vec![Type::int(), Type::string()])?,
            "ChildDummy",
            Method("getUnsupported"),
        ),
        (
            "private parent method",
            Type::array(None, None, IsList::No)?,
            "ChildDummy",
            Method("getPrivate"),
        ),
        (
            "parameter of a parent method",
            items()?,
            "ChildDummy",
            Parameter("setTags", "tags"),
        ),
        (
            "renamed parameter of a parent method",
            items()?,
            "ChildDummy",
            Parameter("setRenamed", "values"),
        ),
        (
            "wider parameter of a parent method",
            Type::iterable(None, None)?,
            "ChildDummy",
            Parameter("setWidened", "tags"),
        ),
        (
            "return type of a partially documented method",
            items()?,
            "ChildDummy",
            Method("merge"),
        ),
        (
            "undocumented parameter of a partially documented method",
            items()?,
            "ChildDummy",
            Parameter("merge", "first"),
        ),
        (
            "documented parameter of a partially documented method",
            Type::array(Some(object("Item")), None, IsList::No)?,
            "ChildDummy",
            Parameter("merge", "second"),
        ),
        (
            "grandparent method",
            items()?,
            "GrandChildDummy",
            Method("getItems"),
        ),
        (
            "chain of overrides",
            items()?,
            "GrandChildDummy",
            Method("getChain"),
        ),
    ])
}

fn interface_members() -> Result<InheritanceRows, Exception> {
    use MemberName::{Method, Parameter};
    Ok(vec![
        (
            "interface method",
            items()?,
            "ImplementsInterface",
            Method("getItems"),
        ),
        (
            "parameter of an interface method",
            items()?,
            "ImplementsInterface",
            Parameter("setTags", "tags"),
        ),
        (
            "interface of the parent",
            items()?,
            "ChildOfImplementing",
            Method("getItems"),
        ),
        (
            "first interface",
            list_of("A")?,
            "ImplementsAB",
            Method("getItems"),
        ),
        (
            "first interface in another order",
            list_of("B")?,
            "ImplementsBA",
            Method("getItems"),
        ),
        (
            "first documented interface",
            list_of("B")?,
            "ImplementsUndocumentedFirst",
            Method("getItems"),
        ),
        (
            "parent interface",
            list_of("A")?,
            "ImplementsSub",
            Method("getItems"),
        ),
        (
            "parent before interface",
            list_of("A")?,
            "ParentAImplementsB",
            Method("getItems"),
        ),
        (
            "interface after a parent docblock without tag",
            items()?,
            "DescribedParentAndInterface",
            Method("getItems"),
        ),
    ])
}

fn trait_members() -> Result<InheritanceRows, Exception> {
    use MemberName::Method;
    Ok(vec![
        (
            "abstract trait method",
            items()?,
            "ImplementsAbstractTrait",
            Method("getItems"),
        ),
        (
            "private abstract trait method",
            items()?,
            "ImplementsAbstractTrait",
            Method("getHidden"),
        ),
        (
            "self in an abstract trait method",
            Type::list(Some(object("ImplementsAbstractTrait")))?,
            "ImplementsAbstractTrait",
            Method("getSelves"),
        ),
        (
            "native self type of an abstract trait method",
            object("ImplementsAbstractTrait"),
            "ImplementsAbstractTrait",
            Method("getNativeSelf"),
        ),
        (
            "concrete trait method",
            Type::array(None, None, IsList::No)?,
            "OverridesConcreteTrait",
            Method("getItems"),
        ),
        (
            "trait method overriding a parent method",
            list_of("A")?,
            "UndocumentedTraitWithParent",
            Method("getItems"),
        ),
        (
            "trait method implementing an interface method",
            items()?,
            "UndocumentedTraitWithInterface",
            Method("getItems"),
        ),
        (
            "parent before abstract trait method",
            list_of("A")?,
            "ParentVsAbstractTrait",
            Method("getItems"),
        ),
        (
            "interface before abstract trait method",
            list_of("B")?,
            "InterfaceVsAbstractTrait",
            Method("getItems"),
        ),
        (
            "abstract trait method replaced by the parent method",
            Type::array(None, None, IsList::No)?,
            "ParentKeptOverAbstractTrait",
            Method("getItems"),
        ),
        (
            "abstract trait method after a docblock on the use statement",
            items()?,
            "AfterUseDocBlock",
            Method("getItems"),
        ),
        (
            "parent method declared by a trait",
            items()?,
            "ChildOfParentUsingDocumentedTrait",
            Method("getItems"),
        ),
    ])
}

fn source_contexts() -> Result<InheritanceRows, Exception> {
    use MemberName::Method;
    Ok(vec![
        (
            "class imported by the parent",
            object("Model\\Sub\\Thing"),
            "Entity\\ChildInEntity",
            Method("getThing"),
        ),
        (
            "class in the namespace of the parent",
            object("Model\\Widget"),
            "Entity\\ChildInEntity",
            Method("getWidget"),
        ),
        (
            "self",
            object("Model\\ParentInModel"),
            "Entity\\ChildInEntity",
            Method("getSelf"),
        ),
        (
            "static",
            object("Entity\\ChildInEntity"),
            "Entity\\ChildInEntity",
            Method("getStatic"),
        ),
        (
            "$this",
            object("Entity\\ChildInEntity"),
            "Entity\\ChildInEntity",
            Method("getThis"),
        ),
        (
            "list of self",
            Type::list(Some(object("Model\\ParentInModel")))?,
            "Entity\\ChildInEntity",
            Method("getSelfList"),
        ),
        (
            "parent",
            object("Model\\GrandParentInModel"),
            "Entity\\ChildInEntity",
            Method("getParentObject"),
        ),
        (
            "type alias of the parent",
            items()?,
            "Entity\\ChildInEntity",
            Method("getAliased"),
        ),
        (
            "parent method declared by a trait in another namespace",
            object("Model\\Sub\\Gadget"),
            "Entity\\ChildInEntity",
            Method("getGadget"),
        ),
        (
            "template bound by the class",
            items()?,
            "BoundChild",
            Method("getItems"),
        ),
        (
            "template bound by an implementation",
            items()?,
            "BoundImplementation",
            Method("getItems"),
        ),
        (
            "unbound template",
            Type::list(Some(Type::template("TItem", None)))?,
            "UnboundChild",
            Method("getItems"),
        ),
        (
            "template bound by a parent for its trait",
            items()?,
            "ChildOfParentUsingGenericTrait",
            Method("getItems"),
        ),
        (
            "template bound through a parent",
            items()?,
            "BoundLeaf",
            Method("getItems"),
        ),
    ])
}

#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn properties() -> Result<InheritanceRows, Exception> {
    use MemberName::{Parameter, Property};
    Ok(vec![
        (
            "promoted property of the parent",
            items()?,
            "ChildWithoutParameter",
            Property("items"),
        ),
        (
            "promoted property documented by the parent constructor",
            items()?,
            "ChildPromotingOwn",
            Property("items"),
        ),
        (
            "constructor parameter documented by the parent constructor",
            items()?,
            "ChildPromotingOwn",
            Parameter("__construct", "items"),
        ),
        (
            "promoted property documented nowhere",
            Type::string(),
            "ChildPromotingOwn",
            Property("name"),
        ),
        (
            "promoted property promoted again",
            items()?,
            "ChildPromotingAgain",
            Property("items"),
        ),
        (
            "property redeclaring a promoted property",
            items()?,
            "ChildRedeclaringPromotedProperty",
            Property("items"),
        ),
        (
            "promoted property declared by the parent",
            Type::array(None, None, IsList::No)?,
            "ChildPromotingParentProperty",
            Property("items"),
        ),
        (
            "constructor parameter",
            items()?,
            "ChildPlain",
            Parameter("__construct", "items"),
        ),
        (
            "constructor parameter at another position",
            items()?,
            "ChildReordered",
            Parameter("__construct", "items"),
        ),
        (
            "parameter of an abstract parent constructor",
            items()?,
            "ImplementsAbstractConstructor",
            Parameter("__construct", "items"),
        ),
        (
            "parameter of an interface constructor",
            items()?,
            "ImplementsConstructorInterface",
            Parameter("__construct", "items"),
        ),
        (
            "typed property",
            items()?,
            "ChildWithProperties",
            Property("typed"),
        ),
        (
            "untyped property",
            items()?,
            "ChildWithProperties",
            Property("untyped"),
        ),
        (
            "protected property made public",
            items()?,
            "ChildWithProperties",
            Property("widened"),
        ),
        (
            "private parent property",
            Type::array(None, None, IsList::No)?,
            "ChildWithProperties",
            Property("private"),
        ),
        (
            "trait property declared again",
            Type::array(None, None, IsList::No)?,
            "ChildWithProperties",
            Property("fromTrait"),
        ),
        (
            "interface property",
            items()?,
            "ImplementsPropertyInterface",
            Property("items"),
        ),
        (
            "abstract property",
            items()?,
            "ImplementsAbstractProperty",
            Property("items"),
        ),
        (
            "property after a docblock on the use statement",
            items()?,
            "AfterUseDocBlockProperty",
            Property("typed"),
        ),
    ])
}

/// The reflection of a member.
fn subject(reflection: &ClassInfo, member: MemberName) -> Subject<'_> {
    let method = |name: &str| reflection.get_method(name).unwrap();
    match member {
        MemberName::Method(name) => Subject::Function(Function::Method(method(name))),
        MemberName::Property(name) => Subject::Property(reflection.get_property(name).unwrap()),
        MemberName::Parameter(name, parameter) => Subject::Parameter {
            function: Function::Method(method(name)),
            parameter: method(name)
                .parameters
                .iter()
                .find(|p| p.name == parameter)
                .unwrap(),
        },
    }
}

/// The rows of `testReadPhpDoc()` for members that inherit their tag.
#[rstest]
#[case::parent_members(parent_members)]
#[case::interface_members(interface_members)]
#[case::trait_members(trait_members)]
#[case::source_contexts(source_contexts)]
#[case::properties(properties)]
fn read_inherited_php_doc(#[case] rows: fn() -> Result<InheritanceRows, Exception>) -> TestResult {
    let resolver = resolver(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ));
    for (label, expected, class_name, member) in rows()? {
        let reflection = class(&format!("{NAMESPACE}\\PhpDocInheritance\\{class_name}"));
        let subject = subject(&reflection, member);
        assert_eq!(expected, resolver.resolve(&subject, None)?, "{label}");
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

fn list_of_int() -> Type {
    Type::list(Some(Type::int())).expect("a list")
}

fn nullable(ty: Type) -> Type {
    Type::nullable(ty).expect("a nullable type")
}

#[rstest]
#[case::property(nullable(list_of_int()), MemberName::Property("list"))]
#[case::property_with_a_union_type(nullable(Type::int()), MemberName::Property("union"))]
#[case::property_with_a_nullable_phpdoc_type(
    nullable(list_of_int()),
    MemberName::Property("nullable")
)]
#[case::property_with_a_mixed_native_type(Type::int(), MemberName::Property("mixed"))]
#[case::property_without_a_native_type(Type::int(), MemberName::Property("untyped"))]
#[case::property_with_a_non_nullable_native_type(
    list_of_int(),
    MemberName::Property("nonNullable")
)]
#[case::promoted_property_with_param(nullable(list_of_int()), MemberName::Property("promoted"))]
#[case::promoted_property_with_var(nullable(list_of_int()), MemberName::Property("promotedVar"))]
#[case::parameter(nullable(list_of_int()), MemberName::Parameter("getList", "list"))]
#[case::return_type(nullable(list_of_int()), MemberName::Method("getList"))]
#[case::return_type_with_never(Type::never(), MemberName::Method("getNever"))]
#[case::return_type_with_void(Type::void(), MemberName::Method("getVoid"))]
fn testNullableNativeTypeWithNonNullablePhpDoc(
    #[case] expected: Type,
    #[case] member: MemberName,
) -> TestResult {
    let reflection = class(&format!("{NAMESPACE}\\DummyWithNullableNativeTypes"));

    assert_eq!(
        expected,
        TypeResolver::create(None).resolve(&subject(&reflection, member), None)?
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
