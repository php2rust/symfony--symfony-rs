//! MongoDbAdapterDsnTest.php at symfony/cache.
//! `testOptionsAreNotExposedInTrace` is `n/a`: a Rust error has no trace
//! with arguments, but the options must not be in the debug output. An option that is `null` is one that is not set.
//!
//! Upstream: symfony/cache Tests/Adapter/MongoDbAdapterDsnTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::mongo_db_adapter::{
    Mongo, MongoDbAdapter, Options, create_connection, parse_dsn,
};
use rstest::rstest;
use symfony_php_mongodb::{
    ClientInterface, ClientOptions, CollectionInterface, Manager, add_driver_info,
};

fn options(database: &str, collection: &str) -> Options {
    Options {
        database: Some(database.to_owned()),
        collection: Some(collection.to_owned()),
        ..Options::default()
    }
}

#[rstest]
#[case::database_from_path_collection_from_query(
    "mongodb://localhost/mydb?collection=cache",
    Options::default(),
    ["mydb", "cache", "", "mongodb://localhost/mydb"]
)]
#[case::default_collection_when_only_the_database_is_given(
    "mongodb://localhost/mydb",
    Options::default(),
    ["mydb", "cache_items", "", "mongodb://localhost/mydb"]
)]
#[case::database_path_61pp(
    "mongodb://localhost/%61pp",
    Options::default(),
    ["app", "cache_items", "", "mongodb://localhost/%61pp"]
)]
#[case::database_path_2561pp(
    "mongodb://localhost/%2561pp",
    Options::default(),
    ["%61pp", "cache_items", "", "mongodb://localhost/%2561pp"]
)]
#[case::database_path_0(
    "mongodb://localhost/0",
    Options::default(),
    ["0", "cache_items", "", "mongodb://localhost/0"]
)]
#[case::database_path_30(
    "mongodb://localhost/%30",
    Options::default(),
    ["0", "cache_items", "", "mongodb://localhost/%30"]
)]
#[case::default_database_and_collection_when_the_dsn_carries_neither(
    "mongodb://localhost",
    Options::default(),
    ["app", "cache_items", "", "mongodb://localhost"]
)]
#[case::multiple_hosts_with_ports(
    "mongodb://host1:27017,host2:27017/app?retryWrites=true&collection=cache",
    Options::default(),
    ["app", "cache", "", "mongodb://host1:27017,host2:27017/app?retryWrites=true"]
)]
#[case::multiple_hosts_without_ports(
    "mongodb://host1,host2/app?collection=cache",
    Options::default(),
    ["app", "cache", "", "mongodb://host1,host2/app"]
)]
#[case::multiple_hosts_with_credentials_and_uri_options(
    "mongodb://user:pass@host1:27017,host2:27017/app?retryWrites=true&collection=cache",
    Options::default(),
    ["app", "cache", "", "mongodb://user:pass@host1:27017,host2:27017/app?retryWrites=true"]
)]
#[case::percent_encoded_database_in_the_path(
    "mongodb://localhost/my%2Ddb",
    Options::default(),
    ["my-db", "cache_items", "", "mongodb://localhost/my%2Ddb"]
)]
#[case::database_named_zero(
    "mongodb://localhost/0",
    Options::default(),
    ["0", "cache_items", "", "mongodb://localhost/0"]
)]
#[case::question_mark_in_a_value(
    "mongodb://localhost/app?collection=cache&appName=a?b",
    Options::default(),
    ["app", "cache", "", "mongodb://localhost/app?appName=a?b"]
)]
#[case::database_from_the_path_takes_precedence_over_the_query(
    "mongodb://localhost/path_db?database=query_db&collection=cache",
    Options::default(),
    ["path_db", "cache", "", "mongodb://localhost/path_db"]
)]
#[case::fragment_is_kept_out_of_the_options_and_in_the_uri(
    "mongodb://localhost/app?collection=cache#frag",
    Options::default(),
    ["app", "cache", "", "mongodb://localhost/app#frag"]
)]
#[case::namespace_read_from_the_query(
    "mongodb://user:pass@host:27017/db_name?collection=cache&namespace=thecacheprefix",
    Options::default(),
    ["db_name", "cache", "thecacheprefix", "mongodb://user:pass@host:27017/db_name"]
)]
#[case::other_query_parameters_are_kept_for_the_driver(
    "mongodb://localhost/mydb?collection=cache&replicaSet=rs0",
    Options::default(),
    ["mydb", "cache", "", "mongodb://localhost/mydb?replicaSet=rs0"]
)]
#[case::adapter_options_stripped_from_the_middle_of_the_query(
    "mongodb://localhost/mydb?replicaSet=rs0&collection=cache&namespace=p&readPreference=secondaryPreferred",
    Options::default(),
    ["mydb", "cache", "p", "mongodb://localhost/mydb?replicaSet=rs0&readPreference=secondaryPreferred"]
)]
#[case::options_take_precedence_over_the_dsn(
    "mongodb://localhost/mydb?collection=cache",
    options("from_option", "from_option"),
    ["from_option", "from_option", "", "mongodb://localhost/mydb"]
)]
#[case::null_options_fall_back_to_the_dsn(
    "mongodb://localhost/mydb?collection=cache&namespace=prefix",
    Options::default(),
    ["mydb", "cache", "prefix", "mongodb://localhost/mydb"]
)]
#[case::null_options_fall_back_to_defaults(
    "mongodb://localhost",
    Options::default(),
    ["app", "cache_items", "", "mongodb://localhost"]
)]
#[case::mongodb_srv_scheme(
    "mongodb+srv://localhost/mydb?collection=cache",
    Options::default(),
    ["mydb", "cache", "", "mongodb+srv://localhost/mydb"]
)]
#[case::symfony_options_are_removed_from_the_middle(
    "mongodb://localhost/app?retryWrites=true&namespace=ns&w=majority",
    Options::default(),
    ["app", "cache_items", "ns", "mongodb://localhost/app?retryWrites=true&w=majority"]
)]
#[case::all_symfony_options_are_removed(
    "mongodb://localhost/app?collection=cache&namespace=ns",
    Options::default(),
    ["app", "cache", "ns", "mongodb://localhost/app"]
)]
#[case::repeated_symfony_options_are_all_removed(
    "mongodb://localhost/app?namespace=a&namespace=b&w=1",
    Options::default(),
    ["app", "cache_items", "b", "mongodb://localhost/app?w=1"]
)]
#[case::repeated_uri_options_are_kept_in_order(
    "mongodb://localhost/app?readPreferenceTags=dc:ny&collection=cache&readPreferenceTags=dc:sf",
    Options::default(),
    ["app", "cache", "", "mongodb://localhost/app?readPreferenceTags=dc:ny&readPreferenceTags=dc:sf"]
)]
#[case::encoded_ampersand_in_a_value_is_kept(
    "mongodb://localhost/app?appName=my%26app&collection=cache&w=majority",
    Options::default(),
    ["app", "cache", "", "mongodb://localhost/app?appName=my%26app&w=majority"]
)]
#[case::equals_sign_in_a_value_is_kept(
    "mongodb://localhost/app?appName=a=b&collection=cache",
    Options::default(),
    ["app", "cache", "", "mongodb://localhost/app?appName=a=b"]
)]
fn testParseDsn(#[case] dsn: &str, #[case] options: Options, #[case] expected: [&str; 4]) {
    let (parsed, uri) = parse_dsn(dsn, options).unwrap();

    let [database, collection, namespace, expected_uri] = expected;
    assert_eq!(Some(database), parsed.database.as_deref());
    assert_eq!(Some(collection), parsed.collection.as_deref());
    assert_eq!(Some(namespace), parsed.namespace.as_deref());
    assert_eq!(expected_uri, uri);
}

