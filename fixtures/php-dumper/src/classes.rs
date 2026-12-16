//! The classes `PhpDumperTest`'s containers create, as the class registry
//! holds them: upstream's fixture classes with the Rust code of their
//! constructors and methods.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpString, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::env_var_classes::ENV_VAR_PROCESSOR_INTERFACE;
use symfony_dependency_injection::{EnvProcessor, EnvProcessorObject, Result, ServiceObject};

/// `Tests\Fixtures\ScalarFactory`.
pub const SCALAR_FACTORY: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ScalarFactory";

/// `Tests\Dumper\Rot13EnvVarProcessor` (declared in PhpDumperTest.php).
pub const ROT13_ENV_VAR_PROCESSOR: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\Rot13EnvVarProcessor";

/// Argument `i` of a call, or `null`.
fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

/// `str_rot13()`.
fn rot13(text: &[u8]) -> Vec<u8> {
    text.iter()
        .map(|&b| match b {
            b'a'..=b'z' => (b - b'a' + 13) % 26 + b'a',
            b'A'..=b'Z' => (b - b'A' + 13) % 26 + b'A',
            _ => b,
        })
        .collect()
}

/// `Rot13EnvVarProcessor`: `str_rot13($getEnv($name))`.
struct Rot13;

impl EnvProcessor for Rot13 {
    fn get_env(
        &self,
        _prefix: &str,
        name: &str,
        get_env: &dyn Fn(&str) -> Result<Value>,
    ) -> Result<Value> {
        let value = get_env(name)?.to_php_string().unwrap_or_default();
        Ok(Value::String(PhpString::from(rot13(value.as_bytes()))))
    }

    fn get_provided_types() -> Vec<(String, String)> {
        vec![("rot13".to_owned(), "string".to_owned())]
    }
}

/// `includes/classes.php`'s `BazClass` and `BarClass` (`extends
/// BazClass`, `$foo = 'foo'`, `setBaz()`, `getBaz()`).
fn baz_and_bar(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class("BazClass")
                .with_constructor(|_| Ok(ServiceObject::new("BazClass").into_value())),
        )
        .add_class(
            ClassMetadata::class("BarClass")
                .with_parent("BazClass")
                .with_method(MethodMetadata::public("setBaz"))
                .with_method(MethodMetadata::public("getBaz"))
                .with_constructor(|_| {
                    Ok(ServiceObject::new("BarClass")
                        .with_property("foo", Value::from("foo"))
                        .method("setBaz", |this, arguments| {
                            this.set_property("baz", arg(arguments, 0));
                            Ok(Value::Null)
                        })
                        .method("getBaz", |this, _| {
                            Ok(this.property("baz").unwrap_or_default())
                        })
                        .into_value())
                }),
        );
}

/// Adds the fixture classes to `registry`.
pub fn register(registry: &mut ClassRegistry) {
    baz_and_bar(registry);
    registry
        .add_class(
            ClassMetadata::class(SCALAR_FACTORY).with_method(
                MethodMetadata::public("getSomeValue")
                    .with_static(true)
                    .with_return_type("string")
                    .with_implementation(|_| Ok(Value::from("some value"))),
            ),
        )
        .add_class(ClassMetadata::interface(ENV_VAR_PROCESSOR_INTERFACE))
        .add_class(
            ClassMetadata::class(ROT13_ENV_VAR_PROCESSOR)
                .with_interfaces(&[ENV_VAR_PROCESSOR_INTERFACE])
                .with_method(
                    MethodMetadata::public("getProvidedTypes")
                        .with_static(true)
                        .with_return_type("array")
                        .with_returns(Value::Array(php_array!["rot13" => "string"])),
                )
                .with_constructor(|_| {
                    Ok(EnvProcessorObject::value(
                        ROT13_ENV_VAR_PROCESSOR,
                        Arc::new(Rot13),
                    ))
                }),
        );
}

/// The fixture classes' registry.
pub fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    register(&mut registry);
    Arc::new(registry)
}
