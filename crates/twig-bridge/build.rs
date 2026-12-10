//! Compiles the templates of the `service` tests
//! (`tests/fixtures/service`), as an application compiles the templates
//! its container's `twig` service loads: the files under `templates/`
//! (main namespace) and `other/` (`@Other`), and the strings the tests
//! give `createTemplate()` (`strings.json`). The environment has the
//! tests' `runtime_value()` function (`tests/service_test.rs`).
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

/// The tests' extension, as the compiler sees it: `runtime_value()`.
struct ServiceTestExtension;

impl Extension for ServiceTestExtension {
    fn name(&self) -> &'static str {
        "ServiceTestExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("runtime_value", None)
                .rust("crate::service_test::runtime_value", Vec::new()),
        ]
    }
}

/// The files under `dir`, as `(prefix + relative name, code)`.
fn templates(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let name = format!("{prefix}{file}");
        if path.is_dir() {
            templates(&path, &format!("{name}/"), out);
        } else {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/service");
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed=build.rs");

    let mut sources = Vec::new();
    templates(&root.join("templates"), "", &mut sources);
    templates(&root.join("other"), "@Other/", &mut sources);
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("strings.json")).unwrap()).unwrap();
    let strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = json["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| (None, code.as_str().unwrap().as_bytes().to_vec()))
        .collect();
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(ServiceTestExtension)];
    let environment = Environment::new(extensions).unwrap();
    let module = compiler::compile_set_with(&environment, &sources, &strings, false)
        .unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("service_templates.rs");
    fs::write(out, module).unwrap();
}
