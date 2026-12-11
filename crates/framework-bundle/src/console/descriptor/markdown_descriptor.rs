//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\MarkdownDescriptor.php:
//! the `md` format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/MarkdownDescriptor.php

use std::fmt::Write as _;

use php_value::PhpArray;
use symfony_console::exception::Result;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    DescribeOptions, Descriptor, DescriptorOutput, aliases_of, compile, format_value,
    get_reverse_aliases, key_string, ksort, route_class, strings,
};

/// `MarkdownDescriptor`.
#[derive(Debug, Default)]
pub struct MarkdownDescriptor;

/// `formatRouterConfig($array)`.
fn format_router_config(array: &PhpArray) -> String {
    if array.is_empty() {
        return "NONE".to_owned();
    }

    let mut string = String::new();
    for (name, value) in ksort(array) {
        let _ = write!(
            string,
            "\n    - `{}`: {}",
            key_string(&name),
            format_value(&value)
        );
    }

    string
}

impl Descriptor for MarkdownDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let reverse_aliases = get_reverse_aliases(routes);
        let mut first = true;
        for (name, route) in routes.all() {
            if first {
                first = false;
            } else {
                output.write("\n\n", false)?;
            }
            let name = name.to_string_lossy();
            // ['name' => $name]
            let route_options = DescribeOptions {
                name: Some(&name),
                route_subclass: options.route_subclass,
                ..DescribeOptions::default()
            };
            self.describe_route(output, route, &route_options)?;
            let aliases = aliases_of(&reverse_aliases, &name);
            if options.show_aliases && !aliases.is_empty() {
                output.write(
                    &format!(
                        "- Aliases: \n{}",
                        aliases
                            .iter()
                            .map(|alias| format!("    - {alias}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                    false,
                )?;
            }
        }
        output.write("\n", false)
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let compiled = compile(route, options)?;
        let host = !route.host().is_empty();
        let joined = |array: &PhpArray| {
            if array.is_empty() {
                "ANY".to_owned()
            } else {
                strings(array).join("|")
            }
        };
        let mut text = format!(
            "- Path: {}\n- Path Regex: {}\n- Host: {}\n- Host Regex: {}\n- Scheme: {}\n- Method: {}\n- Class: {}\n- Defaults: {}\n- Requirements: {}\n- Options: {}",
            route.path().to_string_lossy(),
            compiled.regex().to_string_lossy(),
            if host {
                route.host().to_string_lossy().into_owned()
            } else {
                "ANY".to_owned()
            },
            if host {
                compiled
                    .host_regex()
                    .map_or_default(|r| r.to_string_lossy().into_owned())
            } else {
                String::new()
            },
            joined(route.schemes()),
            joined(route.methods()),
            route_class(options),
            format_router_config(route.defaults()),
            if route.requirements().is_empty() {
                "NO CUSTOM".to_owned()
            } else {
                format_router_config(route.requirements())
            },
            format_router_config(route.options()),
        );

        if !route.condition().is_empty() {
            let _ = write!(
                text,
                "\n- Condition: {}",
                route.condition().to_string_lossy()
            );
        }

        match options.name {
            Some(name) => output.write(
                &format!("{name}\n{}\n\n{text}", "-".repeat(name.len())),
                false,
            )?,
            None => output.write(&text, false)?,
        }
        output.write("\n", false)
    }
}
