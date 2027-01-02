//! RedisTraitTest.php at symfony/cache: `RedisTrait::createConnection()`
//! against live servers. The tests skip without a Redis server at
//! `REDIS_HOST`; the ones that need `REDIS_AUTHENTICATED_HOST` (a server
//! with the password `p@ssword`) skip without it, as upstream's do.
//!
//! Upstream: symfony/cache Tests/Traits/RedisTraitTest.php

use std::io::Read as _;

use php2rs_compatibility_tools::php_array;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis::{self, Auth, Redis};
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use predis::Parameters;
use predis::connection::Node;
use rstest::rstest;

use crate::redis_adapter_test::{options, redis_available, redis_host};

/// `getenv('REDIS_AUTHENTICATED_HOST')`, with a note on stderr when the
/// test skips without it.
fn authenticated_host() -> Option<String> {
    let host = std::env::var("REDIS_AUTHENTICATED_HOST").ok();
    if host.is_none() {
        eprintln!("REDIS_AUTHENTICATED_HOST env var is not defined.");
    }
    host
}

/// The value `testPconnectSelectsCorrectDatabase` sets on database 1.
const CACHE_VALUE_ON_DB1: &str = "I should only be on database 1";

fn redis_of(connection: &RedisConnection) -> &Redis {
    connection.as_redis().expect("a \\Redis")
}

#[test]
fn testUrlDecodeParameters() {
    if !redis_available() {
        return;
    }
    let Some(host) = authenticated_host() else {
        return;
    };
    let connection =
        redis_trait::create_connection(&format!("redis://:p%40ssword@{host}"), &PhpArray::new())
            .unwrap();

    assert_eq!(php_redis::REDIS_CLASS, connection.class());
    assert_eq!(
        Some(Auth::Password("p@ssword".to_owned())),
        redis_of(&connection).get_auth().unwrap()
    );
}

/// `testPconnectSelectsCorrectDatabase`: phpredis keeps the database of
/// a pooled persistent connection. Our connections are not pooled, so
/// each `createConnection()` selects its own database.
#[test]
fn testPconnectSelectsCorrectDatabase() {
    if !redis_available() {
        return;
    }
    let dsn = format!("redis://{}", redis_host());

    let cache_key = b"testPconnectSelectsCorrectDatabase";

    // First connect to database 1 and set a value there so we can
    // identify this database:
    let db1 = redis_trait::create_connection(
        &dsn,
        &options(&[("dbindex", Value::Int(1)), ("persistent", Value::Int(1))]),
    )
    .unwrap();
    assert_eq!(php_redis::REDIS_CLASS, db1.class());
    assert_eq!(1, redis_of(&db1).get_db_num().unwrap());
    redis_of(&db1)
        .set(cache_key, CACHE_VALUE_ON_DB1.as_bytes())
        .unwrap();
    assert_eq!(
        Value::from(CACHE_VALUE_ON_DB1),
        redis_of(&db1).get(cache_key).unwrap()
    );

    drop(db1);

    // Now connect to database 0 and see that we do not actually ended up
    // on database 1 by checking the value:
    let db0 = redis_trait::create_connection(
        &dsn,
        &options(&[("dbindex", Value::Int(0)), ("persistent", Value::Int(1))]),
    )
    .unwrap();
    assert_eq!(php_redis::REDIS_CLASS, db0.class());
    assert_eq!(0, redis_of(&db0).get_db_num().unwrap());
    assert_ne!(
        Value::from(CACHE_VALUE_ON_DB1),
        redis_of(&db0).get(cache_key).unwrap()
    );
}

/// `provideDbIndexDsnParameter()`.
#[test]
fn testDbIndexDsnParameter() {
    if !redis_available() {
        return;
    }
    let Some(auth_host) = authenticated_host() else {
        return;
    };
    let host = redis_host();
    for (dsn, expected_db) in [
        (format!("redis://:p%40ssword@{auth_host}"), 0),
        (format!("redis:?host[{host}]"), 0),
        (format!("redis:?host[{host}]&dbindex=1"), 1),
        (format!("redis://:p%40ssword@{auth_host}?dbindex=2"), 2),
        (format!("redis://:p%40ssword@{auth_host}/4"), 4),
        (format!("redis://:p%40ssword@{auth_host}/?dbindex=5"), 5),
    ] {
        let connection = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap();
        assert_eq!(
            expected_db,
            redis_of(&connection).get_db_num().unwrap(),
            "{dsn}"
        );
    }
}

