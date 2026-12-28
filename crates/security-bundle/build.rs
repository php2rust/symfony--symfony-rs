//! Compiles the templates the functional tests' `twig` service renders
//! (`tests/fixtures/form_login`: copies of the `FormLoginBundle` views
//! and of `app/templates/base.html.twig`; `tests/fixtures/csrf_form_login`:
//! the `CsrfFormLoginBundle` views, with twig-bridge's `FormExtension`), as an application compiles
//! the templates its `twig` service loads, with the extensions whose
//! functions they call: twig-bridge's `RoutingExtension` (`path()`),
//! `LogoutUrlExtension` (`logout_path()`, `logout_form()`) and
//! `SecurityExtension` (`impersonation_form()`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::sync::Arc;
use std::{env, fs};

use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_twig_bridge::extension::{
    FormExtension, LogoutUrlExtension, RoutingExtension, SecurityExtension,
};
use twig::extension::Extension;
use twig::{Environment, compiler};

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The published crate has no tests, so it has no fixtures.
    if !Path::new("tests/fixtures").exists() {
        return;
    }
    // What the compiler reads of the extensions is their functions: the
    // generators are never called.
    let generator = UrlGenerator::new(
        RouteCollection::default(),
        RequestContext::default(),
        None,
        None,
    );
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(RoutingExtension::new(Box::new(generator))),
        Rc::new(LogoutUrlExtension::new(Arc::new(LogoutUrlGenerator::new(
            None, None, None,
        )))),
        Rc::new(SecurityExtension::new(None, None)),
    ];
    compile("form_login", &Environment::new(extensions.clone()).unwrap());
    // `CsrfFormLoginBundle`'s login page renders its form (`form_widget()`).
    let mut with_form = extensions;
    with_form.push(Rc::new(FormExtension::new(None)));
    compile("csrf_form_login", &Environment::new(with_form).unwrap());
}

/// Compiles the templates of `tests/fixtures/<set>` (and its
/// subdirectories) into `<set>.rs`.
fn compile(set: &str, environment: &Environment) {
    let dir = Path::new("tests/fixtures").join(set);
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut templates = Vec::new();
    collect(&dir, "", &mut templates);
    templates.sort();
    let module =
        compiler::compile_set(environment, &templates).unwrap_or_else(|e| panic!("{set}: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{set}.rs")),
        module,
    )
    .unwrap();
}

/// The files under `dir`, named by their path from the set's directory.
fn collect(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            collect(&path, &format!("{name}/"), out);
        } else {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}
