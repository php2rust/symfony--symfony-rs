//! AttributeLoaderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/AttributeLoaderTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_serializer::mapping::loader::{
    AttributeLoader, LoaderChain, LoaderChainAwareInterface, LoaderInterface,
};
use php2rs_rustfony_serializer::mapping::{
    AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata,
};
use php2rs_rustfony_serializer::{Error, Result};
use symfony_property_access::PropertyPath;

use super::context_mapping::{
    assert_loaded_contexts, assert_loaded_contexts_of, assert_name, assert_path,
};
use crate::declared;
use crate::mapping::test_class_metadata_factory::{ATTRIBUTES, create_class_metadata};
use crate::normalizer::support::expect_error;

/// `Tests\Mapping\Loader\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(&format!("Mapping\\Loader\\{name}"))
}

fn attributes(name: &str) -> String {
    format!("{ATTRIBUTES}{name}")
}

/// `setUp()`.
fn loader() -> AttributeLoader {
    declared::declare();
    AttributeLoader::default()
}

fn load(class: &str) -> ClassMetadata {
    let mut class_metadata = ClassMetadata::new(&attributes(class), None);
    loader().load_class_metadata(&mut class_metadata).unwrap();
    class_metadata
}

fn names(class_metadata: &ClassMetadata) -> Vec<&str> {
    class_metadata
        .get_attributes_metadata()
        .iter()
        .map(AttributeMetadata::get_name)
        .collect()
}

/// `assertEquals($expected, $classMetadata)`: PHPUnit compares the
/// attributes by name, in any order.
#[track_caller]
fn assert_metadata_equals(expected: &ClassMetadata, actual: &ClassMetadata) {
    assert_eq!(expected.get_name(), actual.get_name());
    assert_eq!(
        expected.get_class_discriminator_mapping(),
        actual.get_class_discriminator_mapping()
    );
    let mut expected_names = names(expected);
    let mut actual_names = names(actual);
    expected_names.sort_unstable();
    actual_names.sort_unstable();
    assert_eq!(expected_names, actual_names);
    for attribute in expected.get_attributes_metadata() {
        assert_eq!(Some(attribute), actual.attribute(attribute.get_name()));
    }
}

#[test]
fn testInterface() {
    let loader = loader();
    let _: &dyn LoaderInterface = &loader;
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() {
    let mut class_metadata = ClassMetadata::new(&attributes("GroupDummy"), None);
    assert!(loader().load_class_metadata(&mut class_metadata).unwrap());
}

#[test]
fn testLoadGroups() {
    let class_metadata = load("GroupDummy");
    assert_eq!(
        create_class_metadata(
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes",
            false,
            false
        ),
        class_metadata
    );
}

#[test]
fn testLoadDiscriminatorMap() {
    let class_metadata = load("AbstractDummy");

    let mut expected = ClassMetadata::new(
        &attributes("AbstractDummy"),
        Some(ClassDiscriminatorMapping::new(
            "type",
            vec![
                ("first".to_owned(), attributes("AbstractDummyFirstChild")),
                ("second".to_owned(), attributes("AbstractDummySecondChild")),
                ("third".to_owned(), attributes("AbstractDummyThirdChild")),
            ],
            Some("third".to_owned()),
        )),
    );
    expected.add_attribute_metadata(AttributeMetadata::new("foo"));

    assert_eq!(expected, class_metadata);
}

/// `new AttributeLoader(false, [], [$parent => $types])`; the classes are
/// the ones that the test file declares.
fn loader_with_types(parent: &str, types: &[(&str, &str)]) -> AttributeLoader {
    declared::declare();
    AttributeLoader::new(false, Vec::new())
        .with_discriminator_map_types(Some(vec![(local(parent), local_types(types))]))
}

fn local_types(types: &[(&str, &str)]) -> Vec<(String, String)> {
    types
        .iter()
        .map(|(ty, class)| ((*ty).to_owned(), local(class)))
        .collect()
}

/// What `$loader->loadClassMetadata(new ClassMetadata($class))` leaves in
/// the metadata.
fn loaded(loader: &dyn LoaderInterface, class: &str) -> ClassMetadata {
    let mut metadata = ClassMetadata::new(&local(class), None);
    assert!(loader.load_class_metadata(&mut metadata).unwrap());
    metadata
}

#[track_caller]
fn assert_mapping_error(loader: &dyn LoaderInterface, class: &str, message: &str) {
    expect_error(
        loader.load_class_metadata(&mut ClassMetadata::new(&local(class), None)),
        "MappingException",
        Some(message),
    );
}

/// The anonymous loader that sets a discriminator mapping; with
/// `fail_next`, its first call throws.
struct MappingLoader {
    mapping: ClassDiscriminatorMapping,
    fail_next: AtomicBool,
}

impl MappingLoader {
    fn new(type_property: &str, types: &[(&str, &str)]) -> Self {
        Self {
            mapping: ClassDiscriminatorMapping::new(type_property, local_types(types), None),
            fail_next: AtomicBool::new(false),
        }
    }
}

impl LoaderInterface for MappingLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool> {
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(Error::mapping("Transient failure."));
        }
        metadata.set_class_discriminator_mapping(Some(self.mapping.clone()));
        Ok(true)
    }
}

