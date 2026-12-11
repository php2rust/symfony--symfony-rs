//! Port of Tests/TokenParser/FormThemeTokenParserTest.php. Nodes are
//! compared by their string form (`Node::__toString()`: class, tag,
//! attributes and children) and line.
//!
//! Upstream: symfony/twig-bridge Tests/TokenParser/FormThemeTokenParserTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;

use symfony_twig_bridge::extension::form_extension::definition::{form_theme_node, token_parsers};
use twig::extension::Extension;
use twig::node::expression::{array, constant, context_variable};
use twig::token_parser::TokenParser;
use twig::{Attr, Environment, EnvironmentOptions, Node, Source};

/// `$env->addTokenParser(new FormThemeTokenParser())`.
struct FormThemeTokenParserExtension;

impl Extension for FormThemeTokenParserExtension {
    fn name(&self) -> &'static str {
        "FormThemeTokenParserTest"
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        token_parsers()
    }
}

fn form() -> Node {
    context_variable(b"form", 1)
}

fn list(names: &[&str]) -> Node {
    array(
        names
            .iter()
            .enumerate()
            .flat_map(|(i, name)| {
                [
                    constant(Attr::Int(i64::try_from(i).unwrap()), 1),
                    constant(Attr::str(*name), 1),
                ]
            })
            .collect(),
        1,
    )
}

fn get_tests_for_form_theme() -> Vec<(&'static str, Node)> {
    vec![
        (
            "{% form_theme form \"tpl1\" %}",
            form_theme_node(form(), list(&["tpl1"]), 1, false),
        ),
        (
            "{% form_theme form \"tpl1\" \"tpl2\" %}",
            form_theme_node(form(), list(&["tpl1", "tpl2"]), 1, false),
        ),
        (
            "{% form_theme form with \"tpl1\" %}",
            form_theme_node(form(), constant(Attr::str("tpl1"), 1), 1, false),
        ),
        (
            "{% form_theme form with [\"tpl1\"] %}",
            form_theme_node(form(), list(&["tpl1"]), 1, false),
        ),
        (
            "{% form_theme form with [\"tpl1\", \"tpl2\"] %}",
            form_theme_node(form(), list(&["tpl1", "tpl2"]), 1, false),
        ),
        (
            "{% form_theme form with [\"tpl1\", \"tpl2\"] only %}",
            form_theme_node(form(), list(&["tpl1", "tpl2"]), 1, true),
        ),
    ]
}

#[test]
fn testCompile() {
    let env = Environment::with_options(
        vec![Rc::new(FormThemeTokenParserExtension)],
        EnvironmentOptions {
            autoescape: twig::Autoescape::Off,
            optimizations: 0,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    for (source, expected) in get_tests_for_form_theme() {
        expected.set_tag("form_theme").unwrap();

        let module = env.parse_source(Source::new(source, "")).unwrap();
        let node = module.get_node("body").unwrap().get_node(0_i64).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&expected.repr()),
            String::from_utf8_lossy(&node.repr()),
            "{source}"
        );
        assert_eq!(expected.line(), node.line(), "{source}");
    }
}
