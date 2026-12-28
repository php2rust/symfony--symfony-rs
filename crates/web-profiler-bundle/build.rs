//! Compiles the bundle's views, and the templates of the tests: those of
//! the `CodeExtension` (`tests/fixtures/code_extension/templates.json`,
//! from upstream's `CodeExtensionTest`) and the `ArrayLoader` templates of
//! the Twig `WebProfilerExtension` and of the profiler controller
//! (`tests/fixtures/twig/templates.json`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::fmt::Write as _;
use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use twig::extension::Extension;
use twig::{Environment, TwigCallable, compiler};

#[path = "src/profiler/code_extension/definition.rs"]
mod definition;
#[path = "src/twig/web_profiler_extension/definition.rs"]
mod web_profiler_definition;

/// `CodeExtension`, as the compiler sees it.
struct CodeExtension;

impl Extension for CodeExtension {
    fn name(&self) -> &'static str {
        definition::CLASS
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }
}

/// The Twig `WebProfilerExtension`, as the compiler sees it.
struct WebProfilerExtension;

impl Extension for WebProfilerExtension {
    fn name(&self) -> &'static str {
        web_profiler_definition::CLASS
    }

    fn filters(&self) -> Vec<TwigCallable> {
        web_profiler_definition::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        web_profiler_definition::functions()
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    println!("cargo:rerun-if-changed=src/profiler/code_extension/definition.rs");
    // The icon tests have one case per file (rstest `#[files]`).
    println!("cargo:rerun-if-changed=resources/views");
    println!("cargo:rerun-if-changed=resources/security-views");
    compile_views();
    // The published crate has no tests, so it has no fixtures.
    if !Path::new("tests/fixtures").exists() {
        return;
    }
    println!("cargo:rerun-if-changed=tests/fixtures");
    compile_fixture("code_extension", vec![Rc::new(CodeExtension)]);
    compile_fixture("twig", vec![Rc::new(WebProfilerExtension)]);
}

/// Compiles `tests/fixtures/{fixture}/templates.json` (template name to
/// code) into `{fixture}_templates.rs`.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_fixture(fixture: &str, extensions: Vec<Rc<dyn Extension>>) {
    let root = Path::new("tests/fixtures").join(fixture);
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("templates.json")).unwrap()).unwrap();
    let sources: Vec<(Vec<u8>, Vec<u8>)> = json
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, code)| {
            (
                name.as_bytes().to_vec(),
                code.as_str().unwrap().as_bytes().to_vec(),
            )
        })
        .collect();
    let environment = Environment::new(extensions).unwrap();
    let module =
        compiler::compile_set(&environment, &sources).unwrap_or_else(|e| panic!("{fixture}: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{fixture}_templates.rs")),
        module,
    )
    .unwrap();
}

/// Compiles the bundle's views (`resources/views`, as
/// `@WebProfiler/...`) and the profiler panel of `SecurityBundle`
/// (`resources/security-views`, as `@Security/...`) into `views.rs`, with the extensions whose
/// functions and filters they call.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_views() {
    use symfony_http_foundation::request_stack::RequestStack;
    use symfony_http_foundation::url_helper::UrlHelper;
    use symfony_routing::request_context::RequestContext;
    use symfony_routing::route_collection::RouteCollection;
    use symfony_routing::url_generator::UrlGenerator;
    use symfony_twig_bridge::extension::{
        HttpFoundationExtension, HttpKernelExtension, RoutingExtension,
    };

    // What the compiler reads of the extensions is their functions: the
    // generator is never called.
    let generator = UrlGenerator::new(
        RouteCollection::default(),
        RequestContext::default(),
        None,
        None,
    );
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(CodeExtension),
        Rc::new(WebProfilerExtension),
        Rc::new(RoutingExtension::new(Box::new(generator))),
        Rc::new(HttpKernelExtension),
        Rc::new(HttpFoundationExtension::new(UrlHelper::new(
            RequestStack::default(),
            None,
        ))),
    ];
    let environment = Environment::new(extensions).unwrap();
    let dir = Path::new("resources/views");
    let mut templates = Vec::new();
    collect(dir, "@WebProfiler", &mut templates);
    let security_dir = Path::new("resources/security-views");
    collect(security_dir, "@Security", &mut templates);
    templates.sort();
    let module =
        compiler::compile_set(&environment, &templates).unwrap_or_else(|e| panic!("views: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("views.rs"),
        module,
    )
    .unwrap();
    view_files("view_files.rs", dir);
    view_files("security_view_files.rs", security_dir);
}

/// Writes `output`: `FILES`, each view file (the templates and the files
/// they read with `source()`) by its path under `dir`, with its bytes, for
/// the views embedded under `vendor://`.
fn view_files(output: &str, dir: &Path) {
    let mut files = Vec::new();
    collect_files(dir, "", &mut files);
    files.sort();
    let root = fs::canonicalize(dir).unwrap();
    let mut entries = String::new();
    for name in &files {
        let path = root.join(name);
        writeln!(
            entries,
            "    ({name:?}, include_bytes!({:?})),",
            path.to_string_lossy()
        )
        .unwrap();
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(output),
        format!("pub(crate) const FILES: &[(&str, &[u8])] = &[\n{entries}];\n"),
    )
    .unwrap();
}

/// The view files under `dir`, by their path after `prefix`.
fn collect_files(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        let name = if prefix.is_empty() {
            file_name
        } else {
            format!("{prefix}/{file_name}")
        };
        if path.is_dir() {
            collect_files(&path, &name, out);
        } else if path.extension().is_some_and(|e| {
            ["twig", "svg", "js"]
                .iter()
                .any(|x| e.eq_ignore_ascii_case(x))
        }) {
            out.push(name);
        }
    }
}

/// The files under `dir`, named by their path after `prefix`.
fn collect(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}/{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            collect(&path, &name, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("twig") || e.eq_ignore_ascii_case("svg"))
        {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}
