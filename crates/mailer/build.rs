//! Compiles the Twig template of `AbstractTransportTest`'s
//! `testRenderedTemplatedEmail` (its `ArrayLoader`: `tpl` is
//! `Some message`), as php2rust's Twig compiles templates ahead of time.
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
    println!("cargo:rerun-if-changed=build.rs");
    let environment = Environment::new(Vec::new()).unwrap();
    let sources = [(b"tpl".to_vec(), b"Some message".to_vec())];
    let module = compiler::compile_set_with(&environment, &sources, &[], false)
        .unwrap_or_else(|e| panic!("{e}"));
    let out = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("templated_email_templates.rs"), module).unwrap();
}
