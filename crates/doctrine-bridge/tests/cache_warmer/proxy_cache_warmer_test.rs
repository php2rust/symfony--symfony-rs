//! Port of `ProxyCacheWarmerTest`. The entity manager is a real one over
//! in-memory `SQLite`, set up as upstream's stubs are (proxy directory,
//! `AUTOGENERATE_NEVER`, no entity: an empty entity directory). The ORM port generates no proxy
//! file, so the mock's `generateProxyClasses()` call count is not checked.
//!
//! Upstream: symfony/doctrine-bridge Tests/CacheWarmer/ProxyCacheWarmerTest.php

use std::fs;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_doctrine_bridge::cache_warmer::ProxyCacheWarmer;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_persistence::{
    Connection, ConnectionRegistry, ManagerRegistry, ObjectManager, ObjectRepository,
};
use rstest::rstest;

use crate::doctrine_test_helper::create_test_entity_manager;

/// `$this->createStub(ManagerRegistry::class)` whose `getManagers()`
/// returns the one entity manager.
struct StubRegistry {
    manager: Arc<dyn ObjectManager>,
}

impl ConnectionRegistry for StubRegistry {
    fn get_default_connection_name(&self) -> String {
        "default".to_owned()
    }

    fn get_connection(&self, _name: Option<&str>) -> Result<Connection, Thrown> {
        Err(Thrown::new("LogicException", "no connection", 0))
    }

    fn get_connections(&self) -> Result<Vec<(String, Connection)>, Thrown> {
        Ok(Vec::new())
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

impl ManagerRegistry for StubRegistry {
    fn get_default_manager_name(&self) -> String {
        "default".to_owned()
    }

    fn get_manager(&self, _name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        Ok(Arc::clone(&self.manager))
    }

    fn get_managers(&self) -> Result<Vec<(String, Arc<dyn ObjectManager>)>, Thrown> {
        Ok(vec![("default".to_owned(), Arc::clone(&self.manager))])
    }

    fn reset_manager(&self, name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.get_manager(name)
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn get_repository(
        &self,
        _persistent_object: &str,
        _persistent_manager_name: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        Err(Thrown::new("LogicException", "no repository", 0))
    }

    fn get_manager_for_class(
        &self,
        _class: &str,
    ) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        Ok(None)
    }
}

/// `sys_get_temp_dir().'/doctrine_proxy_test_'.uniqid()`.
fn proxy_dir() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}/doctrine_proxy_test_{}_{nanos:x}",
        std::env::temp_dir().to_string_lossy(),
        std::process::id()
    )
}

#[rstest]
fn testWarmUpFiltersNonPhpFiles() {
    let proxy_dir = proxy_dir();
    fs::create_dir_all(&proxy_dir).unwrap();

    // simulate the atomic-write temp file left by ProxyFactory::generateProxyClasses()
    fs::write(format!("{proxy_dir}/__CG__Foo.php"), "<?php // proxy").unwrap();
    fs::write(
        format!("{proxy_dir}/__CG__Foo.php.2eb37f8174836c6595d337b3"),
        "<?php // temp",
    )
    .unwrap();

    // `getAllMetadata()` returns `[]`: the driver's entity directory is
    // empty.
    let entity_dir = format!("{proxy_dir}_entities");
    fs::create_dir_all(&entity_dir).unwrap();
    let configuration = Configuration::new();
    configuration.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(vec![entity_dir.clone()], true).unwrap(),
    ));
    configuration.set_proxy_dir(proxy_dir.as_str());
    configuration.set_auto_generate_proxy_classes(0);
    let em = create_test_entity_manager(Some(configuration));
    let registry = StubRegistry { manager: em };

    let result = ProxyCacheWarmer::new(Arc::new(registry)).warm_up("/cache", None);

    fs::remove_dir_all(&proxy_dir).unwrap();
    fs::remove_dir_all(&entity_dir).unwrap();
    let result = result.unwrap();
    assert_eq!(
        (
            result.contains(&format!("{proxy_dir}/__CG__Foo.php")),
            result.contains(&format!(
                "{proxy_dir}/__CG__Foo.php.2eb37f8174836c6595d337b3"
            )),
        ),
        (true, false),
        "warmUp() must not return atomic-write temp files that do not end in .php"
    );
}
