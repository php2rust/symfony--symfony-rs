//! Compiles the templates that `TemplateControllerTest` gives its
//! `ArrayLoader` (`tests/fixtures/template_controller`), as an application
//! compiles the templates its `twig` service loads.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::path::Path;
use std::{env, fs};

use twig::{Environment, compiler};

fn main() {
    let dir = Path::new("tests/fixtures/template_controller");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut templates: Vec<(Vec<u8>, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name.into_bytes(), fs::read(&path).unwrap())
        })
        .collect();
    templates.sort();

    let module = compiler::compile_set(&Environment::new(Vec::new()).unwrap(), &templates)
        .unwrap_or_else(|e| panic!("template_controller: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("template_controller.rs"),
        module,
    )
    .unwrap();
}
