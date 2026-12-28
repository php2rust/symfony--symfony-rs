//! A booted kernel whose container creates the provider factories of the
//! bridges.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_rustfony_translation::bundle::TranslationBundle;
use php2rs_rustfony_translation::dependency_injection::provider_services::PROVIDER_FACTORY_INTERFACE;
use php2rs_rustfony_translation::dependency_injection::register_classes;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_dependency_injection::logger_object::{self, NULL_LOGGER};
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, MOCK_HTTP_CLIENT,
};

const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const FACTORIES: [&str; 6] = ["crowdin", "loco", "lokalise", "null", "phrase", "poeditor"];

#[test]
fn test_the_container_creates_the_provider_factories_of_the_bridges() {
    let registry = registry(|registry| {
        register_classes(registry);
        logger_object::register_classes(registry);
        symfony_http_client::dependency_injection::services::register_classes(registry);
        symfony_cache::dependency_injection::register_classes(registry);
        symfony_crowdin_translation_provider::dependency_injection::register_classes(registry);
        symfony_loco_translation_provider::dependency_injection::register_classes(registry);
        symfony_lokalise_translation_provider::dependency_injection::register_classes(registry);
        symfony_phrase_translation_provider::dependency_injection::register_classes(registry);
        symfony_po_editor_translation_provider::dependency_injection::register_classes(registry);
    });
    let kernel = TestKernel::new("App\\Kernel", &registry, || {
        [Arc::new(TranslationBundle::bundle()) as _]
    })
    .with_configuration(|container| {
        container.parameters().set("kernel.default_locale", "en")?;
        container.parameters().set(
            "kernel.enabled_locales",
            php2rs_compatibility_tools::value::PhpArray::new(),
        )?;
        let services = container.services()?;
        services.set(Some("logger"), Some(NULL_LOGGER))?;
        services.set(Some("http_client"), Some(MOCK_HTTP_CLIENT))?;
        let _ = services.alias(HTTP_CLIENT_INTERFACE, "http_client")?;
        services.set(Some("cache.app"), Some(ARRAY_ADAPTER))?;
        for name in FACTORIES {
            let id = format!("translation.provider_factory.{name}");
            public_aliases(container, &[(&format!("test.{id}"), &id)])?;
        }
        Ok(())
    })
    .boot();

    for name in FACTORIES {
        let factory = get(
            &kernel,
            &format!("test.translation.provider_factory.{name}"),
        );
        assert_instance_of(PROVIDER_FACTORY_INTERFACE, &factory);
    }
}
