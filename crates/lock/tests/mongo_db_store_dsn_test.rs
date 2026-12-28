//! Upstream: symfony/lock Tests/Store/MongoDbStoreDsnTest.php
//!
//! The private `namespace` and `uri` properties are read with the store's
//! getters. `testCredentialsAreNotExposedInTrace` is n/a: it checks the
//! arguments of PHP's stack trace.

use php2rs_rustfony_lock::store::mongo_db_store::{Mongo, MongoDbStore, MongoDbStoreOptions};

/// `new MongoDbStore($uri, $options)`.
fn store(
    uri: &str,
    options: MongoDbStoreOptions,
) -> php2rs_rustfony_lock::exception::Result<MongoDbStore> {
    MongoDbStore::with_options(Mongo::Uri(uri.to_owned()), options)
}

/// `['database' => $database, 'collection' => $collection]`.
fn options(database: Option<&str>, collection: Option<&str>) -> MongoDbStoreOptions {
    MongoDbStoreOptions {
        database: database.map(str::to_owned),
        collection: collection.map(str::to_owned),
        ..MongoDbStoreOptions::default()
    }
}

#[test]
fn testDatabasePathIsDecoded() {
    let store1 = store(
        "mongodb://localhost/%61pp?authSource=admin&collection=locks",
        options(None, None),
    )
    .unwrap();

    assert_eq!("app.locks", store1.namespace());
    assert_eq!(
        Some("mongodb://localhost/%61pp?authSource=admin"),
        store1.uri()
    );

    let store2 = store(
        "mongodb://localhost/%2561pp?collection=locks",
        options(None, None),
    )
    .unwrap();
    assert_eq!("%61pp.locks", store2.namespace());
    assert_eq!(Some("mongodb://localhost/%2561pp"), store2.uri());
}

#[test]
fn testZeroDatabasePath() {
    let store = store(
        "mongodb://localhost/0?collection=locks",
        options(None, None),
    )
    .unwrap();

    assert_eq!("0.locks", store.namespace());
    assert_eq!(Some("mongodb://localhost/0"), store.uri());
}

#[test]
fn testDatabasePathOverridesOptions() {
    for (path, database) in [("0", "0"), ("%61pp", "app"), ("path_db", "path_db")] {
        let store = store(
            &format!("mongodb://localhost/{path}?collection=locks"),
            options(Some("fallback"), Some("other")),
        )
        .unwrap();

        assert_eq!(format!("{database}.locks"), store.namespace());
    }
}

#[test]
fn testEmptyDatabasePathUsesOptions() {
    for uri in [
        "mongodb://localhost/?collection=locks",
        "mongodb://localhost?collection=locks",
    ] {
        let store = store(uri, options(Some("fallback"), None)).unwrap();

        assert_eq!("fallback.locks", store.namespace(), "{uri}");
    }
}

#[test]
fn testMissingDatabaseRequiresAnOption() {
    let e = store("mongodb://localhost/?collection=locks", options(None, None)).unwrap_err();

    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert!(
        e.message()
            .contains("requires the \"database\" in the URI path or option"),
        "{}",
        e.message()
    );
}

#[test]
fn testInvalidUriIsNotExposedInExceptionMessage() {
    for uri in [
        "mongo://user:s3cr3t@localhost/app?collection=locks",
        "mongodb://user:s3cr3t@localhost:999999/app?collection=locks",
    ] {
        let e = store(uri, options(None, None)).expect_err("An exception should have been thrown.");
        assert!(
            e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
            "{e:?}"
        );
        assert!(!e.message().contains("s3cr3t"), "{}", e.message());
    }
}