#[test]
fn testLoadDiscriminatorMapTypesFromMappedChildClasses() {
    let types = [
        ("first", "_DiscriminatorMapFirstChild"),
        ("second", "_DiscriminatorMapSecondChild"),
    ];
    let loader = loader_with_types("_DiscriminatorMapParent", &types);

    assert_eq!(
        Some(&ClassDiscriminatorMapping::new(
            "type",
            local_types(&types),
            None
        )),
        loaded(&loader, "_DiscriminatorMapParent").get_class_discriminator_mapping()
    );
}

#[test]
fn testDiscriminatorMapTypeCanBeReconciledAfterAnotherLoaderProvidesTheMap() {
    let child = ("child", "_DeferredDiscriminatorChild");
    let parent = ("parent", "_DeferredDiscriminatorParent");
    let loader = LoaderChain::new(vec![
        Arc::new(loader_with_types(parent.1, &[child])),
        Arc::new(MappingLoader::new("type", &[parent])),
    ]);

    assert_eq!(
        local_types(&[child, parent]),
        loaded(&loader, parent.1)
            .get_class_discriminator_mapping()
            .unwrap()
            .get_types_mapping()
    );
}

/// The anonymous loaders of `testLoaderChainAwareLifecycle()`.
struct EventLoader {
    events: Arc<Mutex<Vec<&'static str>>>,
    aware: bool,
}

impl EventLoader {
    fn event(&self, event: &'static str) {
        self.events.lock().unwrap().push(event);
    }
}

impl LoaderInterface for EventLoader {
    fn load_class_metadata(&self, _: &mut ClassMetadata) -> Result<bool> {
        self.event(if self.aware { "aware" } else { "ordinary" });
        Ok(self.aware)
    }

    fn as_chain_aware(&self) -> Option<&dyn LoaderChainAwareInterface> {
        self.aware.then_some(self)
    }
}

impl LoaderChainAwareInterface for EventLoader {
    fn prepare_loading(&self, _: &ClassMetadata) {
        self.event("prepare");
    }

    fn finalize_loading(&self, _: &mut ClassMetadata) -> Result<()> {
        self.event("finalize");
        Ok(())
    }
}

#[test]
fn testLoaderChainAwareLifecycle() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let loader = |aware| -> Arc<dyn LoaderInterface> {
        Arc::new(EventLoader {
            events: events.clone(),
            aware,
        })
    };

    loaded(
        &LoaderChain::new(vec![loader(true), loader(false)]),
        "_DeferredDiscriminatorParent",
    );
    assert_eq!(
        vec!["prepare", "aware", "ordinary", "finalize"],
        *events.lock().unwrap()
    );
}

#[test]
fn testDiscriminatorMapTypeSurvivesALaterLoaderReplacingTheMap() {
    let first = ("first", "_DiscriminatorMapFirstChild");
    let second = ("second", "_DiscriminatorMapSecondChild");
    let loader = LoaderChain::new(vec![
        Arc::new(loader_with_types("_DiscriminatorMapParent", &[first])),
        Arc::new(MappingLoader::new("kind", &[second])),
    ]);

    let metadata = loaded(&loader, "_DiscriminatorMapParent");
    let mapping = metadata.get_class_discriminator_mapping().unwrap();
    assert_eq!("kind", mapping.get_type_property());
    assert_eq!(local_types(&[second, first]), mapping.get_types_mapping());
}

