//! Compiles the bundle
//! templates `BundlePathsTest` renders (`tests/fixtures/bundle_paths`,
//! the code of the Legacy and Modern bundles' `index.html.twig`) and the
//! template `FragmentTest` renders (`tests/fixtures/fragment`, a copy of
//! `app/templates/fragment.html.twig`), as an
//! application compiles the templates its `twig` service loads.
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

use symfony_twig_bridge::extension::http_kernel_extension::HttpKernelExtension;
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
    compile("bundle_paths", Vec::new());
    compile("fragment", vec![Rc::new(HttpKernelExtension)]);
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

    let mut templates: Vec<(Vec<u8>, Vec<u8>)> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name.into_bytes(), fs::read(&path).unwrap())
        })
        .collect();
    templates.sort();

    let module = compiler::compile_set(&Environment::new(extensions).unwrap(), &templates)
        .unwrap_or_else(|e| panic!("{set}: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{set}.rs")),
        module,
    )
    .unwrap();
}