/// `provideInvalidDbIndexDsnParameter()`.
#[test]
fn testInvalidDbIndexDsnParameter() {
    if !redis_available() {
        return;
    }
    let Some(auth_host) = authenticated_host() else {
        return;
    };
    for dsn in [
        format!("redis://:p%40ssword@{auth_host}/abc"),
        format!("redis://:p%40ssword@{auth_host}/3?dbindex=6"),
    ] {
        let e = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap_err();
        let exception = Exception::of(&*e).expect("a cache exception");
        assert!(
            exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException"),
            "{dsn}"
        );
    }
}

/// `assertAuthMatchesExpected($expectedAuth, $parameters)`.
#[track_caller]
fn assert_auth_matches_expected(expected: &[&str], parameters: &PhpArray) {
    let get = |name: &str| {
        parameters
            .get(&php2rs_compatibility_tools::value::Key::from(name))
            .cloned()
    };
    match expected {
        [user, password] => {
            assert_eq!(Some(Value::from(*user)), get("username"));
            assert_eq!(Some(Value::from(*password)), get("password"));
        }
        [password] => {
            assert_eq!(None, get("username"));
            assert_eq!(Some(Value::from(*password)), get("password"));
        }
        _ => {
            assert_eq!(None, get("username"));
            assert_eq!(None, get("password"));
        }
    }
}

/// A case of `providePredisMasterAuthResolution()`: the DSN, the `auth`
/// option and the credentials the client gets.
type AuthCase = (&'static str, Option<[&'static str; 2]>, [&'static str; 2]);

/// `providePredisMasterAuthResolution()`.
const PREDIS_MASTER_AUTH_RESOLUTION: &[AuthCase] = &[
    ("redis://user:pass@localhost", None, ["user", "pass"]),
    (
        "redis://user@pass@localhost?auth[]=otheruser&auth[]=otherpass",
        None,
        ["otheruser", "otherpass"],
    ),
    (
        "redis://localhost?auth[]=user&auth[]=pass",
        None,
        ["user", "pass"],
    ),
    (
        "redis://localhost",
        Some(["user", "pass"]),
        ["user", "pass"],
    ),
    (
        "redis://localhost?auth[]=query-user&auth[]=query-pass",
        Some(["opt-user", "opt-pass"]),
        ["query-user", "query-pass"],
    ),
];

/// Upstream captures the `$options` that `createConnection()` gives the
/// `\Predis\Client` constructor; here the client keeps them
/// (`getOptions()`), and it does not connect.
#[test]
fn testPredisMasterAuthResolution() {
    for (dsn, auth, expected) in PREDIS_MASTER_AUTH_RESOLUTION {
        let mut pairs = vec![("class", Value::from(redis_trait::PREDIS_CLIENT_CLASS))];
        if let Some([user, password]) = auth {
            let mut pair = PhpArray::new();
            pair.push(Value::from(*user)).unwrap();
            pair.push(Value::from(*password)).unwrap();
            pairs.push(("auth", Value::Array(pair)));
        }
        let connection = redis_trait::create_connection(dsn, &options(&pairs)).unwrap();
        let client = connection.as_predis().expect("a \\Predis\\Client");
        let parameters = client.options().parameters();
        assert_auth_matches_expected(expected, &parameters);
    }
}

/// A case of `providePredisSentinelAuthResolution()`.
type SentinelAuthCase = (
    &'static str,
    Option<[&'static str; 2]>,
    &'static [&'static str],
    &'static [&'static str],
);

/// `providePredisSentinelAuthResolution()`: the DSN, the `auth` option,
/// the master's auth and the Sentinel's auth (empty for none).
const PREDIS_SENTINEL_AUTH_RESOLUTION: &[SentinelAuthCase] = &[
    // master userinfo, no sentinel auth
    (
        "redis://master-user:master-pass@localhost?redis_sentinel=mymaster",
        None,
        &["master-user", "master-pass"],
        &[],
    ),
    // sentinel query auth, master userinfo
    (
        "redis://master-user:master-pass@localhost?redis_sentinel=mymaster&auth[]=sentinel-user&auth[]=sentinel-pass",
        None,
        &["master-user", "master-pass"],
        &["sentinel-user", "sentinel-pass"],
    ),
    // sentinel options auth when query missing
    (
        "redis://master-pass@localhost?redis_sentinel=mymaster",
        Some(["sentinel-user", "sentinel-pass"]),
        &["master-pass"],
        &["sentinel-user", "sentinel-pass"],
    ),
    // sentinel query auth beats options auth
    (
        "redis://master-pass@localhost?redis_sentinel=mymaster&auth[]=query-user&auth[]=query-pass",
        Some(["opt-user", "opt-pass"]),
        &["master-pass"],
        &["query-user", "query-pass"],
    ),
    // auth shared by master and sentinel when no userinfo
    (
        "redis://localhost?redis_sentinel=mymaster&auth=shared-pass",
        None,
        &["shared-pass"],
        &["shared-pass"],
    ),
];

