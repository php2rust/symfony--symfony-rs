//! Upstream: symfony/object-mapper Tests/Metadata/ReflectionPropertyMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    Mapping, ObjectMapperMetadataFactoryInterface, PropertyMetadataFactoryInterface,
    PropertyReadability, ReflectionClassMetadataFactory, ReflectionObjectMapperMetadataFactory,
    ReflectionPropertyMetadataFactory,
};
use php2rs_rustfony_object_mapper::php::{Body, UserClass};

use super::{class_factory, property_factory, without_constructor};
use crate::declared::{anonymous_in, define, fixture, new, property_info, std_object};
use crate::object_mapper_test::{accessor, assert_same, fx, s};

const TEST: &str = "Metadata/ReflectionPropertyMetadataFactoryTest";
const COST_VIEW: &str = "ClassMap\\CostRequestWithSourceAndAutoMappedView";
const CHILD_ENTITY_DTO: &str = "PrivateParentProperty\\ChildEntityDto";

fn cost(amount: i64, other: i64) -> Object {
    fx("ClassMap\\Cost", &[Value::Int(amount), Value::Int(other)])
}

fn child_entity() -> Object {
    fx(
        "PrivateParentProperty\\ChildEntity",
        &[Value::Int(1), s("foo")],
    )
}

/// The factory with `PropertyAccess::createPropertyAccessor()`.
fn factory_with_accessor() -> ReflectionPropertyMetadataFactory {
    ReflectionPropertyMetadataFactory::new(
        Arc::new(ReflectionObjectMapperMetadataFactory::new()),
        Arc::new(class_factory()),
    )
    .with_property_accessor(Some(accessor()), None, None)
}

#[test]
fn testResolvesExplicitSourceNameOfAnInboundMappingReadFromTheTarget() -> Result<()> {
    let metadata = property_factory().create(
        &fx("ExplicitSource\\Source", &[]),
        &without_constructor("ExplicitSource\\Target"),
        "reason",
    )?;

    assert_eq!(1, metadata.mappings.len());
    let mapping = &metadata.mappings[0];
    assert_eq!("reasonText", mapping.source_property);
    assert_eq!("reason", mapping.target_property);
    assert_eq!(PropertyReadability::Initialized, mapping.source_readability);
    assert!(mapping.target_writable);
    assert!(metadata.same_name_mapping.is_none());
    Ok(())
}

#[test]
fn testAutoMappedPropertyReadFromTheTargetHasNoMappingAndNoSameNameMapping() -> Result<()> {
    let metadata = property_factory().create(&cost(1, 2), &fx(COST_VIEW, &[]), "amount")?;

    assert_eq!(0, metadata.mappings.len());
    assert!(metadata.target_has_property);
    assert!(metadata.same_name_mapping.is_none());
    assert_eq!(PropertyReadability::Initialized, metadata.readability);
    assert!(metadata.target_writable);
    Ok(())
}

#[test]
fn testSameNameMappingIsTakenFromTheTargetPropertyWhenTheSourceCarriesMetadata() -> Result<()> {
    let metadata = property_factory().create(
        &fx("SourceCarriesMetadata\\Lead", &[]),
        &without_constructor("SourceCarriesMetadata\\LeadDto"),
        "type",
    )?;

    assert_eq!(0, metadata.mappings.len());
    let same_name = metadata.same_name_mapping.as_ref().expect("a mapping");
    let to_type_dto = fixture("SourceCarriesMetadata\\ToTypeDto");
    assert_same(
        &Value::Array(PhpArray::list([s(&to_type_dto), s("transform")])),
        &same_name.transform,
    );
    assert_eq!(
        Some(fixture("SourceCarriesMetadata\\TypeDto")),
        metadata.target_property_class
    );
    Ok(())
}

#[test]
fn testTargetMappingWithoutSourceIsNotUsedForTheSameNameCopy() -> Result<()> {
    let metadata = property_factory().create(
        &fx("DirectionlessTargetTransform\\ProductInput", &[]),
        &fx("DirectionlessTargetTransform\\Product", &[]),
        "reference",
    )?;

    assert_eq!(0, metadata.mappings.len());
    assert!(metadata.same_name_mapping.is_none());
    Ok(())
}

#[test]
fn testMappingsDeclaredForAnotherTargetClassAreFiltered() -> Result<()> {
    /// The anonymous metadata factory of the test.
    struct Factory;

    impl ObjectMapperMetadataFactoryInterface for Factory {
        fn create(&self, _: &Object, property: Option<&str>, _: &PhpArray) -> Result<Vec<Mapping>> {
            let dto = fixture(CHILD_ENTITY_DTO);
            let to = |target: &str, class: &str| {
                Mapping::new(Some(target), None, Value::Null, Value::Null, Some(class))
            };
            Ok(match property {
                None => vec![Mapping::target(&dto)],
                Some(_) => vec![to("kept", &dto), to("dropped", "stdClass")],
            })
        }
    }

    let factory = ReflectionPropertyMetadataFactory::new(
        Arc::new(Factory),
        Arc::new(ReflectionClassMetadataFactory::new(Arc::new(Factory))),
    );

    let metadata = factory.create(
        &child_entity(),
        &without_constructor(CHILD_ENTITY_DTO),
        "name",
    )?;

    assert_eq!(1, metadata.mappings.len());
    assert_eq!("kept", metadata.mappings[0].target_property);
    Ok(())
}

