//! The `property_info.phpstan_extractor` and
//! `property_info.php_doc_extractor` services: the `PropertyInfoExtractor`
//! service reads types (and descriptions) through them as the extractors
//! themselves give them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_info::dependency_injection::doc_block_extractor_object::{
    DocBlockExtractorObject, PHP_DOC_EXTRACTOR, PHP_STAN_EXTRACTOR, construct_php_doc_extractor,
    construct_php_stan_extractor,
};
use php2rs_rustfony_property_info::dependency_injection::extractor_objects::{
    PropertyInfoExtractorObject, construct_property_info_extractor,
};
use php2rs_rustfony_property_info::extractor::{PhpDocExtractor, PhpStanExtractor};
use php2rs_rustfony_property_info::{Context, PropertyDescriptionExtractor, PropertyTypeExtractor};

use crate::common::{declare_fixtures, fixture};

/// `new PropertyInfoExtractor([], [$extractor], [$extractor])`.
fn property_info(extractor: &Value) -> Value {
    let one = || Value::Array(php_array![extractor.clone()]);
    let none = || Value::Array(PhpArray::new());
    construct_property_info_extractor(&php_array![none(), one(), one(), none(), none()])
}

#[test]
fn the_php_stan_extractor_service_gives_the_extractors_types() {
    declare_fixtures();
    let service = construct_php_stan_extractor(&PhpArray::new());
    let info = PropertyInfoExtractorObject::of(&property_info(&service)).unwrap();
    let class = fixture("Dummy");

    for property in ["bar", "collection", "nestedCollection", "foo"] {
        assert_eq!(
            PhpStanExtractor::default()
                .get_type(&class, property, &Context::default())
                .unwrap(),
            info.get_type(&class, property, &Context::default())
                .unwrap(),
            "{property}"
        );
    }
}

#[test]
fn the_php_doc_extractor_service_gives_the_extractors_types_and_descriptions() {
    declare_fixtures();
    let service = construct_php_doc_extractor(&PhpArray::new());
    let info = PropertyInfoExtractorObject::of(&property_info(&service)).unwrap();
    let class = fixture("Dummy");
    let extractor = PhpDocExtractor::default();

    for property in ["bar", "collection"] {
        assert_eq!(
            extractor
                .get_type(&class, property, &Context::default())
                .unwrap(),
            info.get_type(&class, property, &Context::default())
                .unwrap(),
            "{property}"
        );
        assert_eq!(
            extractor.get_short_description(&class, property, &Context::default()),
            info.get_short_description(&class, property, &Context::default()),
            "{property}"
        );
    }
}

#[test]
fn the_services_are_instances_of_their_classes() {
    let php_stan = construct_php_stan_extractor(&PhpArray::new());
    let php_doc = construct_php_doc_extractor(&PhpArray::new());

    assert!(DocBlockExtractorObject::of(&php_stan).is_some());
    assert!(
        php_stan
            .as_object()
            .unwrap()
            .instance_of(PHP_STAN_EXTRACTOR)
    );
    assert!(
        php_doc
            .as_object()
            .unwrap()
            .instance_of("Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface")
    );
    assert!(php_doc.as_object().unwrap().instance_of(PHP_DOC_EXTRACTOR));
}
