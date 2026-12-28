//! Port of MimeBundleTest.php.
//!
//! The default `MimeTypes` is global: these tests run one at a time.
//!
//! Upstream: symfony/mime Tests/MimeBundleTest.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mime::bundle::MimeBundle;
use php2rs_rustfony_mime::dependency_injection::mime_types_object::{MIME_TYPES, MimeTypesObject};
use php2rs_rustfony_mime::mime_types::{MimeTypeGuesser as _, MimeTypes};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_dependency_injection::bundle_support::service::Service;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::kernel::AbstractKernel;

const MIME_TYPES_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypesInterface";
const MIME_TYPE_GUESSER_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypeGuesserInterface";
const TAGGED: &str = "Symfony\\Component\\Mime\\Tests\\TaggedMimeTypeGuesser";
const TAGGED_MIME_TYPE: &str = "application/x-tagged-guesser";
const AUTOCONFIGURED: &str = "Symfony\\Component\\Mime\\Tests\\AutoconfiguredMimeTypeGuesser";
const AUTOCONFIGURED_MIME_TYPE: &str = "application/x-autoconfigured-guesser";

/// `setUp()`, and `tearDown()` when dropped.
struct DefaultMimeTypes(#[expect(dead_code, reason = "held for the test")] MutexGuard<'static, ()>);

fn set_up() -> DefaultMimeTypes {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    MimeTypes::set_default(Arc::new(MimeTypes::default()));
    DefaultMimeTypes(guard)
}

impl Drop for DefaultMimeTypes {
    fn drop(&mut self) {
        MimeTypes::set_default(Arc::new(MimeTypes::default()));
    }
}

/// A fixture guesser: its extension and its MIME type.
struct Guesser(&'static str, &'static str);

fn register_guesser(
    registry: &mut ClassRegistry,
    class: &'static str,
    extension: &'static str,
    mime_type: &'static str,
) {
    registry.add_class(
        ClassMetadata::class(class)
            .with_interfaces(&[MIME_TYPE_GUESSER_INTERFACE])
            .with_constructor(move |_| {
                Ok(Service::new(class, Guesser(extension, mime_type))
                    .implementing(&[MIME_TYPE_GUESSER_INTERFACE])
                    .with_methods(
                        &["isGuesserSupported", "guessMimeType"],
                        |guesser, method, arguments| {
                            Some(Ok(if method == "isGuesserSupported" {
                                Value::Bool(true)
                            } else {
                                let path = arguments
                                    .first()
                                    .and_then(Value::to_php_string)
                                    .unwrap_or_default();
                                if path.as_bytes().ends_with(guesser.0.as_bytes()) {
                                    Value::from(guesser.1)
                                } else {
                                    Value::Null
                                }
                            }))
                        },
                    )
                    .into_value())
            }),
    );
}

/// A booted `TestMimeKernel`.
fn boot() -> Arc<AbstractKernel<TestKernel>> {
    let registry = registry(|registry| {
        php2rs_rustfony_mime::dependency_injection::register_classes(registry);
        register_guesser(registry, TAGGED, ".tagged", TAGGED_MIME_TYPE);
        register_guesser(
            registry,
            AUTOCONFIGURED,
            ".autoconfigured",
            AUTOCONFIGURED_MIME_TYPE,
        );
    });
    TestKernel::new(
        "Symfony\\Component\\Mime\\Tests\\TestMimeKernel",
        &registry,
        || [Arc::new(MimeBundle::bundle()) as _],
    )
    .with_build(|container| {
        container
            .register(TAGGED, Some(TAGGED))?
            .add_tag("mime.mime_type_guesser", PhpArray::new());
        container
            .register(AUTOCONFIGURED, Some(AUTOCONFIGURED))?
            .set_autoconfigured(true);
        Ok(())
    })
    .with_configuration(|container| {
        public_aliases(
            container,
            &[
                ("test.mime_types", "mime_types"),
                ("test.mime_types_interface", MIME_TYPES_INTERFACE),
                ("test.mime_type_guesser", MIME_TYPE_GUESSER_INTERFACE),
            ],
        )
    })
    .boot()
}

#[test]
fn testMimeTypesServiceIsRegistered() {
    let _default = set_up();
    let kernel = boot();

    let mime_types = get(&kernel, "test.mime_types");
    assert_instance_of(MIME_TYPES, &mime_types);
    for id in ["test.mime_types_interface", "test.mime_type_guesser"] {
        assert!(mime_types.identical(&get(&kernel, id)), "{id}");
    }
}

#[test]
fn testCustomGuessersAreRegistered() {
    let _default = set_up();
    let kernel = boot();

    let mime_types = MimeTypesObject::of(&get(&kernel, "test.mime_types")).unwrap();
    for (path, mime_type) in [
        (&b"/probe.tagged"[..], TAGGED_MIME_TYPE),
        (b"/probe.autoconfigured", AUTOCONFIGURED_MIME_TYPE),
    ] {
        assert_eq!(
            Some(mime_type),
            mime_types.guess_mime_type(path).unwrap().as_deref()
        );
    }
}

#[test]
fn testBootRegistersTheContainerInstanceAsDefault() {
    let _default = set_up();
    let kernel = boot();

    // Fetching the service would fire its setDefault() call on its own, defeating the purpose of this test
    let default = MimeTypes::get_default();

    assert_eq!(
        Some(TAGGED_MIME_TYPE),
        default
            .guess_mime_type(b"/probe.tagged")
            .unwrap()
            .as_deref()
    );
    let service = MimeTypesObject::of(&get(&kernel, "test.mime_types")).unwrap();
    assert!(Arc::ptr_eq(&service, &default));
}
