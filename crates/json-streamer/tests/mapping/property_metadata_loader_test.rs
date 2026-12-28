//! Port of symfony/json-streamer Tests/Mapping/PropertyMetadataLoaderTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Mapping/PropertyMetadataLoaderTest.php

use php2rs_rustfony_json_streamer::mapping::{
    PropertyMetadataLoader, PropertyMetadataLoaderInterface,
};
use symfony_type_info::Type;

use super::{context, metadata, no_options, property, type_resolver};
use crate::declared::{declare, model};

#[test]
fn testReadPropertyType() {
    declare();
    let loader = PropertyMetadataLoader::new(type_resolver());
    let class = model("ClassicDummy");
    assert_eq!(
        metadata(vec![
            ("id", property("id", Type::int())),
            ("name", property("name", Type::string())),
        ]),
        loader
            .load(&class, &no_options(), &context(Type::object_of(&class)))
            .unwrap()
    );
}

#[test]
fn testSkipStaticProperties() {
    declare();
    let loader = PropertyMetadataLoader::new(type_resolver());
    let class = model("DummyWithStaticProperty");
    assert_eq!(
        metadata(vec![("id", property("id", Type::int()))]),
        loader
            .load(&class, &no_options(), &context(Type::object_of(&class)))
            .unwrap()
    );
}