#[test]
fn testLoadDiscriminatorMapTypeThroughChainRejectsTargetWithoutDiscriminatorMap() {
    let parent = "_DeferredDiscriminatorParent";
    let child = "_DeferredDiscriminatorChild";
    let loader = LoaderChain::new(vec![Arc::new(loader_with_types(
        parent,
        &[("child", child)],
    ))]);

    assert_mapping_error(
        &loader,
        parent,
        &format!(
            "Class \"{}\" cannot add discriminator map type \"child\" for \"{}\" because the target does not declare a discriminator map.",
            local(child),
            local(parent)
        ),
    );
}

#[test]
fn testLoadDiscriminatorMapTypeThroughChainAfterAFailedLoad() {
    let parent = "_DeferredDiscriminatorParent";
    let child = ("child", "_DeferredDiscriminatorChild");
    let failing = MappingLoader::new("type", &[]);
    failing.fail_next.store(true, Ordering::SeqCst);
    let loader = LoaderChain::new(vec![
        Arc::new(loader_with_types(parent, &[child])),
        Arc::new(failing),
    ]);

    assert_mapping_error(&loader, parent, "Transient failure.");

    assert_eq!(
        local_types(&[child]),
        loaded(&loader, parent)
            .get_class_discriminator_mapping()
            .unwrap()
            .get_types_mapping()
    );
}

#[test]
fn testLoadDiscriminatorMapTypeRejectsContributorMissingFromTheLoaderRegistry() {
    declared::declare();
    let loader =
        AttributeLoader::new(true, Vec::new()).with_discriminator_map_types(Some(Vec::new()));

    assert_mapping_error(
        &loader,
        "_DiscriminatorMapFirstChild",
        &format!(
            "Class \"{}\" cannot add discriminator map type \"first\" for \"{}\" because it is not registered with the loader.",
            local("_DiscriminatorMapFirstChild"),
            local("_DiscriminatorMapParent")
        ),
    );
}

#[test]
fn testLoadDiscriminatorMapTypeIsIgnoredWithoutALoaderRegistry() {
    loaded(&loader(), "_DiscriminatorMapFirstChild");
}

#[test]
fn testLoadDiscriminatorMapTypeForInterface() {
    let types = [("implementation", "_DiscriminatorMapImplementation")];
    let loader = loader_with_types("_DiscriminatorMapInterface", &types);

    assert_eq!(
        Some(&ClassDiscriminatorMapping::new(
            "type",
            local_types(&types),
            None
        )),
        loaded(&loader, "_DiscriminatorMapInterface").get_class_discriminator_mapping()
    );
}

#[test]
fn testMappedDiscriminatorMapTypeDoesNotLoadChildAttributeMetadata() {
    let loader = loader_with_types(
        "_DiscriminatorMapParent",
        &[(
            "with_metadata",
            "_DiscriminatorMapChildWithPropertyMetadata",
        )],
    );

    assert_eq!(
        0,
        loaded(&loader, "_DiscriminatorMapParent")
            .get_attributes_metadata()
            .len()
    );
}

#[test]
fn testLoadMultipleDiscriminatorMapTypesFromOneMappedChildClass() {
    let types = [
        ("first_alias", "_DiscriminatorMapMultipleTypesChild"),
        ("second_alias", "_DiscriminatorMapMultipleTypesChild"),
    ];
    let loader = loader_with_types("_DiscriminatorMapParent", &types);

    assert_eq!(
        Some(&ClassDiscriminatorMapping::new(
            "type",
            local_types(&types),
            None
        )),
        loaded(&loader, "_DiscriminatorMapParent").get_class_discriminator_mapping()
    );
}

#[test]
fn testLoadEmptyDiscriminatorMapWithoutMappedChildClassesThrows() {
    assert_mapping_error(
        &loader(),
        "_DiscriminatorMapParent",
        &format!(
            "Discriminator map for \"{}\" cannot be empty.",
            local("_DiscriminatorMapParent")
        ),
    );
}

#[test]
fn testLoadDiscriminatorMapRequiresContributedDefaultTypeToExist() {
    let class = "_DiscriminatorMapWithContributedDefault";
    let loader = loader_with_types(class, &[("first", "_DiscriminatorMapFirstDefaultChild")]);

    assert_mapping_error(&loader, class, "Default type \"second\"");
}

