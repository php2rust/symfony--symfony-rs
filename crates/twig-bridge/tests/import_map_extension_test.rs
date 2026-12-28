//! Port of Symfony\Bridge\Twig\Tests\Extension\ImportMapExtensionTest.php.
//!
//! Adapted where PHP has something Rust has not: Twig-rs compiles
//! templates to Rust at build time, so `{{ importmap("application") }}`
//! is the runtime's `importmap()` that the function calls (the function
//! is `is_safe` `html`, so Twig does not escape its output). The mocked
//! renderer is a struct that records its calls.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/ImportMapExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the test reads the calls of the renderer the runtime owns (Rc)"
)]

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_twig_bridge::extension::import_map_extension::ImportMapRendering;
use symfony_twig_bridge::extension::{ImportMapExtension, ImportMapRuntime};
use twig::error::Error;
use twig::extension::Extension;

/// The mocked `ImportMapRenderer`: its calls, and what it returns.
struct Renderer {
    calls: Rc<RefCell<Vec<Vec<Vec<u8>>>>>,
    expected: &'static str,
}

impl ImportMapRendering for Renderer {
    fn render(&self, entry_point: &[&[u8]], _: &PhpArray) -> Result<Vec<u8>, Error> {
        self.calls
            .borrow_mut()
            .push(entry_point.iter().map(|e| e.to_vec()).collect());
        Ok(self.expected.as_bytes().to_vec())
    }
}

#[test]
fn testItRendersTheImportmap() {
    let extension = ImportMapExtension;
    let function = extension
        .functions()
        .into_iter()
        .find(|f| f.name() == b"importmap")
        .expect("importmap()");
    assert_eq!(
        Some("[Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime, importmap]"),
        function.callable()
    );

    let expected = "<script type=\"importmap\">{ \"imports\": {}}</script>";
    let calls = Rc::new(RefCell::new(Vec::new()));
    let runtime = ImportMapRuntime::new(Box::new(Renderer {
        calls: Rc::clone(&calls),
        expected,
    }));

    let rendered = runtime
        .importmap(&Value::from("application"), &PhpArray::new())
        .unwrap();

    assert_eq!(expected, rendered.to_string_lossy());
    assert_eq!(vec![vec![b"application".to_vec()]], *calls.borrow());
}
