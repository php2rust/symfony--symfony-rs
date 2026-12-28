//! The compiled container creates what `ContainerBuilder::get()` creates
//! from the same configuration: the same objects (classes, properties,
//! the same instance where a service is shared), the same deprecations
//! and the same errors.
//!
//! Upstream: none

use std::path::Path;
use std::sync::Arc;

use compiled_container_fixture::{container, setup};
use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior};

/// A value as text, objects numbered in the order they are first seen:
/// two worlds describe alike when they hold the same objects, shared in
/// the same places.
fn describe(value: &Value, seen: &mut Vec<*const ()>) -> String {
    match value {
        Value::Object(object) => {
            let ptr = Arc::as_ptr(object).cast::<()>();
            if let Some(n) = seen.iter().position(|p| *p == ptr) {
                return format!("#{n}");
            }
            seen.push(ptr);
            let n = seen.len() - 1;
            let properties = describe(&Value::Array(object.properties()), seen);
            format!("#{n} {} {properties}", object.class())
        }
        Value::Array(array) => {
            let items: Vec<String> = array
                .iter()
                .map(|(k, v)| format!("{k:?} => {}", describe(v, seen)))
                .collect();
            format!("[{}]", items.join(", "))
        }
        other => format!("{other:?}"),
    }
}

/// What getting `ids` in order gives, with the deprecations each get
/// triggers.
fn world(mut get: impl FnMut(&str) -> Result<Value, String>, ids: &[&str]) -> Vec<String> {
    let mut seen = Vec::new();
    // Kept alive, so that no address is reused for a later object.
    #[expect(clippy::collection_is_never_read, reason = "held, not read")]
    let mut values = Vec::new();
    let mut lines = Vec::new();
    for id in ids {
        let (result, deprecations) = symfony_deprecation_contracts::collect(|| get(id));
        let shown = match result {
            Ok(value) => {
                let shown = describe(&value, &mut seen);
                values.push(value);
                shown
            }
            Err(message) => format!("error: {message}"),
        };
        lines.push(format!("{id}: {shown}"));
        for d in deprecations {
            lines.push(format!(
                "  deprecated: {}",
                String::from_utf8_lossy(&d.message)
            ));
        }
    }
    lines
}

fn builder() -> ContainerBuilder {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("config");
    match setup::container_builder(&config) {
        Ok(builder) => builder,
        Err(message) => panic!("{message}"),
    }
}

/// Every public service and alias, twice (shared ones give the same
/// instance, non-shared ones a new one), then the removed ids.
const IDS: &[&str] = &[
    "App\\Newsletter",
    "mailer",
    "App\\Mailer",
    "App\\Counter",
    "App\\Counter",
    "App\\Clock",
    "App\\Clock",
    "App\\OldService",
    "App\\OldService",
    "App\\Newsletter",
    "App\\Logger",
    "App\\Transport",
    "App\\NewsletterConfigurator",
];

#[test]
fn the_compiled_container_creates_what_the_builder_creates() {
    let mut builder = builder();
    let expected = world(
        |id| {
            builder
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| e.to_string())
        },
        IDS,
    );

    let compiled = container().unwrap();
    let actual = world(
        |id| {
            compiled
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| e.to_string())
        },
        IDS,
    );

    assert_eq!(expected, actual);
}

#[test]
fn the_services_are_built_as_configured() {
    let compiled = container().unwrap();
    let world = world(
        |id| {
            compiled
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| e.to_string())
        },
        &["App\\Newsletter", "App\\Clock", "App\\Logger"],
    );
    let expected = [
        r#"App\Newsletter: #0 App\Newsletter ["mailer" => #1 App\Mailer ["transport" => #2 App\Transport ["host" => "smtp.example.com"], "logger" => #3 App\Logger [], "from" => "noreply@example.com", "discount" => "10%"], "tags" => [0 => "weekly", 1 => "noreply@example.com"], "logger" => #3, "configured" => true]"#,
        r#"App\Clock: #4 App\Clock ["zone" => "UTC"]"#,
        r#"App\Logger: error: Symfony\Component\DependencyInjection\Exception\ServiceNotFoundException: The "App\Logger" service or alias has been removed or inlined when the container was compiled. You should either make it public, or stop using the container directly and use dependency injection instead."#,
    ];
    assert_eq!(expected.as_slice(), world.as_slice());
}

#[test]
fn the_parameters_are_the_compiled_ones() {
    let builder = builder();
    let compiled = container().unwrap();
    for (name, value) in builder.get_parameter_bag().all().iter() {
        let name = String::from_utf8_lossy(&name.bytes()).into_owned();
        if name == "app.name" {
            // An env parameter: the builder keeps its placeholder, the
            // compiled container reads it (tests/dumped_features.rs).
            continue;
        }
        assert_eq!(
            Some(value.clone()),
            compiled.get_parameter(&name).ok(),
            "{name}"
        );
    }
    assert!(compiled.is_compiled());
}