#[test]
fn testLoadDiscriminatorMapAllowsContributedDefaultTypeWithInlineMapping() {
    let class = "_DiscriminatorMapWithInlineMappingAndContributedDefault";
    let child = "_DiscriminatorMapContributedDefaultChild";
    let loader = loader_with_types(class, &[("second", child)]);

    let metadata = loaded(&loader, class);
    let mapping = metadata.get_class_discriminator_mapping().unwrap();
    assert_eq!(Some("second"), mapping.get_default_type());
    assert_eq!(
        Some(local(child).as_str()),
        mapping.get_class_for_type("second")
    );
}

#[test]
fn testChildDiscriminatorMapDoesNotReplaceTheMapItContributesTo() {
    let child = "_NestedDiscriminatorMapChild";
    let loader = loader_with_types("_DiscriminatorMapParent", &[("nested", child)]);

    let metadata = loaded(&loader, "_DiscriminatorMapParent");
    let mapping = metadata.get_class_discriminator_mapping().unwrap();
    assert_eq!("type", mapping.get_type_property());
    assert_eq!(
        Some(local(child).as_str()),
        mapping.get_class_for_type("nested")
    );
}

/// The loader that maps the type `first` of `AbstractDummy` to `$child`.
fn abstract_dummy_loader(child: &str) -> AttributeLoader {
    declared::declare();
    AttributeLoader::new(false, Vec::new()).with_discriminator_map_types(Some(vec![(
        attributes("AbstractDummy"),
        vec![("first".to_owned(), attributes(child))],
    )]))
}

#[test]
fn testLoadDiscriminatorMapTypeRejectsConflictingDuplicateTypes() {
    let loader = abstract_dummy_loader("AbstractDummySecondChild");
    let class = attributes("AbstractDummy");

    expect_error(
        loader.load_class_metadata(&mut ClassMetadata::new(&class, None)),
        "MappingException",
        Some(&format!(
            "Discriminator map type \"first\" for \"{class}\" is already mapped to \"{}\".",
            attributes("AbstractDummyFirstChild")
        )),
    );
}

#[test]
fn testLoadDiscriminatorMapTypeToleratesAContributionMatchingTheInlineMapping() {
    let loader = abstract_dummy_loader("AbstractDummyFirstChild");
    let mut class_metadata = ClassMetadata::new(&attributes("AbstractDummy"), None);

    loader.load_class_metadata(&mut class_metadata).unwrap();

    assert_eq!(
        Some(attributes("AbstractDummyFirstChild").as_str()),
        class_metadata
            .get_class_discriminator_mapping()
            .unwrap()
            .get_class_for_type("first")
    );
}

#[test]
fn testLoadDiscriminatorMapTypeRejectsClassThatIsNotASubtype() {
    let class = "_DiscriminatorMapParent";
    let unrelated = "_UnrelatedDiscriminatorMapType";
    let loader = loader_with_types(class, &[("unrelated", unrelated)]);

    assert_mapping_error(
        &loader,
        class,
        &format!(
            "Class \"{}\" cannot add discriminator map type \"unrelated\" for \"{}\" because it is not a subtype of it.",
            local(unrelated),
            local(class)
        ),
    );
}

#[test]
fn testLoadDiscriminatorMapTypeRejectsTargetWithoutDiscriminatorMap() {
    let class = "_ParentWithoutDiscriminatorMap";
    let child = "_ChildOfParentWithoutDiscriminatorMap";
    let loader = loader_with_types(class, &[("child", child)]);

    assert_mapping_error(
        &loader,
        class,
        &format!(
            "Class \"{}\" cannot add discriminator map type \"child\" for \"{}\" because the target does not declare a discriminator map.",
            local(child),
            local(class)
        ),
    );
}

#[test]
fn testLoadMaxDepth() {
    let class_metadata = load("MaxDepthDummy");
    assert_eq!(
        Some(2),
        class_metadata.attribute("foo").unwrap().get_max_depth()
    );
    assert_eq!(
        Some(3),
        class_metadata.attribute("bar").unwrap().get_max_depth()
    );
}

#[test]
fn testLoadSerializedName() {
    let class_metadata = load("SerializedNameDummy");
    assert_eq!(
        Some("baz"),
        class_metadata
            .attribute("foo")
            .unwrap()
            .get_serialized_name()
    );
    assert_eq!(
        Some("qux"),
        class_metadata
            .attribute("bar")
            .unwrap()
            .get_serialized_name()
    );
    assert_name("duxi", &class_metadata, "duux", None);
    assert_name("duxa", &class_metadata, "duux", Some("a"));
}

