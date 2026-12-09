//! Port of LazyLoadingMetadataFactoryTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/Factory/LazyLoadingMetadataFactoryTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::Value;
use symfony_validator::constraint::constraints_eq;
use symfony_validator::constraints::auto_mapping::{DisableAutoMapping, EnableAutoMapping};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::traverse::Traverse;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::factory::LazyLoadingMetadataFactory;
use symfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use symfony_validator::mapping::loader::LoaderInterface;
use symfony_validator::mapping::{MetadataInterface, TraversalStrategy};
use symfony_validator::{ConstraintRef, Error};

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
