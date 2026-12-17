//! Compiles the templates of the `CodeExtension` tests
//! (`tests/fixtures/code_extension/templates.json`, from upstream's
//! `CodeExtensionTest`) with the extension's filters ([`definition`]).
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

use twig::extension::Extension;
use twig::{Environment, TwigCallable, compiler};

#[path = "src/profiler/code_extension/definition.rs"]
mod definition;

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

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    let root = Path::new("tests/fixtures/code_extension");
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed=src/profiler/code_extension/definition.rs");
    // The icon tests have one case per file (rstest `#[files]`).
    println!("cargo:rerun-if-changed=resources/views");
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
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(CodeExtension)];
    let environment = Environment::new(extensions).unwrap();
    let module = compiler::compile_set(&environment, &sources)
        .unwrap_or_else(|e| panic!("code_extension: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("code_extension_templates.rs"),
        module,
    )
    .unwrap();
}