#[test]
fn testLoadSerializedPath() {
    let class_metadata = load("SerializedPathDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
    assert_eq!(
        Some(&PropertyPath::new("[three][four]").unwrap()),
        class_metadata
            .attribute("seven")
            .unwrap()
            .get_serialized_path()
    );
    assert_path("[five][six]", &class_metadata, "eleven", None);
    assert_path("[six][five]", &class_metadata, "eleven", Some("a"));
}

#[test]
fn testLoadSerializedPathInConstructor() {
    let class_metadata = load("SerializedPathInConstructorDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
    assert_path("[five][six]", &class_metadata, "eleven", None);
    assert_path("[six][five]", &class_metadata, "eleven", Some("a"));
}

#[test]
fn testLoadClassMetadataAndMerge() {
    let loader = loader();
    let mut class_metadata = ClassMetadata::new(&attributes("GroupDummy"), None);
    let mut parent_class_metadata = ClassMetadata::new(&attributes("GroupDummyParent"), None);

    loader
        .load_class_metadata(&mut parent_class_metadata)
        .unwrap();
    class_metadata.merge(&parent_class_metadata);

    loader.load_class_metadata(&mut class_metadata).unwrap();

    assert_metadata_equals(
        &create_class_metadata(
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes",
            true,
            false,
        ),
        &class_metadata,
    );
}

#[test]
fn testLoadIgnore() {
    let class_metadata = load("IgnoreDummy");
    assert!(class_metadata.attribute("ignored1").unwrap().is_ignored());
    assert!(class_metadata.attribute("ignored2").unwrap().is_ignored());
    assert!(class_metadata.attribute("beIgnored").unwrap().is_ignored());
}

#[test]
fn testLoadContexts() {
    assert_loaded_contexts(&loader());
}

#[test]
fn testLoadContextsPropertiesPromoted() {
    assert_loaded_contexts_of(
        &loader(),
        &attributes("ContextDummyPromotedProperties"),
        &attributes("ContextDummyParent"),
    );
}

#[test]
fn testThrowsOnContextOnInvalidMethod() {
    let mut class_metadata = ClassMetadata::new(&attributes("BadMethodContextDummy"), None);
    expect_error(
        loader().load_class_metadata(&mut class_metadata),
        "MappingException",
        Some(&format!(
            "Context on \"{}::badMethod()\" cannot be added",
            attributes("BadMethodContextDummy")
        )),
    );
}

#[test]
fn testCanHandleUnrelatedIgnoredMethods() {
    let class_metadata = load("Entity45016");
    assert_eq!(vec!["id"], names(&class_metadata));
}

#[test]
fn testIgnoreGetterWithRequiredParameterIfIgnoreAttributeIsUsed() {
    let class_metadata = load("IgnoreDummyAdditionalGetter");
    assert!(class_metadata.attribute("extraValue").is_none());
    assert!(class_metadata.attribute("extraValue2").is_some());
}

#[test]
fn testIgnoreGetterWithRequiredParameterIfIgnoreAttributeIsNotUsed() {
    let class_metadata = load("IgnoreDummyAdditionalGetterWithoutIgnoreAttributes");
    assert!(class_metadata.attribute("extraValue").is_none());
    assert!(class_metadata.attribute("extraValue2").is_some());
}

#[test]
fn testLoadGroupsOnClass() {
    let class_metadata = load("GroupClassDummy");

    assert_eq!(3, class_metadata.get_attributes_metadata().len());

    let groups = |name: &str| {
        class_metadata
            .attribute(name)
            .unwrap()
            .get_groups()
            .to_vec()
    };
    assert_eq!(vec!["a", "b"], groups("foo"));
    assert_eq!(vec!["a", "c", "d"], groups("bar"));
    assert_eq!(vec!["a"], groups("baz"));
}

#[test]
fn testLoadWithInvalidAttribute() {
    let mut class_metadata = ClassMetadata::new(&attributes("BadAttributeDummy"), None);
    expect_error(
        loader().load_class_metadata(&mut class_metadata),
        "MappingException",
        Some(
            "Could not instantiate attribute \"Symfony\\Component\\Serializer\\Attribute\\Groups\" on \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\BadAttributeDummy::myMethod()\".",
        ),
    );
}

#[test]
fn testIgnoresAccessorishGetters() {
    let class_metadata = load("AccessorishGetters");

    assert_eq!(4, class_metadata.get_attributes_metadata().len());

    for name in ["field1", "field2", "field3", "field4"] {
        assert!(class_metadata.attribute(name).is_some(), "{name}");
    }
    assert!(class_metadata.attribute("h").is_none());
}

#[test]
fn testGetMappedClasses() {
    let mapped_classes = vec![
        (
            "App\\Entity\\User".to_owned(),
            vec!["App\\Entity\\User".to_owned()],
        ),
        (
            "App\\Entity\\Product".to_owned(),
            vec!["App\\Entity\\Product".to_owned()],
        ),
    ];
    let loader = AttributeLoader::new(false, mapped_classes);

    assert_eq!(
        vec!["App\\Entity\\User", "App\\Entity\\Product"],
        loader.get_mapped_classes()
    );
}

#[test]
fn testGetMappedClassesIncludesDiscriminatorMapTargets() {
    let loader = loader_with_types(
        "_DiscriminatorMapParent",
        &[("first", "_DiscriminatorMapFirstChild")],
    );

    assert_eq!(
        vec![local("_DiscriminatorMapParent")],
        loader.get_mapped_classes()
    );
}

#[test]
fn testLoadClassMetadataReturnsFalseForUnmappedClass() {
    let loader = AttributeLoader::new(
        false,
        vec![(
            "App\\Entity\\User".to_owned(),
            vec!["App\\Entity\\User".to_owned()],
        )],
    );
    let mut class_metadata = ClassMetadata::new("App\\Entity\\Product", None);

    assert!(!loader.load_class_metadata(&mut class_metadata).unwrap());
}

#[test]
fn testLoadClassMetadataForMappedClassWithAttributes() {
    declared::declare();
    let group_dummy = attributes("GroupDummy");
    let loader = AttributeLoader::new(
        false,
        vec![(group_dummy.clone(), vec![group_dummy.clone()])],
    );
    let mut class_metadata = ClassMetadata::new(&group_dummy, None);

    assert!(loader.load_class_metadata(&mut class_metadata).unwrap());
    assert_ne!(0, class_metadata.get_attributes_metadata().len());
}

/// `new AttributeLoader(false, [$targetClass => [$sourceClass]])` and
/// the metadata it loads for `$targetClass`.
fn load_mapped(target_class: &str, source_class: &str) -> ClassMetadata {
    declared::declare();
    let loader = AttributeLoader::new(
        false,
        vec![(target_class.to_owned(), vec![source_class.to_owned()])],
    );
    let mut class_metadata = ClassMetadata::new(target_class, None);

    assert!(loader.load_class_metadata(&mut class_metadata).unwrap());
    class_metadata
}

#[test]
fn testLoadClassMetadataFromExplicitAttributeMappings() {
    let class_metadata = load_mapped(&local("_AttrMap_Target"), &local("_AttrMap_Source"));
    assert!(
        class_metadata
            .attribute("name")
            .unwrap()
            .get_groups()
            .contains(&"default".to_owned())
    );
}

#[test]
fn testLoadClassMetadataWithClassLevelAttributes() {
    let class_metadata = load_mapped(
        &local("_AttrMap_Target"),
        &local("_AttrMap_ClassLevelSource"),
    );

    // Check that property attributes are added to the target
    assert!(
        class_metadata
            .attribute("name")
            .unwrap()
            .get_groups()
            .contains(&"default".to_owned())
    );
}

#[test]
fn testLoadClassMetadataMergesTargetOwnAttributes() {
    let class_metadata = load_mapped(
        &local("_AttrMap_TargetWithOwnAttributes"),
        &local("_AttrMap_ExtensionForTargetWithOwnAttributes"),
    );

    let attribute_metadata = class_metadata.attribute("value").unwrap();
    assert_eq!(
        ["own".to_owned()],
        attribute_metadata.get_groups(),
        "The target class' own attributes are dropped."
    );
    assert_eq!(
        Some("extended_value"),
        attribute_metadata.get_serialized_name(),
        "The extension class attributes are dropped."
    );
}

#[test]
fn testLoadContextsOnClass() {
    let class_metadata = load("ContextClassDummy");
    let attribute = |name: &str| class_metadata.attribute(name).unwrap();

    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "value_for_group_a"],
            "b" => php_array!["bar" => "value_for_group_b"],
        ],
        attribute("foo").get_normalization_contexts()
    );
    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "value_for_group_a"],
        ],
        attribute("foo").get_denormalization_contexts()
    );

    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "property_value_for_group_a"],
            "b" => php_array!["bar" => "value_for_group_b"],
        ],
        attribute("bar").get_normalization_contexts()
    );
    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "property_value_for_group_a"],
        ],
        attribute("bar").get_denormalization_contexts()
    );
}

