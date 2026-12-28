//! Port of Tests/DependencyInjection/ConfigurationTest.php.
//!
//! Upstream: symfony/key-management Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_key_management::bundle::KeyManagementBundle;
use rstest::rstest;
use symfony_bundle_test::{assert_invalid_configuration, process as process_configs};
use symfony_config::Error;
use symfony_config::definition::array_shape_generator::ArrayShapeGenerator;
use symfony_config::definition::configuration::Configuration;
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_dependency_injection::bundle_support::config;

fn try_process(config: impl Into<Value>) -> Result<PhpArray, Error> {
    process_configs(KeyManagementBundle, "key_management", vec![config.into()])
}

/// `$this->process($config)`.
#[track_caller]
fn process(config: impl Into<Value>) -> Value {
    Value::Array(try_process(config).unwrap_or_else(|e| panic!("{e}")))
}

/// `$config[$keys[0]][$keys[1]]...`.
fn at(config: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .fold(config.clone(), |value, key| config::at(&value, key).clone())
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        Value::Array(php_array![
            "enabled" => true,
            "default_client" => Value::Null,
            "clients" => PhpArray::new(),
        ]),
        process(PhpArray::new())
    );
}

#[test]
fn testADsnAtTheRootIsTheDefaultClient() {
    let config = process("sodium://?keys[app]=AAAA");
    assert_eq!(
        Value::Array(php_array![
            "default" => php_array![
                "dsn" => "sodium://?keys[app]=AAAA",
                "members" => PhpArray::new(),
                "retired" => PhpArray::new(),
            ],
        ]),
        at(&config, &["clients"])
    );
    assert_eq!(Value::Bool(true), at(&config, &["enabled"]));
}

#[test]
fn testADsnAsTheClientsIsTheDefaultClient() {
    let config = process(php_array![
        "clients" => "sodium://?keys[app]=AAAA",
        "enabled" => false,
    ]);
    assert_eq!(
        Value::Array(php_array![
            "default" => php_array![
                "dsn" => "sodium://?keys[app]=AAAA",
                "members" => PhpArray::new(),
                "retired" => PhpArray::new(),
            ],
        ]),
        at(&config, &["clients"])
    );
    assert_eq!(Value::Bool(false), at(&config, &["enabled"]));
}

#[test]
fn testAClientCanBeTheMembersOfACompositeOne() {
    let config = process(php_array![
        "clients" => php_array![
            "aws" => "aws-kms://default",
            "azure" => "azure-keyvault://default",
            "main" => php_array![
                "members" => php_array![
                    "aws" => Value::Null,
                    "azure" => "https://vault.azure.net/keys/app",
                ],
            ],
        ],
    ]);
    assert_eq!(
        Value::Array(php_array![
            "members" => php_array![
                "aws" => Value::Null,
                "azure" => "https://vault.azure.net/keys/app",
            ],
            "retired" => PhpArray::new(),
        ]),
        at(&config, &["clients", "main"])
    );
    assert_eq!(
        Value::Array(php_array![
            "dsn" => "aws-kms://default",
            "members" => PhpArray::new(),
            "retired" => PhpArray::new(),
        ]),
        at(&config, &["clients", "aws"])
    );
}

#[test]
fn testACompositeCanListFormerMembersForReadsOnly() {
    let config = process(php_array![
        "clients" => php_array![
            "old" => "aws-kms://default",
            "new" => "aws-kms://default",
            "main" => php_array![
                "members" => php_array!["new" => Value::Null],
                "retired" => php_array!["old"],
            ],
        ],
    ]);
    assert_eq!(
        Value::Array(php_array![
            "members" => php_array!["new" => Value::Null],
            "retired" => php_array!["old"],
        ]),
        at(&config, &["clients", "main"])
    );
}

#[test]
fn testADsnCannotListRetiredMembers() {
    assert_invalid_configuration(
        "A KMS client with a DSN cannot have retired members.",
        try_process(php_array![
            "clients" => php_array![
                "main" => php_array![
                    "dsn" => "aws-kms://default",
                    "retired" => php_array!["old"],
                ],
            ],
        ]),
    );
}

#[test]
fn testAClientIsADsnOrMembersNotBoth() {
    assert_invalid_configuration(
        "A KMS client is either a DSN or the members of a composite client, not both nor neither.",
        try_process(php_array![
            "clients" => php_array![
                "main" => php_array![
                    "dsn" => "aws-kms://default",
                    "members" => php_array!["aws" => Value::Null],
                ],
            ],
        ]),
    );
}

