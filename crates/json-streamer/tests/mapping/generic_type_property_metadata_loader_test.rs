//! Port of symfony/json-streamer Tests/Mapping/GenericTypePropertyMetadataLoaderTest.php.
//!
//! `testReplaceGenericsInListShape` passes upstream's fourth argument
//! (`true`) to `new ArrayShapeType()`, which type-info v8.1.10 does not
//! take (PHP drops it): the shapes are built without it.
//!
//! Upstream: symfony/json-streamer Tests/Mapping/GenericTypePropertyMetadataLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use php2rs_rustfony_json_streamer::Result;
use php2rs_rustfony_json_streamer::mapping::{
    Context, GenericTypePropertyMetadataLoader, Metadata, PropertyMetadataLoader,
    PropertyMetadataLoaderInterface,
};
use symfony_type_info::ty::ArrayShapeType;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{ShapeItem, Type};

use super::{context, metadata, no_options, property, type_resolver};
use crate::declared::{declare, model};

/// `self::propertyMetadataLoader($propertiesMetadata)`: the anonymous
/// loader that gives the same metadata for any class.
struct FixedLoader(Metadata);

impl PropertyMetadataLoaderInterface for FixedLoader {
    fn load(&self, _class_name: &str, _options: &PhpArray, _context: &Context) -> Result<Metadata> {
        Ok(self.0.clone())
    }
}

fn type_context_factory() -> Arc<TypeContextFactory> {
    Arc::new(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ))
}

fn loader(
    decorated: Arc<dyn PropertyMetadataLoaderInterface>,
) -> GenericTypePropertyMetadataLoader {
    declare();
    GenericTypePropertyMetadataLoader::new(decorated, type_context_factory())
}

fn fixed(metadata: Metadata) -> GenericTypePropertyMetadataLoader {
    loader(Arc::new(FixedLoader(metadata)))
}

fn t() -> Type {
    Type::template("T", None)
}

fn generic(class: &str, variables: Vec<Type>) -> Type {
    Type::generic(Type::object_of(class), variables).unwrap()
}

fn with_generics() -> String {
    model("DummyWithGenerics")
}

fn load(loader: &GenericTypePropertyMetadataLoader, class: &str, original: Type) -> Metadata {
    loader
        .load(class, &no_options(), &context(original))
        .unwrap()
}

#[test]
fn testReplaceGenericsInObjectShape() {
    let shape = |item: Type| {
        Type::object_shape(vec![
            (Key::from("item"), ShapeItem::new(item, false)),
            (Key::from("total"), ShapeItem::new(Type::int(), true)),
        ])
    };
    let loader = fixed(metadata(vec![("foo", property("foo", shape(t())))]));
    let class = with_generics();
    assert_eq!(
        metadata(vec![("foo", property("foo", shape(Type::bool())))]),
        load(&loader, &class, generic(&class, vec![Type::bool()]))
    );
}

#[test]
fn testReplaceGenerics() {
    let loader = fixed(metadata(vec![("foo", property("foo", t()))]));
    let class = with_generics();
    let expected = metadata(vec![("foo", property("foo", Type::int()))]);

    assert_eq!(
        expected,
        load(&loader, &class, generic(&class, vec![Type::int()]))
    );
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            generic("stdClass", vec![generic(&class, vec![Type::int()])])
        )
    );
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            Type::list(Some(generic(&class, vec![Type::int()]))).unwrap()
        )
    );
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            Type::union(vec![Type::string(), generic(&class, vec![Type::int()])]).unwrap()
        )
    );
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            Type::intersection(vec![
                Type::object_of("stdClass"),
                generic(&class, vec![Type::int()])
            ])
            .unwrap()
        )
    );
    assert_eq!(
        metadata(vec![(
            "foo",
            property("foo", generic(&class, vec![Type::int()]))
        )]),
        load(
            &loader,
            &class,
            generic(&class, vec![generic(&class, vec![Type::int()])])
        )
    );
}

