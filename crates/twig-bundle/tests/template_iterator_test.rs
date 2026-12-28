//! Port of Symfony\Bundle\TwigBundle\Tests\TemplateIteratorTest.php.
//!
//! The kernel and bundle stubs are PHP objects answering the methods the
//! iterator calls: `getBundles()`, and `getName()` / `getPath()`.
//!
//! Upstream: symfony/twig-bundle Tests/TemplateIteratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_twig_bundle::TemplateIterator;

/// `__DIR__`: upstream's `Tests`, `None` when `upstream/` is not fetched.
fn dir() -> Option<String> {
    let manifest = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let workspace = manifest.strip_suffix("/crates/twig-bundle")?;
    let dir = format!("{workspace}/upstream/symfony/twig-bundle/Tests");
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/symfony/twig-bundle is not fetched");
        None
    }
}

/// `$this->createStub(BundleInterface::class)`, with `getName()` and
/// `getPath()`.
#[derive(Debug)]
struct BundleStub {
    name: String,
    path: String,
}

impl PhpObject for BundleStub {
    fn class(&self) -> &'static str {
        "MockObject_BundleInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "getName" => Some(Ok(Value::from(self.name.as_str()))),
            "getPath" => Some(Ok(Value::from(self.path.as_str()))),
            _ => None,
        }
    }
}

/// `$this->createStub(Kernel::class)`: `getBundles()` gives `bundles`
/// (a stub's default for an array return type is `[]`).
#[derive(Debug)]
struct KernelStub {
    bundles: Vec<Value>,
}

impl PhpObject for KernelStub {
    fn class(&self) -> &'static str {
        "MockObject_Kernel"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getBundles").then(|| Ok(Value::Array(PhpArray::list(self.bundles.clone()))))
    }
}

fn kernel(bundles: Vec<Value>) -> Value {
    Value::Object(Arc::new(KernelStub { bundles }))
}

/// Removes a directory when dropped.
struct RemovedOnDrop(std::path::PathBuf);

impl Drop for RemovedOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `createKernelMock()`.
fn create_kernel_mock(dir: &str) -> Value {
    kernel(vec![Value::Object(Arc::new(BundleStub {
        name: "BarBundle".to_owned(),
        path: format!("{dir}/Fixtures/templates/BarBundle"),
    }))])
}

fn foo_paths(dir: &str) -> PhpArray {
    php2rs_compatibility_tools::value::php_array![format!("{dir}/Fixtures/templates/Foo") => "Foo"]
}

#[test]
fn testGetIterator() {
    let Some(dir) = dir() else { return };
    let iterator = TemplateIterator::new(
        create_kernel_mock(&dir),
        foo_paths(&dir),
        Some(format!("{dir}/DependencyInjection/Fixtures/templates")),
        Vec::new(),
        None,
        Vec::new(),
    );

    let mut sorted = iterator.get_iterator().unwrap();
    sorted.sort();
    assert_eq!(
        vec![
            "@!Bar/index.html.twig",
            "@Bar/index.html.twig",
            "@Bar/layout.html.twig",
            "@Foo/index.html.twig",
            "@Foo/not-twig.js",
            "layout.html.twig",
        ],
        sorted
    );
}

#[test]
fn testGetIteratorWithFileNameFilter() {
    let Some(dir) = dir() else { return };
    let iterator = TemplateIterator::new(
        create_kernel_mock(&dir),
        foo_paths(&dir),
        Some(format!("{dir}/DependencyInjection/Fixtures/templates")),
        vec!["*.twig".to_owned()],
        None,
        Vec::new(),
    );

    let mut sorted = iterator.get_iterator().unwrap();
    sorted.sort();
    assert_eq!(
        vec![
            "@!Bar/index.html.twig",
            "@Bar/index.html.twig",
            "@Bar/layout.html.twig",
            "@Foo/index.html.twig",
            "layout.html.twig",
        ],
        sorted
    );
}