/// The anonymous loader that runs the chain again for the metadata of
/// `nested` while the chain loads a class. Upstream's loader holds the
/// chain; the chain is given to it after it is made.
#[derive(Default)]
struct NestingLoader {
    chain: std::sync::OnceLock<std::sync::Weak<LoaderChain>>,
    /// The class that starts a nested load, and the class it loads.
    nested: Option<(String, String)>,
    nested_metadata: Mutex<Option<ClassMetadata>>,
}

impl LoaderInterface for NestingLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool> {
        let Some((class, nested)) = &self.nested else {
            return Ok(false);
        };
        let mut started = self.nested_metadata.lock().unwrap();
        if metadata.get_name() == class && started.is_none() {
            *started = Some(ClassMetadata::new(nested, None));
            drop(started);
            let mut nested = ClassMetadata::new(nested, None);
            let chain = self.chain.get().unwrap().upgrade().unwrap();
            chain.load_class_metadata(&mut nested)?;
            *self.nested_metadata.lock().unwrap() = Some(nested);
        }
        Ok(false)
    }
}

/// A loader of the chain by reference.
struct Shared<L>(Arc<L>);

impl<L: LoaderInterface> LoaderInterface for Shared<L> {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool> {
        self.0.load_class_metadata(metadata)
    }
}

