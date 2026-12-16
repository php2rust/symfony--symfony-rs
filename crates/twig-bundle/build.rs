//! Compiles the template the functional tests' `twig` service renders
//! (`tests/fixtures/functional`: a copy of upstream's
//! `Tests/Functional/templates`), as an application compiles the
//! templates its `twig` service loads, with the extension whose filter it
//! calls: twig-bridge's `YamlExtension` (`yaml_encode`).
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

use symfony_twig_bridge::extension::YamlExtension;
use twig::extension::Extension;
use twig::{Environment, compiler};

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    let dir = Path::new("tests/fixtures/functional");
    println!("cargo:rerun-if-changed={}", dir.display());
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(YamlExtension)];
    let environment = Environment::new(extensions).unwrap();
    let mut templates = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        templates.push((name.into_bytes(), fs::read(&path).unwrap()));
    }
    templates.sort();
    let module = compiler::compile_set(&environment, &templates)
        .unwrap_or_else(|e| panic!("functional: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("functional.rs"),
        module,
    )
    .unwrap();
}