#[test]
fn testAClientIsADsnOrMembersNotNeither() {
    assert_invalid_configuration(
        "A KMS client is either a DSN or the members of a composite client, not both nor neither.",
        try_process(php_array![
            "clients" => php_array!["main" => php_array!["members" => PhpArray::new()]],
        ]),
    );
}

#[test]
fn testACompositeClientCannotBeItsOwnMember() {
    assert_invalid_configuration(
        "The composite KMS client \"main\" cannot be a member of itself.",
        try_process(php_array![
            "clients" => php_array![
                "main" => php_array![
                    "members" => php_array!["main" => Value::Null, "aws" => Value::Null],
                ],
            ],
        ]),
    );
}

#[test]
fn testACompositeClientCannotRetireItself() {
    assert_invalid_configuration(
        "The composite KMS client \"main\" cannot be a retired member of itself.",
        try_process(php_array![
            "clients" => php_array![
                "aws" => "aws-kms://default",
                "main" => php_array![
                    "members" => php_array!["aws" => Value::Null],
                    "retired" => php_array!["main"],
                ],
            ],
        ]),
    );
}

#[test]
fn testACompositeClientCannotRetireAnActiveMember() {
    assert_invalid_configuration(
        "The KMS client \"old\" cannot be both an active and a retired member of the composite KMS client \"main\".",
        try_process(php_array![
            "clients" => php_array![
                "old" => "aws-kms://default",
                "main" => php_array![
                    "members" => php_array!["old" => Value::Null],
                    "retired" => php_array!["old"],
                ],
            ],
        ]),
    );
}

#[test]
fn testARetiredMemberIsListedOnce() {
    assert_invalid_configuration(
        "The retired members of a composite KMS client are listed once each, got [\"old\",\"old\"].",
        try_process(php_array![
            "clients" => php_array![
                "old" => "aws-kms://default",
                "new" => "aws-kms://default",
                "main" => php_array![
                    "members" => php_array!["new" => Value::Null],
                    "retired" => php_array!["old", "old"],
                ],
            ],
        ]),
    );
}

#[test]
fn testTheRetiredMembersAreAList() {
    assert_invalid_configuration(
        "The retired members of a composite KMS client are a list of names, got {\"alias\":\"old\"}.",
        try_process(php_array![
            "clients" => php_array![
                "old" => "aws-kms://default",
                "new" => "aws-kms://default",
                "main" => php_array![
                    "members" => php_array!["new" => Value::Null],
                    "retired" => php_array!["alias" => "old"],
                ],
            ],
        ]),
    );
}

#[test]
fn testAClientNameMustBeAName() {
    assert_invalid_configuration(
        "The KMS client name \"0\" is invalid",
        try_process(php_array!["clients" => php_array!["sodium://?keys[app]=AAAA"]]),
    );
}

#[test]
fn testADsnMustBeAString() {
    assert_invalid_configuration(
        "Invalid type for path \"key_management.clients.app.dsn\". Expected \"string\", but got \"int\".",
        try_process(php_array!["clients" => php_array!["app" => php_array!["dsn" => 5]]]),
    );
}

#[test]
fn testAnEmptyDsnIsRefused() {
    assert_invalid_configuration(
        "key_management.clients.app",
        try_process(php_array!["clients" => php_array!["app" => ""]]),
    );
}

#[test]
fn testTheStoreDefaults() {
    let config = process(php_array![
        "store" => php_array!["client" => "app", "key_id" => "alias/app-key"],
    ]);
    assert_eq!(
        Value::Array(php_array![
            "client" => "app",
            "key_id" => "alias/app-key",
            "connection" => "doctrine.dbal.default_connection",
            "allowed_clients" => PhpArray::new(),
            "secret" => PhpArray::new(),
            "table" => "key_management_data_keys",
            "read_self_contained" => false,
            "bind_wrapping_context" => false,
            "max_age" => 2_592_000,
        ]),
        at(&config, &["store"])
    );
}

#[test]
fn testTheStoreNeedsAKeyId() {
    assert_invalid_configuration(
        "The child config \"key_id\" under \"key_management.store\" must be configured",
        try_process(php_array!["store" => php_array!["client" => "app"]]),
    );
}

#[test]
fn testTheStoreClientIsOptional() {
    let config = process(php_array!["store" => php_array!["key_id" => "alias/app-key"]]);
    assert_eq!(Value::Null, at(&config, &["store", "client"]));
}