fn nesting_loader(class: &str, nested: &str) -> Arc<NestingLoader> {
    Arc::new(NestingLoader {
        nested: Some((local(class), local(nested))),
        ..NestingLoader::default()
    })
}

#[test]
fn testLoadDiscriminatorMapTypeThroughChainWithANestedLoadOfTheSameClass() {
    let parent = "_DiscriminatorMapParent";
    let types = [("first", "_DiscriminatorMapFirstChild")];
    let nesting_loader = nesting_loader(parent, parent);
    let chain = Arc::new(LoaderChain::new(vec![
        Arc::new(loader_with_types(parent, &types)),
        Arc::new(Shared(nesting_loader.clone())),
    ]));
    nesting_loader.chain.set(Arc::downgrade(&chain)).unwrap();

    let metadata = loaded(&*chain, parent);

    let nested_metadata = nesting_loader.nested_metadata.lock().unwrap();
    for metadata in [nested_metadata.as_ref().unwrap(), &metadata] {
        assert_eq!(
            local_types(&types),
            metadata
                .get_class_discriminator_mapping()
                .unwrap()
                .get_types_mapping()
        );
    }
}

/// The anonymous loader that gives `_DeferredDiscriminatorParent` an empty
/// map.
struct EmptyMapLoader;

impl LoaderInterface for EmptyMapLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool> {
        if metadata.get_name() == local("_DeferredDiscriminatorParent") {
            metadata.set_class_discriminator_mapping(Some(ClassDiscriminatorMapping::new(
                "type",
                Vec::new(),
                None,
            )));
        }
        Ok(true)
    }
}

#[test]
fn testLoadDiscriminatorMapTypeThroughChainWithANestedLoadOfAnotherClass() {
    let parent = "_DeferredDiscriminatorParent";
    let types = [("child", "_DeferredDiscriminatorChild")];
    let nesting_loader = nesting_loader(parent, "_DiscriminatorMapFirstChild");
    let chain = Arc::new(LoaderChain::new(vec![
        Arc::new(Shared(nesting_loader.clone())),
        Arc::new(loader_with_types(parent, &types)),
        Arc::new(EmptyMapLoader),
    ]));
    nesting_loader.chain.set(Arc::downgrade(&chain)).unwrap();

    assert_eq!(
        local_types(&types),
        loaded(&*chain, parent)
            .get_class_discriminator_mapping()
            .unwrap()
            .get_types_mapping()
    );
}
