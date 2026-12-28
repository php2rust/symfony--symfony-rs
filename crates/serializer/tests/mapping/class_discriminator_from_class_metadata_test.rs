//! ClassDiscriminatorFromClassMetadataTest.php at symfony/serializer.
//! `assertSame($mapping, ...)` compares by value here: the resolver gives
//! an owned mapping.
//!
//! Upstream: symfony/serializer Tests/Mapping/ClassDiscriminatorFromClassMetadataTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::mapping::{
    ClassDiscriminatorFromClassMetadata, ClassDiscriminatorResolverInterface, ClassMetadata,
};
use php2rs_rustfony_serializer::{ClassOrObject, Result};

use crate::declared;

fn metadata_factory() -> ClassMetadataFactory {
    declared::declare();
    ClassMetadataFactory::new(Arc::new(AttributeLoader::default()))
}

fn resolver() -> ClassDiscriminatorFromClassMetadata {
    ClassDiscriminatorFromClassMetadata::new(Arc::new(metadata_factory()))
}

fn attributes(name: &str) -> String {
    declared::fixture(&format!("Attributes\\{name}"))
}

#[test]
fn testGetMappingForMappedObject() {
    let resolver = resolver();
    let mapping_of =
        |value: ClassOrObject<'_>| resolver.get_mapping_for_mapped_object(value).unwrap();

    let mapping = mapping_of(ClassOrObject::Class(&attributes("AbstractDummy"))).unwrap();
    assert_eq!("type", mapping.get_type_property());
    assert_eq!(
        Some(attributes("AbstractDummyFirstChild").as_str()),
        mapping.get_class_for_type("first")
    );

    let first_child = declared::new(&attributes("AbstractDummyFirstChild"), &[]);
    assert_eq!(
        Some(&mapping),
        mapping_of(ClassOrObject::Object(&first_child)).as_ref()
    );
    assert_eq!(
        Some(&mapping),
        mapping_of(ClassOrObject::Class(&attributes(
            "AbstractDummySecondChild"
        )))
        .as_ref()
    );

    let number_one = declared::fixture("DummyMessageNumberOne");
    let interface_mapping = mapping_of(ClassOrObject::Class(&declared::fixture(
        "DummyMessageInterface",
    )))
    .unwrap();
    assert_eq!(
        Some(number_one.as_str()),
        interface_mapping.get_class_for_type("one")
    );
    assert_eq!(
        Some(&interface_mapping),
        mapping_of(ClassOrObject::Object(&declared::new(&number_one, &[]))).as_ref()
    );
    assert_eq!(
        Some(&interface_mapping),
        mapping_of(ClassOrObject::Class(&declared::fixture(
            "DummyMessageNumberFour"
        )))
        .as_ref()
    );

    let Value::Object(std_class) = StdClass::object(PhpArray::new()) else {
        unreachable!("new \\stdClass() is an object");
    };
    assert_eq!(None, mapping_of(ClassOrObject::Object(&std_class)));
    assert_eq!(None, mapping_of(ClassOrObject::Class("ArrayObject")));
}

#[test]
fn testGetTypeForMappedObject() {
    let resolver = resolver();
    let type_of = |value: ClassOrObject<'_>| resolver.get_type_for_mapped_object(value).unwrap();

    let first_child = declared::new(&attributes("AbstractDummyFirstChild"), &[]);
    assert_eq!(
        Some("first"),
        type_of(ClassOrObject::Object(&first_child)).as_deref()
    );
    assert_eq!(
        Some("second"),
        type_of(ClassOrObject::Class(&attributes(
            "AbstractDummySecondChild"
        )))
        .as_deref()
    );
    let number_one = declared::new(&declared::fixture("DummyMessageNumberOne"), &[]);
    assert_eq!(
        Some("one"),
        type_of(ClassOrObject::Object(&number_one)).as_deref()
    );
    let Value::Object(std_class) = StdClass::object(PhpArray::new()) else {
        unreachable!("new \\stdClass() is an object");
    };
    assert_eq!(None, type_of(ClassOrObject::Object(&std_class)));
}

/// The factory that writes down the classes it was asked for.
struct RecordingFactory {
    calls: Mutex<Vec<String>>,
    decorated: ClassMetadataFactory,
}

impl ClassMetadataFactoryInterface for RecordingFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let class = match value {
            ClassOrObject::Class(class) => class.to_owned(),
            ClassOrObject::Object(object) => object.class().to_owned(),
        };
        self.calls.lock().unwrap().push(class);
        self.decorated.get_metadata_for(value)
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        self.decorated.has_metadata_for(value)
    }
}

#[test]
fn testMetadataIsReadOncePerClass() {
    let factory = Arc::new(RecordingFactory {
        calls: Mutex::new(Vec::new()),
        decorated: metadata_factory(),
    });
    let resolver = ClassDiscriminatorFromClassMetadata::new(factory.clone());
    let first_child = attributes("AbstractDummyFirstChild");
    let parent = attributes("AbstractDummy");
    let read = vec![first_child.clone(), parent.clone()];
    let object = declared::new(&first_child, &[]);
    let mapping_of =
        |value: ClassOrObject<'_>| resolver.get_mapping_for_mapped_object(value).unwrap();

    let mapping = mapping_of(ClassOrObject::Object(&object));
    assert_eq!(read, *factory.calls.lock().unwrap());

    assert_eq!(mapping, mapping_of(ClassOrObject::Object(&object)));
    assert_eq!(mapping, mapping_of(ClassOrObject::Class(&first_child)));
    assert_eq!(mapping, mapping_of(ClassOrObject::Class(&parent)));
    assert_eq!(
        Some("first"),
        resolver
            .get_type_for_mapped_object(ClassOrObject::Object(&object))
            .unwrap()
            .as_deref()
    );
    assert_eq!(read, *factory.calls.lock().unwrap());
}