/// `testPredisSentinelAuthResolution`: upstream captures the arguments
/// of a `\Predis\Client` subclass; here they are read back from the
/// client: the master's auth from its `parameters` option, the
/// Sentinel's from the first Sentinel's parameters.
#[test]
fn testPredisSentinelAuthResolution() {
    for (dsn, auth, master, sentinel) in PREDIS_SENTINEL_AUTH_RESOLUTION {
        let mut pairs = vec![("class", Value::from(redis_trait::PREDIS_CLIENT_CLASS))];
        if let Some([user, password]) = auth {
            let mut pair = PhpArray::new();
            pair.push(Value::from(*user)).unwrap();
            pair.push(Value::from(*password)).unwrap();
            pairs.push(("auth", Value::Array(pair)));
        }
        let connection = redis_trait::create_connection(dsn, &options(&pairs)).unwrap();
        let client = connection.as_predis().expect("a \\Predis\\Client");
        let parameters = client.options().parameters();
        assert_auth_matches_expected(master, &parameters);
        let replication = client
            .connection()
            .as_sentinel()
            .expect("a Sentinel replication");
        let sentinels = replication.sentinels();
        let Some(Node::Description(Value::Array(parameters))) = sentinels.first() else {
            panic!("the parameters of a Sentinel: {dsn}");
        };
        assert_auth_matches_expected(sentinel, parameters);
    }
}

/// The first byte of each connection that `listener` gets, which it then
/// closes: a TLS record starts with 22.
fn first_byte(listener: std::net::TcpListener) -> std::thread::JoinHandle<u8> {
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        byte[0]
    })
}

/// Upstream reads the seeds of the cluster from `RedisClusterSpy`; here
/// two local servers see that each seed is connected to over TLS.
#[test]
fn testTlsHostPrefixEnablesTlsForAllConnections() {
    let connection = redis_trait::create_connection(
        "redis:?host[tls://h1]&host[h2:6380]&host[/foo:]",
        &PhpArray::new(),
    )
    .unwrap();
    let array = connection.as_array().expect("a \\RedisArray");
    assert_eq!(array.hosts(), ["tls://h1:6379", "tls://h2:6380", "/foo"]);

    let listeners = [(); 2].map(|()| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    let [first, second] = [0, 1].map(|i| listeners[i].local_addr().unwrap().port());
    let servers = listeners.map(first_byte);
    let error = redis_trait::create_connection(
        &format!(
            "redis:?host[127.0.0.1:{first}]&host[ssl://127.0.0.1:{second}]&redis_cluster=1&timeout=5"
        ),
        &options(&[("lazy", Value::Bool(false))]),
    );
    assert!(error.is_err());
    assert_eq!(servers.map(|server| server.join().unwrap()), [22, 22]);
}

/// `testCredentialsWithoutMainHost` with
/// `provideDsnWithCredentialsAndNoMainHost()`, read back from the client
/// as in `testPredisSentinelAuthResolution`.
#[rstest]
#[case::password_with_slashes("redis://pass@?host[h1:26379]&auth=sentinel-pass", &["pass"])]
#[case::user_and_password_with_slashes(
    "redis://user:pass@?host[h1:26379]&auth=sentinel-pass",
    &["user", "pass"]
)]
#[case::password_without_slashes("redis:pass@?host[h1:26379]&auth=sentinel-pass", &["pass"])]
fn testCredentialsWithoutMainHost(#[case] dsn: &str, #[case] expected: &[&str]) {
    let connection = redis_trait::create_connection(
        dsn,
        &options(&[
            ("class", Value::from(redis_trait::PREDIS_CLIENT_CLASS)),
            ("redis_sentinel", Value::from("mymaster")),
        ]),
    )
    .unwrap();
    let client = connection.as_predis().expect("a \\Predis\\Client");
    assert_auth_matches_expected(expected, &client.options().parameters());
    let replication = client
        .connection()
        .as_sentinel()
        .expect("a Sentinel replication");
    let sentinels = replication.sentinels();
    let [Node::Description(Value::Array(sentinel))] = &sentinels[..] else {
        panic!("the parameters of one Sentinel: {dsn}");
    };
    assert_eq!(
        *sentinel,
        php_array![
            "scheme" => "tcp",
            "host" => "h1",
            "port" => 26379,
            "password" => "sentinel-pass",
        ]
    );
}

