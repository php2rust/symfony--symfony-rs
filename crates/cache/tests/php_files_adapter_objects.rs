//! Values with objects in the PHP-file pools: `VarExporter::export()`
//! writes them as `\deepclone_from_array(...)` code, which the pools read
//! back (`stdClass` here; other classes describe themselves to
//! symfony-var-exporter's `deep_clone`). Not upstream tests: upstream's
//! pool tests store objects through the same code.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_cache::value_wrapper::{Packed, ValueWrapper};
use php2rs_rustfony_cache::{NullAdapter, PhpArrayAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_var_exporter::VarExporter;

use crate::adapter_test_case::{Case, PhpFilesCase, create_cache_pool};

fn value() -> Value {
    Value::Array(php_array![
        "icon" => StdClass::object(php_array!["svg" => "<path/>", "attributes" => php_array!["a" => "b"]]),
        "n" => 1,
    ])
}

fn exported(value: &Value) -> String {
    VarExporter::export(value).unwrap()
}

fn stores_objects<C: Case>() {
    let pool = create_cache_pool::<C>("objects");
    let mut item = pool.cache.get_item(b"foo").unwrap();
    item.set(value());
    assert!(pool.cache.save(&item));

    let item = pool.cache.get_item(b"foo").unwrap();
    assert!(item.is_hit(), "{}", C::LABEL);
    assert_eq!(exported(&item.get()), exported(&value()));
}

#[test]
fn php_files_adapter_stores_objects() {
    stores_objects::<PhpFilesCase<false>>();
    stores_objects::<PhpFilesCase<true>>();
}

#[test]
fn a_wrapper_can_hold_objects() {
    let wrapper = ValueWrapper::new(value(), php_array!["expiry" => 1_700_000_000]);
    // the class name, "\xA9", is not UTF-8
    let code = wrapper.export().unwrap();
    let mut parser = symfony_var_exporter::php_file::Parser::new(&code);
    let payload = parser.deepclone_payload().unwrap().unwrap();
    let Some(Packed::Wrapped(back)) = ValueWrapper::from_deepclone_array(&payload) else {
        panic!("a wrapper: {}", String::from_utf8_lossy(&code));
    };
    assert_eq!(exported(&back.value), exported(&value()));
    assert_eq!(back.metadata, wrapper.metadata);
}

#[test]
fn php_array_adapter_warms_up_objects() {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-php-array-objects-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = format!("{}/values.php", dir.display());
    let adapter = PhpArrayAdapter::new(file.clone(), NullAdapter::new());
    adapter
        .warm_up(&php_array!["foo" => value(), "bar" => "baz"])
        .unwrap();

    let source = std::fs::read_to_string(&file).unwrap();
    assert!(
        source.contains("implements \\Symfony\\Component\\Cache\\Traits\\CachedValueInterface"),
        "{source}"
    );
    let fresh = PhpArrayAdapter::new(file, NullAdapter::new());
    let item = fresh.get_item(b"foo").unwrap();
    assert!(item.is_hit());
    assert_eq!(exported(&item.get()), exported(&value()));
    assert_eq!(fresh.get_item(b"bar").unwrap().get(), Value::from("baz"));
    let _ = std::fs::remove_dir_all(&dir);
}