#[test]
fn testGetIteratorListsTemplatesSortedByName() {
    let dir = std::env::temp_dir().join(format!(
        "sf_template_iterator_{:08x}",
        std::process::id() ^ 0x5f37_59df
    ));
    std::fs::create_dir(&dir).unwrap();
    // finally: removes the directory, also when an assertion fails
    let _removed = RemovedOnDrop(dir.clone());

    for letter in ('a'..='j').rev() {
        std::fs::write(dir.join(format!("{letter}.html.twig")), b"").unwrap();
    }

    let iterator = TemplateIterator::new(
        kernel(Vec::new()),
        PhpArray::new(),
        Some(dir.to_string_lossy().replace('\\', "/")),
        Vec::new(),
        None,
        Vec::new(),
    );

    assert_eq!(
        ('a'..='j')
            .map(|letter| format!("{letter}.html.twig"))
            .collect::<Vec<_>>(),
        iterator.get_iterator().unwrap()
    );
}

/// `new TemplateIterator($kernel, [$formThemesPath => null], $templates,
/// [], $formThemesPath, $formThemes)`: `with_path` says whether the path
/// of the form themes is given.
fn form_themes(dir: &str, with_path: bool) -> TemplateIterator {
    let path = format!("{dir}/Fixtures/templates/FormThemes/Form");
    TemplateIterator::new(
        kernel(Vec::new()),
        php2rs_compatibility_tools::value::php_array![path.as_str() => Value::Null],
        Some(format!("{dir}/Fixtures/templates/FormThemes/templates")),
        Vec::new(),
        with_path.then_some(path),
        vec![
            "form_div_layout.html.twig".to_owned(),
            "configured_layout.html.twig".to_owned(),
        ],
    )
}

#[test]
fn testGetIteratorListsReachableFormThemes() {
    let Some(dir) = dir() else { return };
    let mut sorted = form_themes(&dir, true).get_iterator().unwrap();
    sorted.sort();
    assert_eq!(
        vec![
            "configured_layout.html.twig",
            "form.html.twig",
            "form_div_layout.html.twig",
            "grandparent_layout.html.twig",
            "named_layout.html.twig",
            "parent_layout.html.twig",
        ],
        sorted
    );
}

#[test]
fn testGetIteratorListsAllFormThemesWithoutFormThemesPath() {
    let Some(dir) = dir() else { return };
    let mut sorted = form_themes(&dir, false).get_iterator().unwrap();
    sorted.sort();
    assert_eq!(
        vec![
            "configured_layout.html.twig",
            "form.html.twig",
            "form_div_layout.html.twig",
            "grandparent_layout.html.twig",
            "named_layout.html.twig",
            "parent_layout.html.twig",
            "unused_layout.html.twig",
            "unused_parent_layout.html.twig",
        ],
        sorted
    );
}

/// `getIterator()` through the class registry, as the container builds
/// `twig.template_iterator`: the kernel's own `getBundles()`, and each
/// bundle's `getName()` / `getPath()`, are method calls.
#[test]
fn the_registry_constructs_it_and_php_calls_get_iterator() {
    let Some(dir) = dir() else { return };
    let mut registry = symfony_dependency_injection::class_metadata::ClassRegistry::new();
    php2rs_rustfony_twig_bundle::register_classes(&mut registry);
    let class = registry
        .class(php2rs_rustfony_twig_bundle::TEMPLATE_ITERATOR)
        .unwrap();
    let iterator = class
        .constructor
        .as_ref()
        .unwrap()
        .call(&php2rs_compatibility_tools::value::php_array![
            create_kernel_mock(&dir),
            Value::Array(foo_paths(&dir)),
            Value::Null,
            php2rs_compatibility_tools::value::php_array!["*.js"],
        ])
        .unwrap();
    let Value::Object(object) = iterator else {
        panic!("not an object")
    };
    assert_eq!(
        Value::Array(php2rs_compatibility_tools::value::php_array![
            "@Foo/not-twig.js"
        ]),
        object.call_method("getIterator", &[]).unwrap().unwrap()
    );
}
