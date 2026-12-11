//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\XmlDescriptor.php:
//! the `xml` format, written as `DOMDocument::saveXML()` writes it with
//! `formatOutput` (symfony-console's `xml_writer`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/XmlDescriptor.php

use symfony_console::descriptor::xml_writer::{Document, Element};
use symfony_console::exception::Result;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    DescribeOptions, Descriptor, DescriptorOutput, aliases_of, compile, format_value,
    get_reverse_aliases, key_string, route_class, string,
};

/// `XmlDescriptor`.
#[derive(Debug, Default)]
pub struct XmlDescriptor;

/// `writeDocument($dom)`.
fn write_document(output: &mut DescriptorOutput<'_, '_>, dom: &Document) -> Result<()> {
    output.write(&dom.save_xml(), false)
}

/// `getRouteCollectionDocument($routes, $options)`.
fn get_route_collection_document(
    routes: &RouteCollection,
    options: &DescribeOptions<'_>,
) -> Result<Document> {
    let mut dom = Document::default();
    let mut collection_xml = Element::new("routes");

    let reverse_aliases = get_reverse_aliases(routes);
    for (name, route) in routes.all() {
        let name = name.to_string_lossy();
        let mut route_xml = get_route_document(route, Some(&name), options)?;
        let aliases = aliases_of(&reverse_aliases, &name);
        if options.show_aliases && !aliases.is_empty() {
            let mut aliases_xml = Element::new("aliases");
            for alias in aliases {
                let mut entry = Element::new("alias");
                entry.append_text(alias);
                aliases_xml.append(entry);
            }
            route_xml.append(aliases_xml);
        }

        collection_xml.append(route_xml);
    }

    dom.append(collection_xml);
    Ok(dom)
}

/// `getRouteDocument($route, $name)`: its `<route>` element.
fn get_route_document(
    route: &Route,
    name: Option<&str>,
    options: &DescribeOptions<'_>,
) -> Result<Element> {
    let mut route_xml = Element::new("route");

    // `if ($name)`
    if let Some(name) = name.filter(|n| !n.is_empty() && *n != "0") {
        route_xml.set_attribute("name", name);
    }

    route_xml.set_attribute("class", route_class(options));

    let compiled = compile(route, options)?;
    let mut path_xml = Element::new("path");
    path_xml.set_attribute("regex", &compiled.regex().to_string_lossy());
    path_xml.append_text(&route.path().to_string_lossy());
    route_xml.append(path_xml);

    if !route.host().is_empty() {
        let mut host_xml = Element::new("host");
        host_xml.set_attribute(
            "regex",
            &compiled
                .host_regex()
                .map_or_default(|r| r.to_string_lossy().into_owned()),
        );
        host_xml.append_text(&route.host().to_string_lossy());
        route_xml.append(host_xml);
    }

    for scheme in route.schemes().values() {
        route_xml.append(Element::with_text("scheme", &string(scheme)));
    }

    for method in route.methods().values() {
        route_xml.append(Element::with_text("method", &string(method)));
    }

    if !route.defaults().is_empty() {
        let mut defaults_xml = Element::new("defaults");
        for (attribute, value) in route.defaults() {
            let mut entry = Element::new("default");
            entry.set_attribute("key", &key_string(attribute));
            entry.append_text(&format_value(value));
            defaults_xml.append(entry);
        }
        route_xml.append(defaults_xml);
    }

    let origin_requirements = route.requirements();
    let has_requirements = origin_requirements.iter().any(|(key, _)| {
        let key = key_string(key);
        key != "_scheme" && key != "_method"
    });
    if has_requirements {
        let mut requirements_xml = Element::new("requirements");
        for (attribute, pattern) in origin_requirements {
            let mut entry = Element::new("requirement");
            entry.set_attribute("key", &key_string(attribute));
            entry.append_text(&string(pattern));
            requirements_xml.append(entry);
        }
        route_xml.append(requirements_xml);
    }

    if !route.options().is_empty() {
        let mut options_xml = Element::new("options");
        for (name, value) in route.options() {
            let mut entry = Element::new("option");
            entry.set_attribute("key", &key_string(name));
            entry.append_text(&format_value(value));
            options_xml.append(entry);
        }
        route_xml.append(options_xml);
    }

    if !route.condition().is_empty() {
        route_xml.append(Element::with_text(
            "condition",
            &route.condition().to_string_lossy(),
        ));
    }

    Ok(route_xml)
}

impl Descriptor for XmlDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let dom = get_route_collection_document(routes, options)?;
        write_document(output, &dom)
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut dom = Document::default();
        dom.append(get_route_document(route, options.name, options)?);
        write_document(output, &dom)
    }
}
