//! DelegatingLoaderTest.php at symfony/config v8.2.2. Names and
//! assertions are PHPUnit's; a mock's `expects($this->once())` is checked
//! on its call counts. The last two tests are the port's own.
//!
//! Upstream: symfony/config Tests/Loader/DelegatingLoaderTest.php

use std::sync::Arc;

use common::loaders::MockLoader;
use common::{TestResult, expect_class};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_config::Class;
use php2rs_rustfony_config::loader::{DelegatingLoader, LoaderInterface, LoaderResolver};

use crate::common;

fn same<T: ?Sized, U: ?Sized>(a: &Arc<T>, b: &Arc<U>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

#[test]
fn testConstructor() {
    let _ = DelegatingLoader::new(LoaderResolver::new(vec![]));
    // __construct() takes a loader resolver as its first argument
}

#[test]
fn testGetSetResolver() -> TestResult {
    let resolver = LoaderResolver::new(vec![]);
    let loader = DelegatingLoader::new(resolver.clone());
    assert!(
        same(&resolver, &loader.get_resolver()?),
        "->getResolver() gets the resolver loader"
    );
    let resolver = LoaderResolver::new(vec![]);
    loader.set_resolver(resolver.clone());
    assert!(
        same(&resolver, &loader.get_resolver()?),
        "->setResolver() sets the resolver loader"
    );
    Ok(())
}

#[test]
fn testSupports() {
    let loader1 = MockLoader::new(true, Value::Null);
    let loader = DelegatingLoader::new(LoaderResolver::new(vec![loader1.clone()]));
    assert!(
        loader.supports(&Value::string("foo.xml"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert_eq!(1, loader1.supports_count());

    let loader1 = MockLoader::new(false, Value::Null);
    let loader = DelegatingLoader::new(LoaderResolver::new(vec![loader1.clone()]));
    assert!(
        !loader.supports(&Value::string("foo.foo"), None),
        "->supports() returns false if the resource is not loadable"
    );
    assert_eq!(1, loader1.supports_count());
}

#[test]
fn testLoad() -> TestResult {
    let mock = MockLoader::new(true, Value::Null);
    let resolver = LoaderResolver::new(vec![mock.clone()]);
    let loader = DelegatingLoader::new(resolver);

    loader.load(&Value::string("foo"), None)?;
    assert_eq!(1, mock.supports_count());
    assert_eq!(1, mock.loads().len());
    Ok(())
}

#[test]
fn testLoadThrowsAnExceptionIfTheResourceCannotBeLoaded() {
    let mock = MockLoader::new(false, Value::Null);
    let resolver = LoaderResolver::new(vec![mock.clone()]);
    let loader = DelegatingLoader::new(resolver);

    expect_class(loader.load(&Value::string("foo"), None), Class::LoaderLoad);
    assert_eq!(1, mock.supports_count());
}

/// The resolver and its loaders hold each other: PHP's cycle collector
/// frees them with the delegating loader.
#[test]
fn a_dropped_loader_frees_the_resolver_and_its_loaders() {
    let mock = MockLoader::new(true, Value::Null);
    let resolver = LoaderResolver::new(vec![mock.clone(), MockLoader::stub()]);
    let (weak_mock, weak_resolver) = (Arc::downgrade(&mock), Arc::downgrade(&resolver));
    let loader = DelegatingLoader::new(resolver);
    drop(mock);
    assert!(loader.supports(&Value::string("foo"), None));

    drop(loader);

    assert!(weak_mock.upgrade().is_none());
    assert!(weak_resolver.upgrade().is_none());
}

/// A resolver, or a loader of it, that is still held keeps the others.
#[test]
fn a_dropped_loader_keeps_what_is_still_held() -> TestResult {
    let resolver = LoaderResolver::new(vec![MockLoader::stub()]);
    drop(DelegatingLoader::new(resolver.clone()));
    assert_eq!(1, resolver.get_loaders().len());

    let mock = MockLoader::new(true, Value::Null);
    drop(DelegatingLoader::new(LoaderResolver::new(vec![
        mock.clone(),
        MockLoader::stub(),
    ])));
    let resolver = mock.get_resolver()?;
    assert!(resolver.resolve(&Value::string("foo"), None).is_some());
    Ok(())
}
