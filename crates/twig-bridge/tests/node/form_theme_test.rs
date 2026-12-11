//! Port of Tests/Node/FormThemeTest.php. Templates compile to Rust, so
//! `testCompile` checks the Rust statement a `FormThemeNode` compiles to:
//! the renderer runtime's `setTheme()` of the form, the resources and
//! whether the default themes are used.
//!
//! Upstream: symfony/twig-bridge Tests/Node/FormThemeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;

use symfony_twig_bridge::extension::FormExtension;
use symfony_twig_bridge::extension::form_extension::definition::form_theme_node;
use twig::node::expression::{constant, context_variable};
use twig::{Attr, Environment, Node, compiler};

#[test]
fn testConstructor() {
    let form = context_variable(b"form", 0);
    let resources = Node::list(
        vec![
            constant(Attr::str("tpl1"), 0),
            constant(Attr::str("tpl2"), 0),
        ],
        0,
    );

    let node = form_theme_node(form.clone(), resources.clone(), 0, false);

    assert!(node.get_node("form").unwrap().ptr_eq(&form));
    assert!(node.get_node("resources").unwrap().ptr_eq(&resources));
    assert_eq!(Some(false), node.get_attr("only").unwrap().as_bool());
}

/// The Rust code of a template with one `form_theme` tag.
fn compile(tag: &str) -> String {
    let env = Environment::new(vec![Rc::new(FormExtension::new(None))]).unwrap();
    compiler::compile_set(&env, &[(b"index".to_vec(), tag.as_bytes().to_vec())])
        .unwrap_or_else(|e| panic!("{tag}: {e}"))
}

const SET_THEME: &str = "::symfony_twig_bridge::extension::form_extension::set_theme(env, &";

fn assert_set_theme(code: &str, use_default_themes: bool) {
    let start = code.find(SET_THEME).unwrap_or_else(|| panic!("{code}"));
    let statement = &code[start..];
    let end = statement.find(';').unwrap();
    assert!(
        statement[..end].ends_with(&format!(", {use_default_themes})?")),
        "{}",
        &statement[..end]
    );
}

#[test]
fn testCompile() {
    let resources = "{1: \"tpl1\", 0: \"tpl2\"}";

    assert_set_theme(
        &compile(&format!("{{% form_theme form with {resources} %}}")),
        true,
    );
    assert_set_theme(
        &compile(&format!("{{% form_theme form with {resources} only %}}")),
        false,
    );
    assert_set_theme(&compile("{% form_theme form with \"tpl1\" %}"), true);
    assert_set_theme(&compile("{% form_theme form with \"tpl1\" only %}"), false);
}
