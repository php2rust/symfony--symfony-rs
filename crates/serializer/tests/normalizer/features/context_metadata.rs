//! ContextMetadataTestTrait.php: `#[Context]` on properties and classes.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/ContextMetadataTestTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter;
use php2rs_rustfony_serializer::normalizer::{
    DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};
use symfony_property_info::extractor::PhpDocExtractor;

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::{ctx, denormalize, normalize, serializer};

/// `contextMetadataDummyProvider()`.
pub fn context_metadata_dummy_provider() -> Vec<String> {
    vec![
        class("ContextMetadataDummy"),
        class("ContextChildMetadataDummy"),
        class("ClassAndPropertyContextMetadataDummy"),
    ]
}

fn normalizer(name_converter: bool) -> Component {
    declared::declare();
    let factory = Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )));
    let normalizer: Component = Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            class_metadata_factory: Some(factory),
            name_converter: name_converter
                .then(|| Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true)) as _),
            property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    serializer(vec![
        Arc::new(DateTimeNormalizer::default()),
        normalizer.clone(),
    ]);
    normalizer
}

fn date(text: &str) -> Value {
    Value::new_object(DateTimeImmutable::new(text, None).unwrap())
}

fn format(value: &Value, format: &str) -> String {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
        .unwrap_or_else(|| panic!("a \\DateTimeImmutable: {value:?}"))
        .format(format)
}

pub fn test_context_metadata_normalize(context_metadata_dummy_class: &str) {
    let normalizer = normalizer(false);
    let dummy = declared::new(context_metadata_dummy_class, &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &dummy,
        "date",
        date("2011-07-28T08:44:00.123+00:00"),
    )
    .unwrap();
    let dummy = Value::Object(dummy);

    assert_equals(
        php_array!["date" => "2011-07-28T08:44:00+00:00"],
        &normalize(&normalizer, &dummy, None, &ctx()).unwrap(),
    );
    // 'a specific normalization context is used for this group'
    assert_equals(
        php_array!["date" => "2011-07-28T08:44:00.123+00:00"],
        &normalize(
            &normalizer,
            &dummy,
            None,
            &php_array!["groups" => "extended"],
        )
        .unwrap(),
    );
    // 'base denormalization context is unchanged for this group'
    assert_equals(
        php_array!["date" => "2011-07-28T08:44:00+00:00"],
        &normalize(&normalizer, &dummy, None, &php_array!["groups" => "simple"]).unwrap(),
    );
}

pub fn test_context_metadata_context_denormalize(context_metadata_dummy_class: &str) {
    let normalizer = normalizer(false);

    let dummy = denormalize(
        &normalizer,
        php_array!["date" => "2011-07-28T08:44:00+00:00"],
        context_metadata_dummy_class,
        None,
        &ctx(),
    )
    .unwrap();
    assert_equals(
        date("2011-07-28T08:44:00+00:00"),
        &declared::get(dummy.as_object().unwrap(), "date"),
    );

    let dummy = denormalize(
        &normalizer,
        php_array!["date" => "2011-07-28T08:44:00+00:00"],
        &class("ContextMetadataDummy"),
        None,
        &php_array!["groups" => "extended"],
    )
    .unwrap();
    // 'base denormalization context is unchanged for this group'
    assert_equals(
        date("2011-07-28T08:44:00+00:00"),
        &declared::get(dummy.as_object().unwrap(), "date"),
    );

    let dummy = denormalize(
        &normalizer,
        php_array!["date" => "28/07/2011"],
        context_metadata_dummy_class,
        None,
        &php_array!["groups" => "simple"],
    )
    .unwrap();
    // 'a specific denormalization context is used for this group'
    assert_eq!(
        "2011-07-28",
        format(&declared::get(dummy.as_object().unwrap(), "date"), "Y-m-d")
    );
}

pub fn test_context_denormalize_with_name_converter() {
    let normalizer = normalizer(true);
    let dummy = denormalize(
        &normalizer,
        php_array!["created_at" => "28/07/2011"],
        &class("ContextMetadataNamingDummy"),
        None,
        &ctx(),
    )
    .unwrap();
    assert_eq!(
        "2011-07-28",
        format(
            &declared::get(dummy.as_object().unwrap(), "createdAt"),
            "Y-m-d"
        )
    );
}
