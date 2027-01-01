//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SluggerLocaleAwareTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Slugger`
//! test case (`functional_app`); the test bundle's
//! `SlugConstructArgService` is declared here.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SluggerLocaleAwareTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::service_object::ServiceObject;

use super::functional_app::with_test_case;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SluggerLocaleAwareTest";

/// `SlugConstructArgService::class`.
const SLUG_CONSTRUCT_ARG_SERVICE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Slugger\\SlugConstructArgService";

/// `new SlugConstructArgService($slugger)`: `hello()` is
/// `$this->slugger->slug('Стойността трябва да бъде лъжа')`.
fn slug_construct_arg_service(arguments: &PhpArray) -> Value {
    let slugger = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    ServiceObject::new(SLUG_CONSTRUCT_ARG_SERVICE)
        .with_property("slugger", slugger)
        .method("hello", |object, _| {
            let Some(Value::Object(slugger)) = object.property("slugger") else {
                return Ok(Value::Null);
            };
            slugger
                .call_method("slug", &[Value::from("Стойността трябва да бъде лъжа")])
                .unwrap_or(Ok(Value::Null))
                // `hello(): string` converts the `UnicodeString`.
                .map(|slug| {
                    slug.to_php_string_or_stringable()
                        .map_or(Value::Null, Value::String)
                })
                .map_err(|e| {
                    symfony_dependency_injection::exception::Error::logic(format!("{e:?}"))
                })
        })
        .into_value()
}

/// Declares `SlugConstructArgService` to `registry`.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(SLUG_CONSTRUCT_ARG_SERVICE)
            .with_constructor(|arguments| Ok(slug_construct_arg_service(arguments))),
    );
}

#[test]
fn testLocalizedSlugger() {
    with_test_case(CLASS, "testLocalizedSlugger", |case| {
        case.boot_kernel(&php_array!["test_case" => "Slugger", "root_config" => "config.yml"])
            .expect("bootKernel");
        let Value::Object(container) = case.get_container().expect("getContainer") else {
            panic!("the container is an object");
        };
        let service = container
            .call_method("get", &[Value::from(SLUG_CONSTRUCT_ARG_SERVICE)])
            .expect("get()")
            .unwrap_or_else(|e| panic!("get(): {e:?}"));
        let Value::Object(service) = service else {
            panic!("the service is an object");
        };
        let hello = service
            .call_method("hello", &[])
            .expect("hello()")
            .unwrap_or_else(|e| panic!("hello(): {e:?}"));

        assert_eq!(Value::from("Stoinostta-tryabva-da-bude-luzha"), hello);
    });
}
