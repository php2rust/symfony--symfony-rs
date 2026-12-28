//! `instanceof` of an extractor service of another package
//! (`ExtractorService`): its class, its parent classes, and the extractor
//! interfaces it implements.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpObject as _;
use php2rs_rustfony_property_info::dependency_injection::extractor_service::ExtractorService;
use php2rs_rustfony_property_info::{Context, PropertyListExtractor};
use symfony_type_info::Exception;

/// An extractor that lists no properties.
struct NoProperties;

impl PropertyListExtractor for NoProperties {
    fn get_properties(
        &self,
        _class: &str,
        _context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        Ok(None)
    }
}

#[test]
fn an_extractor_service_is_an_instance_of_its_class_parents_and_interfaces() {
    let service = ExtractorService {
        class: "App\\DoctrineExtractor".to_owned(),
        parents: vec!["Symfony\\Bridge\\Doctrine\\PropertyInfo\\DoctrineExtractor".to_owned()],
        list: Some(Arc::new(NoProperties)),
        ..ExtractorService::default()
    };

    for class in [
        "App\\DoctrineExtractor",
        "Symfony\\Bridge\\Doctrine\\PropertyInfo\\DoctrineExtractor",
        "\\symfony\\bridge\\doctrine\\propertyinfo\\doctrineextractor",
        "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
    ] {
        assert!(service.instance_of(class), "{class}");
    }
    assert!(
        !service.instance_of("Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface")
    );
    assert!(!service.instance_of("App\\Other"));
}
