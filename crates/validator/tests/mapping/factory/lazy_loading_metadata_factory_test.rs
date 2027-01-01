//! Port of LazyLoadingMetadataFactoryTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/Factory/LazyLoadingMetadataFactoryTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_validator::constraint::constraints_eq;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::auto_mapping::{DisableAutoMapping, EnableAutoMapping};
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::traverse::Traverse;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::factory::{
    LazyLoadingMetadataFactory, MetadataCache, MetadataFactoryInterface,
};
use php2rs_rustfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use php2rs_rustfony_validator::mapping::loader::attribute_loader::AttributeLoader;
use php2rs_rustfony_validator::mapping::loader::{
    LoaderInterface, StaticMethodLoader, static_method_loader,
};
use php2rs_rustfony_validator::mapping::{MetadataInterface, TraversalStrategy};
use php2rs_rustfony_validator::{ConstraintRef, Error};
use psr_cache::CacheItemPoolInterface;
use symfony_cache::ArrayAdapter;

use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::ConstraintA;

fn class_name() -> String {
    fixture("NestedAttribute\\Entity")
}

fn parent_class() -> String {
    fixture("NestedAttribute\\EntityParent")
}

/// `new ConstraintA(groups: $groups)`.
fn a_in(groups: &[&str]) -> ConstraintRef {
    shared(ConstraintA::new(
        Value::Null,
        Value::Null,
        Some(groups.iter().map(|g| (*g).to_owned()).collect()),
    ))
}

fn not_blank() -> ConstraintRef {
    shared(NotBlank::new(NotBlankOptions::default()))
}

/// A loader from a closure (PHP's anonymous loader classes).
struct FnLoader<F>(F);

impl<F> LoaderInterface for FnLoader<F>
where
    F: Fn(&mut ClassMetadata) -> Result<bool, Error> + Send + Sync,
{
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        (self.0)(metadata)
    }
}

/// `TestLoader`.
fn test_loader() -> Arc<dyn LoaderInterface> {
    Arc::new(FnLoader(|metadata: &mut ClassMetadata| {
        metadata.add_constraint(shared(ConstraintA::new(Value::Null, Value::Null, None)))?;
        Ok(true)
    }))
}

fn factory(loader: Arc<dyn LoaderInterface>) -> LazyLoadingMetadataFactory {
    declare_fixtures();
    LazyLoadingMetadataFactory::new(Some(loader))
}

#[test]
fn testLoadClassMetadataWithInterface() -> TestResult {
    let factory = factory(test_loader());
    let metadata = factory.class_metadata(&parent_class())?;

    let constraints = [
        a_in(&["Default", "EntityParent"]),
        a_in(&["Default", "EntityInterfaceA", "EntityParent"]),
    ];

    assert!(constraints_eq(&constraints, &metadata.get_constraints()));
    Ok(())
}

#[test]
fn testMergeParentConstraints() -> TestResult {
    let factory = factory(test_loader());
    let metadata = factory.class_metadata(&class_name())?;

    let constraints = [
        a_in(&["Default", "Entity"]),
        a_in(&["Default", "EntityParent", "Entity"]),
        a_in(&["Default", "EntityInterfaceA", "EntityParent", "Entity"]),
        a_in(&["Default", "EntityInterfaceB", "Entity"]),
        a_in(&["Default", "EntityParentInterface", "Entity"]),
    ];

    assert!(constraints_eq(&constraints, &metadata.get_constraints()));
    Ok(())
}

#[test]
fn testMergeParentTraversalStrategy() -> TestResult {
    let parent = parent_class();
    let loader = FnLoader(move |metadata: &mut ClassMetadata| {
        if metadata.get_class_name() == parent {
            metadata.add_constraint(shared(Traverse::new(Some(false))))?;
        }
        Ok(true)
    });

    let factory = factory(Arc::new(loader));
    let metadata = factory.class_metadata(&class_name())?;

    assert_eq!(metadata.get_traversal_strategy(), TraversalStrategy::NONE);
    Ok(())
}

#[test]
fn testLoadersSeeAutoMappingStrategyOfParentProperties() -> TestResult {
    let strategy = Arc::new(Mutex::new(AutoMappingStrategy::None));
    let seen = strategy.clone();
    let parent = parent_class();
    let loader = FnLoader(move |metadata: &mut ClassMetadata| {
        if metadata.get_class_name() == parent {
            metadata.add_property_constraint("firstName", shared(DisableAutoMapping::default()))?;
            return Ok(true);
        }
        for property_metadata in metadata.get_property_metadata("firstName") {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) =
                property_metadata.get_auto_mapping_strategy();
        }
        Ok(true)
    });

    let factory = factory(Arc::new(loader));
    factory.class_metadata(&class_name())?;

    assert_eq!(
        *strategy.lock().unwrap_or_else(PoisonError::into_inner),
        AutoMappingStrategy::Disabled
    );
    Ok(())
}

