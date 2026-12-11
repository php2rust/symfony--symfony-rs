//! `XmlDescriptorTest` (route tests).
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/XmlDescriptorTest.php

use symfony_framework_bundle::console::descriptor::descriptor::{Describable, DescribeOptions};
use symfony_framework_bundle::console::descriptor::xml_descriptor::XmlDescriptor;

use super::{
    assert_text_description, fixture, raw_text, route_collections,
    route_collections_by_http_method, routes,
};

const FORMAT: &str = "xml";

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
            Describable::RouteCollection(&routes),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithHttpMethodFilter() {
    for (method, name, routes) in route_collections_by_http_method() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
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
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
            Describable::Route(&route),
            raw_text(),
        );
    }
}