/// The message of the `InvalidArgumentException` that `parseDsn()` throws.
fn rejected(dsn: &str, options: Options) -> String {
    let error = parse_dsn(dsn, options).unwrap_err();
    let e = Exception::of(&*error).expect("a cache exception");
    assert_eq!(Kind::InvalidArgument, e.kind);
    e.message.clone()
}

#[rstest]
#[case::empty_collection_in_the_dsn("mongodb://localhost/app?collection=", Options::default())]
#[case::empty_database_in_the_dsn("mongodb://localhost/app?database=", Options::default())]
#[case::collection_without_value_in_the_dsn(
    "mongodb://localhost/app?collection",
    Options::default()
)]
#[case::empty_collection_option(
    "mongodb://localhost/app",
    Options { collection: Some(String::new()), ..Options::default() }
)]
#[case::empty_database_option(
    "mongodb://localhost/app",
    Options { database: Some(String::new()), ..Options::default() }
)]
fn testEmptyDatabaseOrCollectionIsRejected(#[case] dsn: &str, #[case] options: Options) {
    assert!(rejected(dsn, options).ends_with("must not be empty."));
}

#[rstest]
#[case::last_host_without_port("mongodb://host1:27017,host2/app")]
#[case::question_mark_in_user_information("mongodb://user:p?ss@localhost/app")]
fn testInvalidDsnIsRejected(#[case] dsn: &str) {
    rejected(dsn, Options::default());
}

