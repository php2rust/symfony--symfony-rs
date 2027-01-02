//! DefinitionFileLoaderTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's. `Tests/Fixtures/Loader/node_simple.php` is
//! loaded through its Rust port, registered on the loader under its path;
//! the file is created (empty) in a private directory, so that
//! tests/fixtures, which other tests glob, stays upstream's
//! Tests/Fixtures as they record it.
//!
//! Upstream: symfony/config Tests/Definition/Loader/DefinitionFileLoaderTest.php

use std::sync::Arc;

use common::TestResult;
use common::fs::TempDir;
use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_config::FileLocator;
use php2rs_rustfony_config::definition::builder::TreeBuilder;
use php2rs_rustfony_config::definition::builder::tree_builder::CLASS as TREE_BUILDER;
use php2rs_rustfony_config::definition::loader::{
    DefinitionCallable, DefinitionFile, DefinitionFileLoader,
};
use php2rs_rustfony_config::loader::LoaderInterface;

use crate::common;

/// `Tests/Fixtures/Loader/node_simple.php`.
fn node_simple() -> DefinitionFile {
    DefinitionFile::callable(DefinitionCallable::new(
        &[(Some(TREE_BUILDER), "treeBuilder")],
        |arguments| {
            if let Some(tree_builder) = arguments[0].as_tree_builder() {
                tree_builder
                    .get_root_node()
                    .children()
                    .scalar_node("foo")?
                    .end()
                    .end();
            }
            Ok(())
        },
    ))
}

#[test]
fn testSupports() -> TestResult {
    let loader = DefinitionFileLoader::new(
        TreeBuilder::new("test")?,
        Arc::new(FileLocator::default()),
        None,
    );

    assert!(
        loader.supports(&Value::string("foo.php"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::string("foo.foo"), None),
        "->supports() returns false if the resource is not loadable"
    );
    assert!(
        loader.supports(&Value::string("with_wrong_ext.yml"), Some(b"php")),
        "->supports() returns true if the resource with forced type is loadable"
    );
    Ok(())
}

#[test]
fn testLoad() -> TestResult {
    let tree_builder = TreeBuilder::new("test")?;
    let loader =
        DefinitionFileLoader::new(tree_builder.clone(), Arc::new(FileLocator::default()), None);
    let fixtures = TempDir::new();
    let node_simple_php = fixtures.join("/Fixtures/Loader/node_simple.php");
    std::fs::create_dir_all(common::fs::os(&fixtures.join("/Fixtures/Loader")))?;
    std::fs::write(common::fs::os(&node_simple_php), "")?;
    loader.register(&node_simple_php, node_simple());
    loader.load(&Value::string(node_simple_php), None)?;

    let children = tree_builder.build_tree()?.get_children()?;

    let foo = children.iter().find(|(k, _)| *k == Key::from("foo"));
    assert!(foo.is_some());
    let foo = &foo.ok_or("no foo")?.1;
    assert!(foo.is_base_node());
    assert_eq!(
        b"test.foo".as_slice(),
        foo.get_path().as_bytes(),
        "->load() loads a PHP file resource"
    );
    Ok(())
}