/// `testCreateConnection` with `provideCreateConnection()`: the class of
/// the connection of the first hosts of `REDIS_CLUSTER_HOSTS` (skipped
/// without it, as upstream's is).
#[test]
fn testCreateConnection() {
    if !redis_available() {
        return;
    }
    let Some(hosts) = std::env::var("REDIS_CLUSTER_HOSTS")
        .ok()
        .filter(|h| !h.is_empty())
    else {
        eprintln!("REDIS_CLUSTER_HOSTS env var is not defined.");
        return;
    };
    let hosts: Vec<String> = hosts.split(' ').map(|h| format!("host[{h}]")).collect();
    let cases = [
        (
            format!("redis:?{}&redis_cluster=1", hosts[0]),
            "RedisCluster",
        ),
        (
            format!("redis:?{}&redis_cluster=true", hosts[0]),
            "RedisCluster",
        ),
        (format!("redis:?{}", hosts[0]), php_redis::REDIS_CLASS),
        (
            format!("redis:?{}", hosts[..2.min(hosts.len())].join("&")),
            redis_trait::REDIS_ARRAY_CLASS,
        ),
    ];
    for (dsn, expected) in cases {
        let connection = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap();
        assert_eq!(expected, connection.class(), "{dsn}");
    }
}

/// The `parameters` option of the `\Predis\Client` for `dsn`, and the
/// parameters of its connection.
fn predis_parameters(dsn: &str) -> (PhpArray, Parameters) {
    let connection = predis_connection(dsn).unwrap();
    let client = connection.as_predis().expect("a \\Predis\\Client");
    let node = client.connection().as_node().expect("a single node");
    (client.options().parameters(), node.parameters().clone())
}

fn predis_connection(dsn: &str) -> Result<RedisConnection, psr_cache::Throwable> {
    let class = Value::from(redis_trait::PREDIS_CLIENT_CLASS);
    redis_trait::create_connection(dsn, &options(&[("class", class)]))
}

#[test]
fn testInvalidNonStringSslOption() {
    let ssl = Value::Array(options(&[("verify_peer", Value::Int(2))]));
    let error = redis_trait::create_connection("redis://localhost:1", &options(&[("ssl", ssl)]))
        .unwrap_err();
    assert_eq!(
        "Invalid Redis DSN: parameter \"ssl[verify_peer]\" must be a boolean.",
        error.to_string()
    );
}

/// `['verify_peer' => false, 'verify_peer_name' => false, 'SNI_enabled'
/// => true]`.
fn boolean_ssl() -> Value {
    Value::Array(options(&[
        ("verify_peer", Value::Bool(false)),
        ("verify_peer_name", Value::Bool(false)),
        ("SNI_enabled", Value::Bool(true)),
    ]))
}

#[test]
fn testBooleanSslOptions() {
    let (_, parameters) = predis_parameters(
        "redis://localhost?ssl[verify_peer]=false&ssl[verify_peer_name]=&ssl[SNI_enabled]=1",
    );
    assert_eq!(Some(&boolean_ssl()), parameters.get("ssl"));
}

#[test]
fn testBooleanSslOptionsPerHost() {
    let (_, parameters) = predis_parameters(
        "rediss:?host[localhost][ssl][verify_peer]=false&host[localhost][ssl][verify_peer_name]=&host[localhost][ssl][SNI_enabled]=1",
    );
    assert_eq!(Some(&boolean_ssl()), parameters.get("ssl"));
}

#[test]
fn testBooleanPersistentParameter() {
    for (value, expected) in [("false", false), ("", false), ("1", true)] {
        let (options, _) = predis_parameters(&format!("redis://localhost?persistent={value}"));
        assert_eq!(
            Some(&Value::Bool(expected)),
            options.get(&"persistent".into()),
            "{value}"
        );
    }
}

#[test]
fn testInvalidBooleanParameters() {
    for parameter in [
        "ssl[verify_peer]",
        "ssl[verify_peer_name]",
        "host[localhost][ssl][verify_peer]",
        "lazy",
        "persistent",
        "cluster",
    ] {
        let error = predis_connection(&format!("redis://localhost?{parameter}=ture")).unwrap_err();
        assert_eq!(
            format!("Invalid Redis DSN: parameter \"{parameter}\" must be a boolean."),
            error.to_string()
        );
    }
}

#[test]
fn testHostQueryParameterWithoutHostNames() {
    let error = predis_connection("redis:?host[]=redis1").unwrap_err();
    assert_eq!(
        "Invalid Redis DSN: query parameter \"host\" must list hosts as keys, like \"host[hostname:port]\".",
        error.to_string()
    );
}

/// `provideInvalidHostQueryParameter()`.
#[test]
fn testInvalidHostQueryParameter() {
    for host in [
        "redis1:",
        "redis1:0",
        "redis1:abc",
        "redis1:6379abc",
        ":6379",
    ] {
        let error = predis_connection(&format!("redis:?host[{host}]")).unwrap_err();
        assert_eq!(
            format!(
                "Invalid Redis DSN: query parameter \"host[{host}]\" must be like \"host[hostname:port]\" or \"host[/path/to/socket:]\"."
            ),
            error.to_string()
        );
    }
}
