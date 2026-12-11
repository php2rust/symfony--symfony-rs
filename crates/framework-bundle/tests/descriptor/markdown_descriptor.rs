//! `MarkdownDescriptorTest` (route tests).
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/MarkdownDescriptorTest.php

use symfony_framework_bundle::console::descriptor::descriptor::{Describable, DescribeOptions};
use symfony_framework_bundle::console::descriptor::markdown_descriptor::MarkdownDescriptor;

use super::{
    assert_text_description, fixture, raw_text, route_collections,
    route_collections_by_http_method, routes,
};

const FORMAT: &str = "md";

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut MarkdownDescriptor,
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
            &mut MarkdownDescriptor,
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
            &mut MarkdownDescriptor,
            FORMAT,
            &expected,
            Describable::Route(&route),
            raw_text(),
        );
    }
}
