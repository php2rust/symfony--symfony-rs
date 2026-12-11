//! `JsonDescriptorTest` (route tests): the fixture and the output are
//! compared as `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/JsonDescriptorTest.php

use php_value::json::{JSON_PRETTY_PRINT, decode_object, encode};
use symfony_framework_bundle::console::descriptor::descriptor::{Describable, DescribeOptions};
use symfony_framework_bundle::console::descriptor::json_descriptor::JsonDescriptor;

use super::{
    describe_with, fixture, raw_text, route_collections, route_collections_by_http_method, routes,
};

const FORMAT: &str = "json";

/// `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
fn pretty(json: &str) -> String {
    let decoded = decode_object(json.as_bytes(), 512, false).unwrap();
    encode(&decoded, JSON_PRETTY_PRINT, 512)
        .unwrap()
        .json
        .unwrap()
}

fn assert_description(expected: &str, object: Describable<'_>, options: DescribeOptions<'_>) {
    let actual = describe_with(&mut JsonDescriptor, FORMAT, object, options);
    assert_eq!(pretty(expected), pretty(&actual));
}

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::RouteCollection(&routes),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithHttpMethodFilter() {
    for (method, name, routes) in route_collections_by_http_method() {
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::RouteCollection(&routes),
            DescribeOptions {
                method,
                ..raw_text()
            },
        );
    }
}

#[test]
fn testDescribeRoute() {
    for (name, route) in routes() {
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::Route(&route),
            raw_text(),
        );
    }
}