#[test]
fn testANullMaxAgeNeverRetiresTheCurrentKey() {
    let config = process(php_array![
        "store" => php_array![
            "client" => "app",
            "key_id" => "k",
            "max_age" => Value::Null,
        ],
    ]);
    assert_eq!(Value::Null, at(&config, &["store", "max_age"]));
}

#[test]
fn testANegativeMaxAgeIsRefused() {
    assert_invalid_configuration(
        "key_management.store.max_age",
        try_process(php_array![
            "store" => php_array!["client" => "app", "key_id" => "k", "max_age" => -1],
        ]),
    );
}

#[test]
fn testANonIntegerMaxAgeIsRefused() {
    assert_invalid_configuration(
        "key_management.store.max_age",
        try_process(php_array![
            "store" => php_array!["client" => "app", "key_id" => "k", "max_age" => "3600"],
        ]),
    );
}

#[test]
fn testADoctrineDbalTypeNamesTheTypeItWrapsAndItsKey() {
    let config = process(php_array![
        "doctrine_dbal" => php_array![
            "types" => php_array![
                "encrypted_phone" => php_array!["type" => "string", "key" => "speaker.phone"],
            ],
        ],
    ]);
    assert_eq!(
        Value::Array(php_array![
            "types" => php_array![
                "encrypted_phone" => php_array!["type" => "string", "key" => "speaker.phone"],
            ],
        ]),
        at(&config, &["doctrine_dbal"])
    );
}

#[test]
fn testADoctrineDbalTypeNeedsAKey() {
    assert_invalid_configuration(
        "The child config \"key\" under \"key_management.doctrine_dbal.types.encrypted_phone\" must be configured",
        try_process(php_array![
            "doctrine_dbal" => php_array![
                "types" => php_array!["encrypted_phone" => php_array!["type" => "string"]],
            ],
        ]),
    );
}

#[rstest]
#[case::empty("")]
#[case::integer(123_i64)]
#[case::boolean(true)]
#[case::too_long("x".repeat(256))]
fn testARetiredMemberNameFitsInACiphertext(#[case] name: impl Into<Value>) {
    let new = "aws-kms://default";
    let main = php_array![
        "members" => php_array!["new" => Value::Null],
        "retired" => php_array![name.into()],
    ];
    assert_invalid_configuration(
        "",
        try_process(php_array!["clients" => php_array!["new" => new, "main" => main]]),
    );
}

#[test]
fn testAClientIsDocumentedAsADsnOrItsMembers() {
    use symfony_config::definition::ConfigurationInterface as _;

    let configuration = Configuration::new(Arc::new(KeyManagementBundle), None, "key_management");
    let tree = configuration
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();

    let schema = Value::Array(
        JsonSchemaDumper::default()
            .dump(&tree, &PhpArray::new())
            .unwrap(),
    );
    let clients = at(&first(&at(&schema, &["anyOf"])), &["properties", "clients"]);
    let client = at(&first(&at(&clients, &["anyOf"])), &["additionalProperties"]);
    let any_of = at(&client, &["anyOf"]);
    let string = Value::Array(php_array!["type" => php_array!["string"]]);
    assert!(
        any_of.as_array().unwrap().iter().any(|(_, v)| *v == string),
        "a client is a DSN string"
    );

    let shape = String::from_utf8(ArrayShapeGenerator::generate(&tree).unwrap()).unwrap();
    assert!(
        shape.lines().any(|line| {
            line.split_once("clients?: ")
                .and_then(|(_, rest)| rest.split_once("array<"))
                .is_some_and(|(_, rest)| rest.contains("string|array{"))
        }),
        "or the map of its members: {shape}"
    );
    assert!(
        !shape.contains("...<string, mixed>"),
        "and nothing else: {shape}"
    );
}

#[test]
fn testClientNamesAreKeptAsTheyAre() {
    let config = process(php_array!["clients" => php_array![
        "my-kms" => "sodium://?keys[app]=AAAA",
        "Vault" => "hashicorp-vault-transit://t@vault.local:8200/v1/",
    ]]);

    let clients = at(&config, &["clients"]);
    let names: Vec<Key> = clients
        .as_array()
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(vec![Key::from("my-kms"), Key::from("Vault")], names);
}

/// `$value[0]`.
fn first(value: &Value) -> Value {
    value
        .as_array()
        .unwrap()
        .get(&Key::from(0))
        .unwrap()
        .clone()
}