#[test]
fn testInheritedAutoMappingStrategiesKeepTheOrderOfProperties() -> TestResult {
    let parent = parent_class();
    let child = class_name();
    let loader = FnLoader(move |metadata: &mut ClassMetadata| {
        if metadata.get_class_name() == parent {
            metadata.add_property_constraint("firstName", shared(DisableAutoMapping::default()))?;
            metadata.add_property_constraint("firstName", not_blank())?;
        } else if metadata.get_class_name() == child {
            metadata.add_property_constraint("lastName", not_blank())?;
            metadata.add_property_constraint("reference", not_blank())?;
        }
        Ok(true)
    });

    let factory = factory(Arc::new(loader));
    let metadata = factory.class_metadata(&class_name())?;
    let metadata = metadata.read();

    assert_eq!(
        metadata.get_constrained_properties(),
        ["lastName", "reference", "firstName"]
    );

    let first_name_metadata = metadata.get_property_metadata("firstName");
    assert_eq!(first_name_metadata.len(), 1);
    assert_eq!(first_name_metadata[0].get_class_name(), parent_class());
    assert_eq!(
        first_name_metadata[0].get_auto_mapping_strategy(),
        AutoMappingStrategy::Disabled
    );
    Ok(())
}

#[test]
fn testInheritedAutoMappingStrategiesAreKeptWhenLoadersMapTheProperty() -> TestResult {
    let parent = parent_class();
    let loader = FnLoader(move |metadata: &mut ClassMetadata| {
        if metadata.get_class_name() == parent {
            metadata.add_property_constraint("firstName", shared(EnableAutoMapping::default()))?;
            return Ok(true);
        }
        let enabled = metadata
            .get_property_metadata("firstName")
            .iter()
            .filter(|p| p.get_auto_mapping_strategy() == AutoMappingStrategy::Enabled)
            .count();
        for _ in 0..enabled {
            metadata.add_property_constraint("firstName", not_blank())?;
        }
        Ok(true)
    });

    let factory = factory(Arc::new(loader));
    let metadata = factory.class_metadata(&class_name())?;
    let metadata = metadata.read();

    let first_name_metadata = metadata.get_property_metadata("firstName");
    assert_eq!(first_name_metadata.len(), 2);
    assert_eq!(first_name_metadata[0].get_class_name(), class_name());
    assert_eq!(first_name_metadata[0].get_constraints().len(), 1);
    assert_eq!(
        first_name_metadata[0].get_auto_mapping_strategy(),
        AutoMappingStrategy::Enabled
    );
    Ok(())
}

#[test]
fn testMultipathInterfaceConstraint() -> TestResult {
    let interface = fixture("PropertyGetterInterface");
    let loader = FnLoader(move |metadata: &mut ClassMetadata| {
        if metadata.get_class_name() == interface {
            metadata.add_getter_constraint("property", not_blank())?;
        }
        Ok(true)
    });
    let factory = factory(Arc::new(loader));
    let metadata = factory.class_metadata(&fixture("PropertyGetter"))?;
    let constraints = metadata.read().get_property_metadata("property").len();

    assert_eq!(constraints, 1);
    Ok(())
}

/// A pool that counts its `getItem()` calls (PHPUnit's
/// `expects($this->never())->method('getItem')`), over an `ArrayAdapter`.
#[derive(Default)]
struct CountingPool {
    pool: ArrayAdapter,
    get_item_calls: AtomicUsize,
}

impl CacheItemPoolInterface for CountingPool {
    type Item = <ArrayAdapter as CacheItemPoolInterface>::Item;

