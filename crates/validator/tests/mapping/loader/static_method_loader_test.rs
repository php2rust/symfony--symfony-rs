//! Port of StaticMethodLoaderTest.php and its fixture classes
//! (AbstractStaticMethodLoader.php too): the classes are declared in the
//! class table, and their static methods registered.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/StaticMethodLoaderTest.php Tests/Mapping/Loader/AbstractStaticMethodLoader.php

use std::sync::{Arc, Mutex, Once, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, ParameterInfo,
};
use php2rs_rustfony_validator::mapping::MetadataInterface;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{
    LoaderInterface, StaticMethodLoader, static_method_loader,
};
use symfony_type_info::class_table::{self, ClassKind};

use crate::common::{TestResult, shared};
use crate::fixtures::ConstraintA;

const NS: &str = "Symfony\\Component\\Validator\\Tests\\Mapping\\Loader\\";

fn class(name: &str) -> String {
    format!("{NS}{name}")
}

/// `StaticLoaderEntity::$invokedWith`: the class name and constraints of
/// the metadata it was called with.
static INVOKED_WITH: Mutex<Option<String>> = Mutex::new(None);

/// `public static function loadMetadata(ClassMetadata $metadata)` declared
/// in `class`.
fn load_metadata(class: &str) -> MethodInfo {
    MethodInfo {
        class: class.to_owned(),
        binding: Binding::Static,
        ..MethodInfo::new("loadMetadata").parameter(
            ParameterInfo::new("metadata")
                .typed("Symfony\\Component\\Validator\\Mapping\\ClassMetadata"),
        )
    }
}

static DECLARED: Once = Once::new();

fn declare() {
    DECLARED.call_once(|| {
        let interface = class("StaticLoaderInterface");
        let mut info = ClassInfo::new(&interface);
        info.methods.push(load_metadata(&interface));
        class_table::declare(info, ClassKind::Interface);
        static_method_loader::register_abstract(&interface, "loadMetadata");

        let abstract_loader = class("AbstractStaticLoader");
        let mut info = ClassInfo::new(&abstract_loader);
        info.methods.push(load_metadata(&abstract_loader));
        class_table::declare(info, ClassKind::Class);
        static_method_loader::register(&abstract_loader, "loadMetadata", |metadata| {
            metadata.add_constraint(shared(ConstraintA::new(Value::Null, Value::Null, None)))?;
            Ok(())
        });

        let entity = class("StaticLoaderEntity");
        let mut info = ClassInfo::new(&entity);
        info.methods.push(load_metadata(&entity));
        class_table::declare(info, ClassKind::Class);
        static_method_loader::register(&entity, "loadMetadata", |metadata| {
            *INVOKED_WITH.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(format!("{metadata:?}"));
            Ok(())
        });

        let base = class("BaseStaticLoaderDocument");
        let mut info = ClassInfo::new(&base);
        info.methods.push(load_metadata(&base));
        class_table::declare(info.clone(), ClassKind::Class);
        static_method_loader::register(&base, "loadMetadata", |metadata| {
            metadata.add_constraint(shared(ConstraintA::new(Value::Null, Value::Null, None)))?;
            Ok(())
        });

        let document = class("StaticLoaderDocument");
        let mut doc_info = ClassInfo::new(&document);
        doc_info.parents.push(base.clone());
        doc_info.methods.push(load_metadata(&base));
        class_table::declare(doc_info, ClassKind::Class);

        let abstract_method = class("AbstractStaticMethodLoader");
        let mut info = ClassInfo::new(&abstract_method);
        info.methods.push(load_metadata(&abstract_method));
        class_table::declare_with_source(
            info,
            ClassKind::Class,
            class_table::ClassSource {
                is_abstract: true,
                ..class_table::ClassSource::default()
            },
        );
        static_method_loader::register_abstract(&abstract_method, "loadMetadata");
    });
}

fn loader() -> Arc<StaticMethodLoader> {
    declare();
    Arc::new(StaticMethodLoader::new("loadMetadata"))
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("StaticLoaderEntity"));

    assert!(loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataReturnsFalseIfNotSuccessful() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new("\\stdClass");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadata() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("StaticLoaderEntity"));

    loader.load_class_metadata(&mut metadata)?;

    let invoked_with = INVOKED_WITH
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(invoked_with, Some(format!("{metadata:?}")));
    Ok(())
}

#[test]
fn testLoadClassMetadataDoesNotRepeatLoadWithParentClasses() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("StaticLoaderDocument"));
    loader.load_class_metadata(&mut metadata)?;
    assert_eq!(metadata.get_constraints().len(), 0);

    let loader = StaticMethodLoader::new("loadMetadata");
    let mut metadata = ClassMetadata::new(&class("BaseStaticLoaderDocument"));
    loader.load_class_metadata(&mut metadata)?;
    assert_eq!(metadata.get_constraints().len(), 1);
    Ok(())
}

#[test]
fn testLoadClassMetadataIgnoresInterfaces() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("StaticLoaderInterface"));

    loader.load_class_metadata(&mut metadata)?;

    assert_eq!(metadata.get_constraints().len(), 0);
    Ok(())
}

#[test]
fn testLoadClassMetadataInAbstractClasses() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("AbstractStaticLoader"));

    loader.load_class_metadata(&mut metadata)?;

    assert_eq!(metadata.get_constraints().len(), 1);
    Ok(())
}

#[test]
fn testLoadClassMetadataIgnoresAbstractMethods() -> TestResult {
    let loader = loader();
    let mut metadata = ClassMetadata::new(&class("AbstractStaticMethodLoader"));

    loader.load_class_metadata(&mut metadata)?;

    assert_eq!(metadata.get_constraints().len(), 0);
    Ok(())
}