#[test]
fn testReplaceGenericsInArrayShape() {
    let shape = |item: Type| {
        Type::array_shape(
            vec![
                (
                    Key::from("items"),
                    ShapeItem::new(Type::list(Some(item.clone())).unwrap(), false),
                ),
                (Key::from("total"), ShapeItem::new(Type::int(), true)),
            ],
            false,
            Some(Type::string()),
            Some(item),
        )
        .unwrap()
    };
    let loader = fixed(metadata(vec![("foo", property("foo", shape(t())))]));
    let class = with_generics();
    assert_eq!(
        metadata(vec![("foo", property("foo", shape(Type::bool())))]),
        load(&loader, &class, generic(&class, vec![Type::bool()]))
    );
}

#[test]
fn testReplaceGenericsInListShape() {
    let shape = |item: Type| {
        Type::ArrayShape(
            ArrayShapeType::new(
                vec![(Key::Int(0), ShapeItem::new(item.clone(), false))],
                Some(Type::int()),
                Some(item),
            )
            .unwrap(),
        )
    };
    let loader = fixed(metadata(vec![("foo", property("foo", shape(t())))]));
    let class = with_generics();
    assert_eq!(
        metadata(vec![("foo", property("foo", shape(Type::bool())))]),
        load(&loader, &class, generic(&class, vec![Type::bool()]))
    );
}

#[test]
fn testReplaceGenericsWithMixedInUnion() {
    let loader = fixed(metadata(vec![
        (
            "nullable",
            property("nullable", Type::nullable(t()).unwrap()),
        ),
        (
            "union",
            property("union", Type::union(vec![t(), Type::string()]).unwrap()),
        ),
    ]));
    let class = with_generics();
    assert_eq!(
        metadata(vec![
            ("nullable", property("nullable", Type::mixed())),
            ("union", property("union", Type::mixed())),
        ]),
        load(&loader, &class, generic(&class, vec![Type::mixed()]))
    );
}

#[test]
fn testReplaceGenericsWithTheSameTypeInUnion() {
    let loader = fixed(metadata(vec![
        (
            "union",
            property("union", Type::union(vec![t(), Type::int()]).unwrap()),
        ),
        (
            "nullableUnion",
            property(
                "nullableUnion",
                Type::union(vec![t(), Type::int(), Type::null()]).unwrap(),
            ),
        ),
    ]));
    let class = with_generics();
    let nullable_int = Type::nullable(Type::int()).unwrap();
    assert_eq!(
        metadata(vec![
            ("union", property("union", Type::int())),
            (
                "nullableUnion",
                property("nullableUnion", nullable_int.clone())
            ),
        ]),
        load(&loader, &class, generic(&class, vec![Type::int()]))
    );
    assert_eq!(
        metadata(vec![
            ("union", property("union", nullable_int.clone())),
            (
                "nullableUnion",
                property("nullableUnion", nullable_int.clone())
            ),
        ]),
        load(&loader, &class, generic(&class, vec![nullable_int]))
    );
}

fn dummies() -> Type {
    Type::list(Some(Type::object_of(&model("ClassicDummy")))).unwrap()
}

#[test]
fn testReplaceGenericsOfParentClasses() {
    let loader = loader(Arc::new(PropertyMetadataLoader::new(type_resolver())));
    let classic = Type::object_of(&model("ClassicDummy"));
    let expected = metadata(vec![
        ("extra", property("extra", Type::int())),
        ("dummies", property("dummies", dummies())),
    ]);

    let class = model("DummyWithInheritedGenerics");
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            generic(&class, vec![Type::int(), classic.clone()])
        )
    );

    let class = model("DummyWithDeeplyInheritedGenerics");
    assert_eq!(
        expected,
        load(&loader, &class, generic(&class, vec![classic.clone()]))
    );

    let class = model("DummyWithUndeclaredInheritedGenerics");
    assert_eq!(
        metadata(vec![("dummies", property("dummies", dummies()))]),
        load(&loader, &class, generic(&class, vec![classic]))
    );
}

#[test]
fn testReplaceGenericsOfParentClassesOfNonGenericClass() {
    let loader = loader(Arc::new(PropertyMetadataLoader::new(type_resolver())));
    let class = model("DummyWithConcreteInheritedGenerics");
    let expected = metadata(vec![
        ("extra", property("extra", Type::int())),
        ("dummies", property("dummies", dummies())),
    ]);
    assert_eq!(expected, load(&loader, &class, Type::object_of(&class)));
    assert_eq!(
        expected,
        load(
            &loader,
            &class,
            Type::list(Some(Type::object_of(&class))).unwrap()
        )
    );
}