    fn get_item(&self, key: &[u8]) -> Result<Self::Item, psr_cache::Throwable> {
        self.get_item_calls.fetch_add(1, Ordering::SeqCst);
        self.pool.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<Self::Item>, psr_cache::Throwable> {
        self.pool.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        self.pool.has_item(key)
    }

    fn clear(&self) -> bool {
        self.pool.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        self.pool.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, psr_cache::Throwable> {
        self.pool.delete_items(keys)
    }

    fn save(&self, item: &Self::Item) -> bool {
        self.pool.save(item)
    }

    fn save_deferred(&self, item: &Self::Item) -> bool {
        self.pool.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

#[test]
fn testCachedMetadata() -> TestResult {
    declare_fixtures();
    let cache: Arc<dyn MetadataCache> = Arc::new(ArrayAdapter::new());
    let factory = LazyLoadingMetadataFactory::with_cache(Some(test_loader()), Some(cache.clone()));

    let expected_constraints = [
        a_in(&["Default", "EntityParent"]),
        a_in(&["Default", "EntityInterfaceA", "EntityParent"]),
    ];

    let metadata = factory.class_metadata(&parent_class())?;

    assert_eq!(metadata.read().get_class_name(), parent_class());
    assert!(constraints_eq(
        &expected_constraints,
        &metadata.get_constraints()
    ));

    // $loader->expects($this->never())->method('loadClassMetadata')
    let loader = Arc::new(FnLoader(|_: &mut ClassMetadata| -> Result<bool, Error> {
        panic!("loadClassMetadata() must not be called")
    }));
    let factory = LazyLoadingMetadataFactory::with_cache(Some(loader), Some(cache));

    let metadata = factory.class_metadata(&parent_class())?;

    assert_eq!(metadata.read().get_class_name(), parent_class());
    assert!(constraints_eq(
        &expected_constraints,
        &metadata.get_constraints()
    ));
    Ok(())
}

#[test]
fn testNonClassNameStringValues() {
    declare_fixtures();
    let tested_value = Value::from("error@example.com");
    let cache = Arc::new(CountingPool::default());

    let factory = LazyLoadingMetadataFactory::with_cache(
        Some(Arc::new(StaticMethodLoader::default())),
        Some(cache.clone()),
    );

    let result = factory.get_metadata_for(&tested_value);
    assert!(matches!(result, Err(e) if e.class == Class::NoSuchMetadata));
    assert_eq!(cache.get_item_calls.load(Ordering::SeqCst), 0);
}

/// As `SendEmailMessage` of the Mailer on a bus that validates its
/// messages: the attribute loader reads a class that only its object
/// declares.
#[test]
fn the_attribute_loader_accepts_the_class_of_an_object() -> TestResult {
    #[derive(Debug)]
    struct Message;

    impl PhpObject for Message {
        fn class(&self) -> &'static str {
            "App\\MessageOfAnObject"
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }
    }

    let loader: Arc<dyn LoaderInterface> = Arc::new(AttributeLoader::new(true, Vec::new()));
    let factory = LazyLoadingMetadataFactory::new(Some(loader));
    let metadata = factory.get_class_metadata_for(&Value::new_object(Message))?;

    assert_eq!(0, metadata.read().get_constraints().len());
    Ok(())
}

/// The class of an object exists, also when the class table does not know
/// it (an uploaded file in a form's data).
#[test]
fn the_class_of_an_object_exists() -> TestResult {
    #[derive(Debug)]
    struct Undeclared;

    impl PhpObject for Undeclared {
        fn class(&self) -> &'static str {
            "App\\Undeclared"
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }
    }

    let factory = LazyLoadingMetadataFactory::new(None);
    let object = Value::new_object(Undeclared);

    assert!(factory.has_metadata_for(&object));
    assert_eq!(
        "App\\Undeclared",
        factory
            .get_class_metadata_for(&object)?
            .read()
            .get_class_name()
    );
    Ok(())
}

#[test]
fn testMetadataCacheWithRuntimeConstraint() -> TestResult {
    declare_fixtures();
    let cache: Arc<dyn MetadataCache> = Arc::new(ArrayAdapter::new());
    let factory = LazyLoadingMetadataFactory::with_cache(Some(test_loader()), Some(cache));

    let metadata = factory.class_metadata(&parent_class())?;
    metadata.write().add_constraint(shared(Callback::new(
        CallbackTarget::closure(|_, _, _| Ok(())),
        Common::default(),
    )))?;

    assert_eq!(metadata.get_constraints().len(), 3);

    let metadata = factory.class_metadata(&class_name())?;

    assert_eq!(metadata.get_constraints().len(), 6);
    Ok(())
}

/// The `loadValidatorMetadata()` of `EntityStaticVehicle`, `EntityStaticCar`
/// and `EntityStaticCarTurbo`: `addPropertyConstraint('wheels', new
/// Length(max: 99))` each.
fn register_static_cars() {
    for class in [
        "EntityStaticVehicle",
        "EntityStaticCar",
        "EntityStaticCarTurbo",
    ] {
        static_method_loader::register(&fixture(class), "loadValidatorMetadata", |metadata| {
            metadata.add_property_constraint(
                "wheels",
                shared(Length::new(LengthOptions {
                    max: Some(99),
                    ..LengthOptions::default()
                })?),
            )?;
            Ok(())
        });
    }
}

#[test]
fn testGroupsFromParent() -> TestResult {
    declare_fixtures();
    register_static_cars();
    let reader = Arc::new(StaticMethodLoader::default());
    let factory = LazyLoadingMetadataFactory::new(Some(reader));
    let metadata = factory.class_metadata(&fixture("EntityStaticCarTurbo"))?;
    let mut groups: Vec<String> = Vec::new();

    for property_metadata in metadata.read().get_property_metadata("wheels") {
        let constraints = property_metadata.get_constraints();
        // array_replace($groups, $constraints[0]->groups)
        for (i, group) in constraints[0].groups().into_iter().enumerate() {
            match groups.get_mut(i) {
                Some(slot) => *slot = group,
                None => groups.push(group),
            }
        }
    }

    assert_eq!(groups.len(), 4);
    assert!(groups.iter().any(|g| g == "Default"));
    assert!(groups.iter().any(|g| g == "EntityStaticCarTurbo"));
    assert!(groups.iter().any(|g| g == "EntityStaticCar"));
    assert!(groups.iter().any(|g| g == "EntityStaticVehicle"));
    Ok(())
}