#[test]
fn testPrivateParentPropertyWithoutMagicGetIsNeverReadable() -> Result<()> {
    let metadata = property_factory().create(
        &child_entity(),
        &without_constructor(CHILD_ENTITY_DTO),
        "id",
    )?;

    assert_eq!(PropertyReadability::Never, metadata.readability);
    assert!(metadata.source_declared);
    Ok(())
}

#[test]
fn testPrivatePropertyWithMagicGetIsAlwaysReadable() -> Result<()> {
    let metadata = property_factory().create(
        &fx("MagicGet\\MagicGetUser", &[]),
        &fx("MagicGet\\MagicGetUserView", &[]),
        "name",
    )?;

    assert_eq!(PropertyReadability::Always, metadata.readability);
    Ok(())
}

#[test]
fn testUndeclaredPropertyIsDynamic() -> Result<()> {
    let metadata = property_factory().create(
        &std_object(&[]),
        &fx("MagicGet\\MagicGetUserView", &[]),
        "name",
    )?;

    assert_eq!(PropertyReadability::Dynamic, metadata.readability);
    assert!(!metadata.source_declared);
    Ok(())
}

#[test]
fn testReadabilityIsDelegatedToThePropertyAccessorWhenConfigured() -> Result<()> {
    let metadata = factory_with_accessor().create(
        &fx("MagicGet\\MagicGetUser", &[]),
        &fx("MagicGet\\MagicGetUserView", &[]),
        "id",
    )?;

    assert_eq!(PropertyReadability::Accessor, metadata.readability);
    Ok(())
}

#[test]
fn testSetterIsReportedForAPropertyThatCannotBeAssigned() -> Result<()> {
    let factory = property_factory();
    let activity = fx("WriteBySetter\\Activity", &[]);
    let std = std_object(&[]);

    let name = factory.create(&std, &activity, "name")?;
    assert_eq!(Some("setName"), name.target_setter.as_deref());
    let title = factory.create(
        &fx("WriteBySetter\\RenamedActivityInput", &[]),
        &activity,
        "title",
    )?;
    assert_eq!(Some("setName"), title.mappings[0].target_setter.as_deref());
    let id = factory.create(&std, &activity, "id")?;
    assert!(id.target_setter.is_none());
    let view = factory.create(&std, &fx("MagicGet\\MagicGetUserView", &[]), "name")?;
    assert!(view.target_setter.is_none());
    Ok(())
}

#[test]
fn testSetterIsNotReportedWhenAPropertyAccessorIsConfigured() -> Result<()> {
    let factory = factory_with_accessor();
    let activity = fx("WriteBySetter\\Activity", &[]);

    let name = factory.create(&std_object(&[]), &activity, "name")?;
    assert!(name.target_setter.is_none());
    let title = factory.create(
        &fx("WriteBySetter\\RenamedActivityInput", &[]),
        &activity,
        "title",
    )?;
    assert!(title.mappings[0].target_setter.is_none());
    Ok(())
}

#[test]
fn testMetadataIsCachedPerSourceAndTargetClass() -> Result<()> {
    let factory = property_factory();

    let first = factory.create(&cost(1, 2), &fx(COST_VIEW, &[]), "amount")?;
    let second = factory.create(&cost(3, 4), &fx(COST_VIEW, &[]), "amount")?;

    assert!(Arc::ptr_eq(&first, &second));
    Ok(())
}

#[test]
fn testVirtualHookedPropertiesMetadata() -> Result<()> {
    let public = |class: &str, name: &str, ty: &str, default: Option<Value>| {
        property_info(class, name, Visibility::Public, Some(ty), default)
    };
    let target_class = anonymous_in(TEST, line!());
    let mut target = ClassInfo::new(&target_class);
    target.properties = vec![
        public(&target_class, "readable", "?string", Some(Value::Null)),
        public(&target_class, "writeOnly", "string", Some(s(""))),
    ];
    define(UserClass::new(target));

    let hooked_class = anonymous_in(TEST, line!());
    let mut hooked = ClassInfo::new(&hooked_class);
    let hook = |name: &str, ty: &str, hooks: Hooks| PropertyInfo {
        kind: PropertyKind::Virtual,
        hooks,
        ..public(&hooked_class, name, ty, None)
    };
    hooked.properties = vec![
        property_info(
            &hooked_class,
            "backing",
            Visibility::Private,
            Some("string"),
            Some(s("")),
        ),
        hook("readable", "?string", Hooks::Get),
        hook("writeOnly", "string", Hooks::Set),
    ];
    define(
        UserClass::new(hooked)
            .hook("readable", false, Body::rust(|_, _| Ok(Value::Null)))
            .hook(
                "writeOnly",
                true,
                Body::rust(|this, arguments| {
                    let value = arguments.first().cloned().unwrap_or_default();
                    this.set("backing", value)?;
                    Ok(Value::Null)
                }),
            ),
    );

    let factory = property_factory();
    let hooked = new(&hooked_class, &[]);
    let target = new(&target_class, &[]);

    let readable = factory.create(&hooked, &target, "readable")?;
    assert_eq!(PropertyReadability::Always, readable.readability);
    assert!(readable.initialized_key.is_none());

    let write_only = factory.create(&hooked, &target, "writeOnly")?;
    assert_eq!(PropertyReadability::Never, write_only.readability);
    assert!(write_only.initialized_key.is_none());
    Ok(())
}
