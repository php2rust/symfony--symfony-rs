//! Port of `Tests/Routing/LogoutRouteLoaderTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Routing/LogoutRouteLoaderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_bundle::routing::LogoutRouteLoader;
use rstest::rstest;
use symfony_dependency_injection::config::container_parameters_resource::ContainerParametersResource;
use symfony_routing::route::Route;

#[rstest]
fn testLoad() {
    let logout_paths = vec![
        ("main".to_owned(), "/logout".to_owned()),
        ("admin".to_owned(), "/logout".to_owned()),
    ];

    let loader = LogoutRouteLoader::new(logout_paths, "parameterName");
    let collection = loader.invoke().unwrap();

    assert_eq!(1, collection.count());
    assert_eq!(
        Some(&Route::new("/logout").unwrap()),
        collection.get(b"_logout_main").unwrap()
    );
    assert_eq!(1, collection.aliases().len());
    assert_eq!(
        b"_logout_main".as_slice(),
        collection
            .alias(b"_logout_admin")
            .expect("an alias")
            .id()
            .as_bytes()
    );

    let resources = collection.resources();
    assert_eq!(1, resources.len());

    let resource = resources[0]
        .as_any()
        .and_then(|any| any.downcast_ref::<ContainerParametersResource>())
        .expect("a ContainerParametersResource");
    let mut uris = PhpArray::new();
    uris.insert("main", Value::from("/logout"));
    uris.insert("admin", Value::from("/logout"));
    let mut expected = PhpArray::new();
    expected.insert("parameterName", Value::Array(uris));
    assert_eq!(&expected, resource.get_parameters());
}
