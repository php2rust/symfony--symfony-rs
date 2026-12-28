//! Compiles the template the functional tests' `twig` service renders
//! (`tests/fixtures/functional`: a copy of upstream's
//! `Tests/Functional/templates`), as an application compiles the
//! templates its `twig` service loads, with the extension whose filter it
//! calls: twig-bridge's `YamlExtension` (`yaml_encode`), and the template
//! `TemplateControllerTest` renders (`tests/fixtures/template_controller`).
//! The other sets are the templates of one functional test each, with the
//! test's extension: `template_route` and `form_themes` are upstream's
//! files, `extension_class` and `lazy_extension` hold the strings upstream
//! gives `createTemplate()`.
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
use std::{env, fs};

use symfony_twig_bridge::extension::{FormExtension, TranslationExtension, YamlExtension};
use twig::extension::Extension;
use twig::util::callable_arguments::Parameter;
use twig::{Environment, TwigCallable, compiler};

/// The callables of a test's extension classes (`tests/functional.rs`,
/// `tests/lazy_extension_test.rs`).
struct TestExtension;

impl Extension for TestExtension {
    fn name(&self) -> &'static str {
        "TestExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter("fun", None)
                .rust("crate::functional::fun", vec![Parameter::required("value")]),
        ]
    }

    fn functions(&self) -> Vec<TwigCallable> {
        [
            "dependency_value",
            "attribute_dependency_value",
            "delegating_dependency_value",
        ]
        .map(|name| {
            TwigCallable::function(name, None)
                .rust(&format!("crate::lazy_extension_test::{name}"), Vec::new())
        })
        .to_vec()
    }
}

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
    compile("functional", vec![Rc::new(YamlExtension)]);
    compile("template_controller", Vec::new());
    compile("template_route", Vec::new());
    compile(
        "form_themes",
        vec![
            Rc::new(FormExtension::new(None)),
            Rc::new(TranslationExtension::new(None)),
        ],
    );
    compile("extension_class", vec![Rc::new(TestExtension)]);
    compile("lazy_extension", vec![Rc::new(TestExtension)]);
}

/// Compiles the templates of `tests/fixtures/<set>` into `<set>.rs`, with
/// `extensions` (what the template's functions are).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile(set: &str, extensions: Vec<Rc<dyn Extension>>) {
    let dir = Path::new("tests/fixtures").join(set);
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut templates = Vec::new();
    read(&dir, "", &mut templates);
    templates.sort();

    let module = compiler::compile_set(&Environment::new(extensions).unwrap(), &templates)
        .unwrap_or_else(|e| panic!("{set}: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{set}.rs")),
        module,
    )
    .unwrap();
}

/// The files under `dir`, named from the set's directory.
fn read(dir: &Path, prefix: &str, templates: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            read(&path, &format!("{name}/"), templates);
        } else {
            templates.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}