#[test]
fn testHostListWithoutLastPortIsRejectedWithAHint() {
    assert_eq!(
        "The given MongoDB DSN is invalid. When it lists several hosts, add the port of the last one too.",
        rejected("mongodb://host1:27017,host2/app", Options::default())
    );
}

#[test]
fn testInvalidDsnWithoutHostListHasNoHint() {
    assert_eq!(
        "The given MongoDB DSN is invalid.",
        rejected(
            "mongodb://user:p?ss@localhost/app?readPreferenceTags=dc:ny,rack:1",
            Options::default()
        )
    );
}

/// The collection of a Rust client has no `typeMap` and no codec.
#[test]
fn testCreateConnectionReturnsConfiguredCollection() {
    // The client connects lazily, so no server is needed to build the collection.
    let collection = create_connection(
        "mongodb://localhost/mydb?collection=cache",
        Options::default(),
    )
    .unwrap();

    assert_eq!("mydb", collection.get_database_name());
    assert_eq!("cache", collection.get_collection_name());
}

/// `addDriverInfo($driverOptions)`.
fn driver_info(driver_options: PhpArray) -> PhpArray {
    add_driver_info(driver_options, "symfony-mongodb-cache", "0.1.0+8.2.3")
}

#[test]
fn testDriverInfoIdentifiesTheAdapter() {
    assert_eq!(
        php_array!["driver" => php_array!["name" => "symfony-mongodb-cache", "version" => "v8.2.3"]],
        driver_info(PhpArray::new())
    );
}

#[test]
fn testDriverInfoKeepsTheOneGivenByTheApplication() {
    let driver = php_array!["name" => "myapp", "version" => "1.2", "platform" => "my platform"];
    let expected = php_array![
        "name" => "symfony-mongodb-cache/myapp",
        "version" => "v8.2.3/1.2",
        "platform" => "my platform",
    ];
    assert_eq!(
        php_array!["driver" => expected],
        driver_info(php_array!["driver" => driver])
    );
}

#[test]
fn testDriverInfoIsNotAccumulatedAcrossCalls() {
    let options = php_array!["driver" => php_array!["name" => "myapp", "version" => "1.2"]];
    assert_eq!(driver_info(options.clone()), driver_info(options));
}

#[test]
fn options_are_not_in_the_debug_output() {
    let options = Options {
        client: ClientOptions {
            uri_options: php_array!["password" => "s3cr3t"],
            driver_options: php_array!["driver" => "s3cr3t"],
        },
        ..Options::default()
    };
    assert!(!format!("{options:?}").contains("s3cr3t"));
    let collection = create_connection("mongodb://localhost", options).unwrap();
    assert!(!format!("{collection:?}").contains("s3cr3t"));
}

#[test]
fn testInvalidScheme() {
    let error = MongoDbAdapter::create(
        Mongo::Dsn("redis://localhost".to_owned()),
        b"",
        0,
        Options::default(),
        None,
        None,
    )
    .unwrap_err();
    let e = Exception::of(&*error).expect("a cache exception");
    assert_eq!(Kind::InvalidArgument, e.kind);
    assert!(
        e.message
            .contains("Expecting \"mongodb://\" or \"mongodb+srv://\".")
    );
}

/// `$this->createMock(Client::class)`.
#[derive(Debug)]
struct ClientMock;

impl ClientInterface for ClientMock {
    fn get_manager(&self) -> Arc<Manager> {
        Arc::new(Manager::new("mongodb://localhost"))
    }
}

/// The database and the collection that the pool asks the client for.
fn collection_of_client(options: Options) -> [String; 2] {
    let pool = MongoDbAdapter::create(
        Mongo::Client(Arc::new(ClientMock)),
        b"",
        0,
        options,
        None,
        None,
    )
    .unwrap();
    let collection = pool.collection();
    [
        collection.get_database_name(),
        collection.get_collection_name(),
    ]
}

#[test]
fn testClientUsesTheDefaultCollection() {
    assert_eq!(
        ["mydb", "cache_items"],
        collection_of_client(Options {
            database: Some("mydb".to_owned()),
            ..Options::default()
        })
        .each_ref()
        .map(String::as_str)
    );
}

#[test]
fn testClientUsesTheDefaultDatabaseAndCollection() {
    assert_eq!(
        ["app", "cache_items"],
        collection_of_client(Options::default())
            .each_ref()
            .map(String::as_str)
    );
}
