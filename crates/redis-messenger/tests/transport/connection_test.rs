//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\ConnectionTest.php.
//!
//! The mocks of `\Redis` and `\RedisCluster` are [`MockRedis`]. Upstream
//! reads the closure's static variables and the private properties with
//! reflection; here [`Connection::initializer`] and
//! [`Connection::properties`] give them. The "does not expose credentials
//! in trace" tests check the exception (a Rust error keeps no call
//! arguments).
//!
//! Upstream: symfony/redis-messenger Tests/Transport/ConnectionTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_redis_messenger::transport::connection::Initializer;
use php2rs_rustfony_redis_messenger::transport::redis_client::{SERIALIZER_NONE, SERIALIZER_PHP};
use php2rs_rustfony_redis_messenger::transport::{Client, Connection, NewMessage};
use rstest::rstest;
use symfony_messenger::exception::Throwable;

use crate::support::{
    Expect, MockRedis, create_redis_mock, envelope_json, json_encode, list, list_of, map,
    message_data, redis_cluster_exception, redis_exception, string_of,
};

type Operation<'a> = Box<dyn Fn() -> Result<(), Throwable> + 'a>;

const TRANSPORT: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

#[expect(
    clippy::unnecessary_wraps,
    reason = "the connection takes the client as upstream's nullable `$redis`"
)]
fn client(redis: &Arc<MockRedis>) -> Option<Client> {
    Some(Arc::clone(redis) as Client)
}

fn options(pairs: Vec<(&str, Value)>) -> PhpArray {
    match map(pairs) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn lazy() -> PhpArray {
    options(vec![("lazy", Value::Bool(true))])
}

fn from_dsn(dsn: &str, options: &PhpArray, redis: Option<&Arc<MockRedis>>) -> Connection {
    Connection::from_dsn(dsn, options, redis.and_then(client)).unwrap()
}

fn error(result: Result<impl std::fmt::Debug, Throwable>) -> Throwable {
    result.expect_err("An exception should have been thrown.")
}

fn assert_invalid_argument(e: &Throwable, message: &str) {
    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert_eq!(message, e.message().to_string());
}

fn assert_equals_connection(expected: &Connection, actual: &Connection) {
    assert_eq!(expected.properties(), actual.properties());
}

/// `['queue' => $id]`.
fn streams(id: &str) -> Value {
    map(vec![("queue", Value::from(id))])
}

/// The arguments of `xreadgroup('symfony', 'consumer', ['queue' => $id],
/// $count, 1)`.
fn read_args(id: &str, count: i64) -> Vec<Value> {
    vec![
        Value::from("symfony"),
        Value::from("consumer"),
        streams(id),
        Value::Int(count),
        Value::Int(1),
    ]
}

/// `['queue' => [$id => ['message' => $message]]]`.
fn read_reply(id: &str, message: &str) -> Value {
    map(vec![("queue", map(vec![(id, message_data(message))]))])
}

/// `willReturnCallback()` over a `static $series` of expected arguments
/// and return values, checked with `assertSame()`.
fn series(
    series: Vec<(Vec<Value>, Value)>,
) -> impl FnMut(&[Value]) -> Result<Value, Throwable> + Send + 'static {
    let series = Mutex::new(std::collections::VecDeque::from(series));
    move |args: &[Value]| {
        let (expected, value) = series
            .lock()
            .unwrap()
            .pop_front()
            .expect("an unexpected call");
        assert_eq!(expected.as_slice(), args);
        Ok(value)
    }
}

/// [`series`] whose calls can throw.
fn replies(
    series: Vec<(Vec<Value>, Result<Value, Throwable>)>,
) -> impl FnMut(&[Value]) -> Result<Value, Throwable> + Send + 'static {
    let mut series = std::collections::VecDeque::from(series);
    move |args: &[Value]| {
        let (expected, reply) = series.pop_front().expect("an unexpected call");
        assert_eq!(expected.as_slice(), args);
        reply
    }
}

/// The message of [`ONE`]'s entries.
const ONE: &str = "{\"body\":\"1\",\"headers\":[]}";

fn read_error() -> Throwable {
    redis_exception("read error on connection")
}

/// `array_column($connection->get($fetchSize), 'id')`.
fn get_ids(connection: &Connection, fetch_size: i64) -> Vec<String> {
    connection
        .get(fetch_size)
        .unwrap()
        .unwrap_or_default()
        .iter()
        .map(|message| string_of(&message.id))
        .collect()
}

fn empty() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testFromInvalidDsn() {
    let e = error(Connection::from_dsn("redis://", &PhpArray::new(), None));
    assert_invalid_argument(&e, "The given Redis DSN is invalid.");
}

#[test]
fn testFromDsnWithNonArrayHostQueryParameterDoesNotLeakCredentials() {
    let redis = Arc::new(MockRedis::redis());
    redis.on("connect", Expect::never());

    let e = error(Connection::from_dsn(
        "redis://user:s3cr3t@localhost/queue?host=foo",
        &PhpArray::new(),
        client(&redis),
    ));
    assert_invalid_argument(
        &e,
        "Invalid Redis DSN: query parameter \"host\" must be an array.",
    );
    assert!(!e.message().to_string().contains("s3cr3t"));
}

#[test]
fn testFromDsnWithInvalidQueryOptions() {
    let cases = [
        (
            "redeliver_timeout=1.5",
            "Option \"redeliver_timeout\" of the Redis Messenger transport must be an integer.",
        ),
        (
            "claim_interval=1m",
            "Option \"claim_interval\" of the Redis Messenger transport must be an integer.",
        ),
        (
            "dbindex=",
            "Option \"dbindex\" of the Redis Messenger transport must be an integer.",
        ),
        (
            "stream_max_entries=10k",
            "Option \"stream_max_entries\" of the Redis Messenger transport must be an integer.",
        ),
        (
            "timeout=1s",
            "Option \"timeout\" of the Redis Messenger transport must be a number.",
        ),
        (
            "delete_after_ack=ture",
            "Option \"delete_after_ack\" of the Redis Messenger transport must be a boolean.",
        ),
    ];

    for (query, message) in cases {
        let result = Connection::from_dsn(
            &format!("redis://localhost/queue?lazy=1&{query}"),
            &PhpArray::new(),
            None,
        );
        let e = result.expect_err(&format!("\"{query}\" should have been rejected."));
        assert_invalid_argument(&e, message);
    }
}

#[test]
fn testFromDsnWithHostQueryParameterWithoutHostNames() {
    let e = error(Connection::from_dsn(
        "redis:?host[]=redis1&sentinel=mymaster&lazy=1",
        &PhpArray::new(),
        client(&Arc::new(MockRedis::redis())),
    ));
    assert_invalid_argument(
        &e,
        "Invalid Redis DSN: query parameter \"host\" must list hosts as keys, like \"host[hostname:port]\".",
    );
}

#[rstest]
#[case::redis1_colon("redis1:")]
#[case::redis1_zero("redis1:0")]
#[case::redis1_abc("redis1:abc")]
#[case::redis1_port_abc("redis1:6379abc")]
#[case::port_only(":6379")]
fn testFromDsnWithInvalidHostQueryParameter(#[case] host: &str) {
    let e = error(Connection::from_dsn(
        &format!("redis:?host[{host}]&sentinel=mymaster&lazy=1"),
        &PhpArray::new(),
        client(&Arc::new(MockRedis::redis())),
    ));
    assert_invalid_argument(
        &e,
        &format!(
            "Invalid Redis DSN: query parameter \"host[{host}]\" must be like \"host[hostname:port]\" or \"host[/path/to/socket:]\"."
        ),
    );
}

#[test]
fn testFromDsnWithInvalidOptions() {
    let e = error(Connection::from_dsn(
        "redis://localhost/queue",
        &options(vec![
            ("lazy", Value::Bool(true)),
            ("redeliver_timeout", Value::Float(1.5)),
        ]),
        None,
    ));
    assert_invalid_argument(
        &e,
        "Option \"redeliver_timeout\" of the Redis Messenger transport must be an integer.",
    );
}

#[test]
fn testFromDsn() {
    let expected = Connection::new(
        options(vec![
            ("stream", Value::from("queue")),
            ("host", Value::from("localhost")),
            ("port", Value::Int(6379)),
        ]),
        client(&Arc::new(create_redis_mock())),
    )
    .unwrap();
    let actual = from_dsn(
        "redis://localhost/queue?delete_after_ack=1",
        &PhpArray::new(),
        Some(&Arc::new(create_redis_mock())),
    );
    assert_equals_connection(&expected, &actual);
}

#[test]
fn testInvalidDsnDoesNotExposeCredentialsInTrace() {
    for dsn in [
        "redis://user:s3cr3t@localhost:999999/queue",
        "redis://user:s3cr3t@localhost:999999/queue,redis://localhost:6379",
        "redis://user:s3cr3t@/tmp/redis.sock,redis://localhost:6379",
        "redis://localhost:6379?auth=s3cr3t,redis://localhost:999999",
    ] {
        let e = error(Connection::from_dsn(dsn, &lazy(), None));
        assert!(e.is_a("InvalidArgumentException"), "{e:?}");
        assert!(!format!("{e:?}").contains("s3cr3t"));
    }
}

#[test]
fn testConnectionFailureDoesNotExposeCredentialsInTrace() {
    for dsn in [
        "redis://s3cr3t@localhost/queue",
        "redis://user:s3cr3t@localhost/queue",
        "redis://localhost/queue?auth=s3cr3t",
    ] {
        let redis = Arc::new(MockRedis::redis());
        redis.on("connect", Expect::any().returns(false));
        redis.on("isConnected", Expect::any().returns(false));

        let e = error(Connection::from_dsn(dsn, &PhpArray::new(), client(&redis)));
        assert!(e.is_a("InvalidArgumentException"), "{e:?}");
        assert!(!format!("{e:?}").contains("s3cr3t"));
    }
}

#[test]
fn testClusterFailureDoesNotExposeCredentialsInTrace() {
    let redis = Arc::new(MockRedis::cluster());
    redis.on(
        "setOption",
        Expect::any().throws(redis_exception("Connection failed.")),
    );

    let e = error(Connection::from_dsn(
        "redis://user:s3cr3t@localhost:6379,redis://localhost:6380",
        &PhpArray::new(),
        client(&redis),
    ));
    assert!(e.is_a("RedisException"), "{e:?}");
    assert!(!format!("{e:?}").contains("s3cr3t"));
}

#[test]
fn testClusterDsnWithMixedSchemesIsRejected() {
    let e = error(Connection::from_dsn(
        "rediss://localhost:6379,redis://localhost:6380",
        &PhpArray::new(),
        client(&Arc::new(MockRedis::cluster())),
    ));
    assert_invalid_argument(
        &e,
        "All the URLs of a Redis Cluster DSN must use the same scheme.",
    );
}

#[test]
fn testFromDsnOnUnixSocket() {
    let expected = Connection::new(
        options(vec![
            ("stream", Value::from("queue")),
            ("host", Value::from("/var/run/redis/redis.sock")),
            ("port", Value::Int(0)),
        ]),
        client(&Arc::new(create_redis_mock())),
    )
    .unwrap();
    let actual = from_dsn(
        "redis:///var/run/redis/redis.sock",
        &options(vec![("stream", Value::from("queue"))]),
        Some(&Arc::new(create_redis_mock())),
    );
    assert_equals_connection(&expected, &actual);
}

fn group_options() -> PhpArray {
    options(vec![
        ("stream", Value::from("queue")),
        ("group", Value::from("group1")),
        ("consumer", Value::from("consumer1")),
        ("auto_setup", Value::Bool(false)),
        ("serializer", Value::Int(2)),
    ])
}

#[test]
fn testFromDsnWithOptions() {
    assert_equals_connection(
        &from_dsn(
            "redis://localhost",
            &group_options(),
            Some(&Arc::new(create_redis_mock())),
        ),
        &from_dsn(
            "redis://localhost/queue/group1/consumer1?serializer=2&auto_setup=0",
            &PhpArray::new(),
            Some(&Arc::new(create_redis_mock())),
        ),
    );
}

#[test]
fn testFromDsnWithOptionsAndTrailingSlash() {
    assert_equals_connection(
        &from_dsn(
            "redis://localhost/",
            &group_options(),
            Some(&Arc::new(create_redis_mock())),
        ),
        &from_dsn(
            "redis://localhost/queue/group1/consumer1?serializer=2&auto_setup=0",
            &PhpArray::new(),
            Some(&Arc::new(create_redis_mock())),
        ),
    );
}

#[rstest]
#[case::default("redis://localhost/queue", PhpArray::new(), SERIALIZER_NONE)]
#[case::php_in_the_dsn(
    "redis://localhost/queue?serializer=1",
    PhpArray::new(),
    SERIALIZER_PHP
)]
#[case::php_in_the_options(
    "redis://localhost/queue",
    options(vec![("serializer", Value::Int(SERIALIZER_PHP))]),
    SERIALIZER_PHP
)]
fn testTheSerializerOfTheExtensionIsNoneByDefault(
    #[case] dsn: &str,
    #[case] options: PhpArray,
    #[case] serializer: i64,
) {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "setOption",
        Expect::once().with(vec![Value::Int(1), Value::Int(serializer)]),
    );

    from_dsn(dsn, &options, Some(&redis));
}

#[rstest]
#[case::default("redis://localhost/queue", PhpArray::new(), SERIALIZER_NONE)]
#[case::php_in_the_dsn(
    "redis://localhost/queue?serializer=1",
    PhpArray::new(),
    SERIALIZER_PHP
)]
#[case::php_in_the_options(
    "redis://localhost/queue",
    options(vec![("serializer", Value::Int(SERIALIZER_PHP))]),
    SERIALIZER_PHP
)]
fn testTheSerializerOfTheClusterExtensionIsNoneByDefault(
    #[case] dsn: &str,
    #[case] options: PhpArray,
    #[case] serializer: i64,
) {
    let redis = Arc::new(MockRedis::cluster());
    redis.on(
        "setOption",
        Expect::once().with(vec![Value::Int(1), Value::Int(serializer)]),
    );

    from_dsn(dsn, &options, Some(&redis));
}

#[test]
fn testFromDsnWithRedissScheme() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "connect",
        Expect::once()
            .with(vec![Value::from("tls://127.0.0.1"), Value::Int(6379)])
            .returns(true),
    );
    redis.on(
        "isConnected",
        Expect::any().consecutive(vec![Value::Bool(false), Value::Bool(true)]),
    );

    from_dsn("rediss://127.0.0.1", &PhpArray::new(), Some(&redis));
}

#[cfg(unix)]
#[rstest]
#[case::tls("rediss", "tls://127.0.0.1")]
#[case::tcp("redis", "127.0.0.1")]
#[case::valkey_tls("valkeys", "tls://127.0.0.1")]
#[case::valkey_tcp("valkey", "127.0.0.1")]
fn testSentinelOnUnixSocketUsesDsnSchemeForMaster(#[case] scheme: &str, #[case] master_host: &str) {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    let dir = std::env::temp_dir().join(format!("redis-sentinel-{}-{scheme}", std::process::id()));
    let _ = std::fs::remove_file(&dir);
    let server = UnixListener::bind(&dir).unwrap();

    // the fake Redis Sentinel: one request, one reply
    let fake = std::thread::spawn(move || {
        let (client, _) = server.accept().unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut client = client;
        client
            .write_all(b"*2\r\n$9\r\n127.0.0.1\r\n$4\r\n6379\r\n")
            .unwrap();
    });

    let redis = Arc::new(MockRedis::redis());
    redis.on(
        "connect",
        Expect::once()
            .with(vec![Value::from(master_host), Value::Int(6379)])
            .returns(true),
    );
    redis.on(
        "isConnected",
        Expect::any().consecutive(vec![Value::Bool(false), Value::Bool(true)]),
    );

    let socket = dir.to_string_lossy().into_owned();
    let result = Connection::from_dsn(
        &format!("{scheme}:?host[{socket}:]&sentinel_master=mymaster"),
        &PhpArray::new(),
        client(&redis),
    );
    fake.join().unwrap();
    let _ = std::fs::remove_file(&dir);
    result.unwrap();
}

#[test]
fn testFromDsnWithBooleanSslOptions() {
    let redis = Arc::new(MockRedis::redis());
    let ssl = map(vec![
        ("verify_peer", Value::Bool(false)),
        ("verify_peer_name", Value::Bool(false)),
        ("SNI_enabled", Value::Bool(true)),
    ]);
    redis.on(
        "connect",
        Expect::once()
            .with(vec![
                Value::from("localhost"),
                Value::Int(6379),
                Value::Float(0.0),
                Value::Null,
                Value::Int(0),
                Value::Float(0.0),
                map(vec![("stream", ssl.clone())]),
            ])
            .callback(move |args| {
                // assertEquals() of the context: the same values and types
                assert_eq!(map(vec![("stream", ssl.clone())]), args[6]);
                Ok(Value::Bool(true))
            }),
    );
    redis.on(
        "isConnected",
        Expect::any().consecutive(vec![Value::Bool(false), Value::Bool(true)]),
    );

    from_dsn(
        "redis://localhost/queue?ssl[verify_peer]=false&ssl[verify_peer_name]=&ssl[SNI_enabled]=1",
        &PhpArray::new(),
        Some(&redis),
    );
}

#[test]
fn testFromDsnWithInvalidSslOption() {
    let e = error(Connection::from_dsn(
        "redis://localhost/queue?lazy=1&ssl[verify_peer]=ture",
        &PhpArray::new(),
        None,
    ));
    assert_invalid_argument(
        &e,
        "Option \"ssl[verify_peer]\" of the Redis Messenger transport must be a boolean.",
    );
}

#[test]
fn testFromDsnWithQueryOptions() {
    let expected = Connection::new(
        options(vec![
            ("stream", Value::from("queue")),
            ("group", Value::from("group1")),
            ("consumer", Value::from("consumer1")),
            ("host", Value::from("localhost")),
            ("port", Value::Int(6379)),
            ("serializer", Value::Int(2)),
        ]),
        client(&Arc::new(create_redis_mock())),
    )
    .unwrap();
    assert_equals_connection(
        &expected,
        &from_dsn(
            "redis://localhost/queue/group1/consumer1?serializer=2",
            &PhpArray::new(),
            Some(&Arc::new(create_redis_mock())),
        ),
    );
}

#[test]
fn testFromDsnWithMixDsnQueryOptions() {
    let consumer = options(vec![("consumer", Value::from("specific-consumer"))]);
    assert_equals_connection(
        &from_dsn(
            "redis://localhost/queue/group1?serializer=2",
            &consumer,
            Some(&Arc::new(create_redis_mock())),
        ),
        &from_dsn(
            "redis://localhost/queue/group1/specific-consumer?serializer=2",
            &PhpArray::new(),
            Some(&Arc::new(create_redis_mock())),
        ),
    );

    assert_equals_connection(
        &from_dsn(
            "redis://localhost/queue/group1/consumer1",
            &consumer,
            Some(&Arc::new(create_redis_mock())),
        ),
        &from_dsn(
            "redis://localhost/queue/group1/consumer1",
            &PhpArray::new(),
            Some(&Arc::new(create_redis_mock())),
        ),
    );
}

#[test]
fn testFromDsnWithClusterAlias() {
    from_dsn(
        "redis://localhost/queue?cluster=0",
        &PhpArray::new(),
        Some(&Arc::new(create_redis_mock())),
    );
}

#[rstest]
#[case::dsn("redis://localhost/queue?cluster=1", PhpArray::new())]
#[case::options("redis://localhost/queue", options(vec![("cluster", Value::Bool(true))]))]
fn testClusterOptionForcesRedisCluster(#[case] dsn: &str, #[case] options: PhpArray) {
    let mut all = lazy();
    all.union(&options);
    let connection = from_dsn(dsn, &all, None);

    let Initializer::Cluster { hosts, .. } = connection.initializer() else {
        panic!("not a cluster initializer");
    };
    assert_eq!(&list(&["localhost:6379"]), hosts);
}

#[rstest]
#[case::TLS("rediss://node1,rediss://node2:6380", vec![], &["tls://node1:6379", "tls://node2:6380"], empty())]
#[case::TCP("redis://node1,redis://node2:6380", vec![], &["node1:6379", "node2:6380"], Value::Null)]
#[case::explicit_context(
    "rediss://node1?cluster=1",
    vec![("ssl", map(vec![("verify_peer", Value::Bool(true))]))],
    &["tls://node1:6379"],
    map(vec![("verify_peer", Value::Bool(true))]),
)]
fn testClusterStreamContext(
    #[case] dsn: &str,
    #[case] extra: Vec<(&str, Value)>,
    #[case] expected_hosts: &[&str],
    #[case] ssl: Value,
) {
    let mut all = lazy();
    all.union(&options(extra));
    let connection = from_dsn(dsn, &all, None);

    let Initializer::Cluster { hosts, options, .. } = connection.initializer() else {
        panic!("not a cluster initializer");
    };
    assert_eq!(
        (&list(expected_hosts), Some(&ssl)),
        (hosts, options.get(&Key::from("ssl")))
    );
}

/// `['scheme' => $scheme, 'host' => $host, 'port' => $port]`.
fn sentinel_host(scheme: &str, host: &str, port: i64) -> Value {
    map(vec![
        ("scheme", Value::from(scheme)),
        ("host", Value::from(host)),
        ("port", Value::Int(port)),
    ])
}

/// `$host` of the initializer.
fn host_of(connection: &Connection) -> Value {
    match connection.initializer() {
        Initializer::Redis { host, .. } => host.clone(),
        Initializer::Cluster { hosts, .. } => hosts.clone(),
    }
}

#[rstest]
#[case::main_host_with_a_port("redis://s1:26379?host[s2:26380]&sentinel=db", vec![sentinel_host("tcp", "s1", 26379), sentinel_host("tcp", "s2", 26380)], "messages")]
#[case::main_host_without_a_port("redis://s1/queue?host[s2:26380]&sentinel=db", vec![sentinel_host("tcp", "s1", 6379), sentinel_host("tcp", "s2", 26380)], "queue")]
#[case::TLS("rediss://s1:26379?host[s2:26380]&sentinel=db", vec![sentinel_host("tls", "s1", 26379), sentinel_host("tls", "s2", 26380)], "messages")]
#[case::no_main_host("redis:?host[s2:26380]&sentinel=db", vec![sentinel_host("tcp", "s2", 26380)], "messages")]
#[case::path_without_a_main_host("redis:///queue?host[s2:26380]&sentinel=db", vec![sentinel_host("tcp", "s2", 26380)], "queue")]
#[case::password_without_a_main_host("redis://pass@?host[s2:26380]&sentinel=db", vec![sentinel_host("tcp", "s2", 26380)], "messages")]
fn testMainHostIsKeptWhenDsnAlsoListsHosts(
    #[case] dsn: &str,
    #[case] expected_hosts: Vec<Value>,
    #[case] expected_stream: &str,
) {
    let connection = from_dsn(dsn, &lazy(), None);

    assert_eq!(
        (list_of(expected_hosts), expected_stream),
        (host_of(&connection), connection.stream())
    );
}

#[rstest]
#[case::password_with_slashes(
    "redis://pass@?host[s1:26379]&sentinel=db&auth=sentinel-pass",
    Value::from("pass")
)]
#[case::user_and_password_with_slashes("redis://user:pass@?host[s1:26379]&sentinel=db&auth=sentinel-pass", list(&["user", "pass"]))]
#[case::password_without_slashes(
    "redis:pass@?host[s1:26379]&sentinel=db&auth=sentinel-pass",
    Value::from("pass")
)]
fn testCredentialsWithoutMainHost(#[case] dsn: &str, #[case] expected_auth: Value) {
    let connection = from_dsn(dsn, &lazy(), None);

    assert_eq!(
        (
            list_of(vec![sentinel_host("tcp", "s1", 26379)]),
            (expected_auth, Value::from("sentinel-pass"))
        ),
        (host_of(&connection), auths(&connection))
    );
}

#[rstest]
#[case::no_slashes("redis:?dbindex=1")]
#[case::slashes("redis://?dbindex=1")]
#[case::password("redis://pass@?dbindex=1")]
fn testFromDsnWithoutAnyHost(#[case] dsn: &str) {
    let e = error(Connection::from_dsn(dsn, &lazy(), None));
    assert_invalid_argument(&e, "Invalid Redis DSN: missing host.");
}

#[test]
fn testClusterAndSentinelCannotBeUsedTogether() {
    let e = error(Connection::from_dsn(
        "redis://localhost/queue?cluster=1&sentinel=mymaster&lazy=1",
        &PhpArray::new(),
        None,
    ));
    assert_invalid_argument(
        &e,
        "Cannot configure Redis Sentinel and Redis Cluster at the same time.",
    );
}

fn sentinel_master_of(connection: &Connection) -> Value {
    match connection.initializer() {
        Initializer::Redis {
            sentinel_master, ..
        } => sentinel_master.clone(),
        Initializer::Cluster { .. } => Value::Null,
    }
}

#[test]
fn testFromDsnWithRedisSentinelAlias() {
    let connection = from_dsn(
        "redis://localhost/queue?lazy=1&redis_sentinel=mymaster",
        &PhpArray::new(),
        Some(&Arc::new(MockRedis::redis())),
    );

    assert_eq!(Value::from("mymaster"), sentinel_master_of(&connection));
}

#[test]
fn testFromDsnWithSentinelMasterAlias() {
    let connection = from_dsn(
        "redis://localhost/queue?lazy=1&sentinel_master=mymaster",
        &PhpArray::new(),
        Some(&Arc::new(MockRedis::redis())),
    );

    assert_eq!(Value::from("mymaster"), sentinel_master_of(&connection));
}

#[test]
fn testRedisClusterInstanceIsSupported() {
    Connection::new(PhpArray::new(), client(&Arc::new(create_redis_mock()))).unwrap();
}

#[test]
fn testRedisClusterExceptionsAreWrapped() {
    let exception = redis_cluster_exception("Unable to send command to the specified node");
    let redis = Arc::new(MockRedis::cluster());
    for method in [
        "xgroup",
        "xreadgroup",
        "xack",
        "xclaim",
        "eval",
        "xadd",
        "xRange",
        "xRevRange",
        "rawCommand",
    ] {
        redis.on(method, Expect::any().throws(Arc::clone(&exception)));
    }

    let connection = Connection::new(
        options(vec![("auto_setup", Value::Bool(false))]),
        client(&redis),
    )
    .unwrap();

    let body = Value::from("body");
    let headers = empty();
    let operations: Vec<(&str, Operation<'_>)> = vec![
        ("setup", Box::new(|| connection.setup())),
        ("get", Box::new(|| connection.get(1).map(drop))),
        ("ack", Box::new(|| connection.ack("1-0"))),
        ("reject", Box::new(|| connection.reject("1-0"))),
        ("keepalive", Box::new(|| connection.keepalive("1-0", None))),
        (
            "add",
            Box::new(|| connection.add(&body, &headers, 0).map(drop)),
        ),
        (
            "add delayed",
            Box::new(|| connection.add(&body, &headers, 1000).map(drop)),
        ),
        (
            "find",
            Box::new(|| connection.find(&Value::from("1-0")).map(drop)),
        ),
        ("findAll", Box::new(|| connection.find_all(None).map(drop))),
        (
            "findAllInBatches",
            Box::new(|| {
                connection
                    .find_all_in_batches()
                    .collect::<Result<Vec<_>, _>>()
                    .map(drop)
            }),
        ),
    ];

    for (name, operation) in operations {
        let e = operation().expect_err(&format!(
            "\"{name}\" should have thrown a TransportException."
        ));
        assert!(e.is_a(TRANSPORT), "{name}");
        let previous = e.previous().expect(name);
        assert!(Arc::ptr_eq(&exception, &previous), "{name}");
    }
}

#[test]
fn testPendingScanAdvancesCursorWithoutDuplicates() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xpending", Expect::any().returns(empty()));

    redis.on(
        "xreadgroup",
        Expect::exactly(4).callback(series(vec![
            // pending scan from '0': returns first pending message
            (
                read_args("0", 1),
                read_reply("100-0", "{\"body\":\"1\",\"headers\":[]}"),
            ),
            // pending scan advances cursor past '100-0': returns next pending message
            (
                read_args("100-0", 1),
                read_reply("200-0", "{\"body\":\"2\",\"headers\":[]}"),
            ),
            // pending scan advances cursor past '200-0': no more pending messages
            (read_args("200-0", 1), empty()),
            // fallback to new messages: none available
            (read_args(">", 1), empty()),
        ])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let msg1 = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("100-0"), msg1[0].id);

    let msg2 = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("200-0"), msg2[0].id);

    assert_eq!(None, connection.get(1).unwrap());
}

#[test]
fn testGetReadsThePendingMessagesAgainAfterAFailedRead() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xpending", Expect::any().returns(empty()));
    redis.on(
        "xreadgroup",
        Expect::exactly(3).callback(replies(vec![
            (read_args("0", 1), Ok(empty())),
            // Redis delivered the message, but the reply was lost
            (read_args(">", 1), Err(read_error())),
            (read_args("0", 1), Ok(read_reply("1-0", ONE))),
        ])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert!(error(connection.get(1)).is_a(TRANSPORT));

    assert_eq!(vec!["1-0"], get_ids(&connection, 1));
}

#[test]
fn testGetReturnsTheMessagesOfAFailedBatchAgain() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xpending", Expect::any().returns(empty()));
    redis.on(
        "xreadgroup",
        Expect::exactly(5).callback(replies(vec![
            (read_args("0", 1), Ok(read_reply("1-0", ONE))),
            (read_args("1-0", 1), Err(read_error())),
            (read_args("0", 1), Ok(read_reply("1-0", ONE))),
            (read_args("1-0", 1), Ok(empty())),
            (read_args(">", 1), Ok(empty())),
        ])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert!(error(connection.get(2)).is_a(TRANSPORT));

    assert_eq!(vec!["1-0"], get_ids(&connection, 2));
}

#[test]
fn testGetReadsThePendingMessagesAgainAfterAFailedClaim() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xreadgroup",
        Expect::exactly(2).callback(replies(vec![
            (read_args("0", 1), Ok(empty())),
            (read_args("0", 1), Ok(read_reply("redisid-123", ONE))),
        ])),
    );

    redis.on(
        "xpending",
        Expect::any().consecutive(vec![
            pending("redisid-123", "consumer-2", 3_600_001),
            // the claim went through, so the message is now pending for this consumer
            pending("redisid-123", "consumer", 10),
        ]),
    );

    // Redis claimed the message, but the reply was lost
    redis.on("xclaim", Expect::once().throws(read_error()));

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert!(error(connection.get(1)).is_a(TRANSPORT));

    assert_eq!(vec!["redisid-123"], get_ids(&connection, 1));
}

#[test]
fn testGetReadsTheMessageAgainAfterAFailedReject() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xreadgroup",
        Expect::exactly(2).callback(replies(vec![
            (read_args("0", 1), Ok(read_reply("1-0", ONE))),
            (read_args("0", 1), Ok(read_reply("1-0", ONE))),
        ])),
    );
    redis.on("xack", Expect::once().throws(read_error()));

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    assert_eq!(vec!["1-0"], get_ids(&connection, 1));

    assert!(error(connection.reject("1-0")).is_a(TRANSPORT));

    assert_eq!(vec!["1-0"], get_ids(&connection, 1));
}

#[test]
fn testGetUsesFetchSizeWhenProvided() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xpending", Expect::any().returns(empty()));

    redis.on(
        "xreadgroup",
        Expect::exactly(2).callback(series(vec![
            // pending scan from '0' with count=1: no pending messages
            (read_args("0", 1), empty()),
            // new messages with fetchSize=5
            (
                read_args(">", 5),
                map(vec![(
                    "queue",
                    map(vec![
                        ("1-0", message_data(&envelope_json("First", empty()))),
                        ("2-0", message_data(&envelope_json("Second", empty()))),
                    ]),
                )]),
            ),
        ])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    let messages = connection.get(5).unwrap().unwrap();

    assert_eq!(Value::from("1-0"), messages[0].id);
    assert_eq!(Value::from("2-0"), messages[1].id);
}

#[rstest]
#[case::password_only(Value::from("password"), "redis://password@localhost/queue")]
#[case::user_and_password(list(&["user", "password"]), "redis://user:password@localhost/queue")]
#[case::user_and_colon(Value::from("user"), "redis://user:@localhost/queue")]
#[case::colon_and_password(Value::from("password"), "redis://:password@localhost/queue")]
#[case::colon_and_falsy_password(Value::from("0"), "redis://:0@localhost/queue")]
fn testAuth(#[case] expected: Value, #[case] dsn: &str) {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1)
            .with(vec![expected.clone()])
            .callback(move |args| {
                assert_eq!(expected, args[0]);
                Ok(Value::Bool(true))
            }),
    );

    from_dsn(dsn, &PhpArray::new(), Some(&redis));
}

#[test]
fn testAuthDecodesCredentialsOnce() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::once()
            .with(vec![list(&["user%2Fname", "pass%40word"])])
            .returns(true),
    );

    from_dsn(
        "redis://user%252Fname:pass%2540word@localhost/queue",
        &PhpArray::new(),
        Some(&redis),
    );
}

#[test]
fn testAuthFromOptions() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1)
            .with(vec![Value::from("password")])
            .returns(true),
    );

    from_dsn(
        "redis://localhost/queue",
        &options(vec![("auth", Value::from("password"))]),
        Some(&redis),
    );
}

#[test]
fn testAuthFromOptionsAndDsn() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1)
            .with(vec![Value::from("password2")])
            .returns(true),
    );

    from_dsn(
        "redis://password1@localhost/queue",
        &options(vec![("auth", Value::from("password2"))]),
        Some(&redis),
    );
}

/// `$auth` and `$sentinelAuth` of the initializer.
fn auths(connection: &Connection) -> (Value, Value) {
    match connection.initializer() {
        Initializer::Redis {
            auth,
            sentinel_auth,
            ..
        } => (auth.clone(), sentinel_auth.clone()),
        Initializer::Cluster { auth, .. } => (auth.clone(), Value::Null),
    }
}

#[test]
fn testSentinelUsesAuthOptionWhileMasterPrefersUserInfoAuth() {
    let connection = from_dsn(
        "redis://master-password@localhost/queue?auth=sentinel-password&sentinel=mymaster&lazy=1",
        &PhpArray::new(),
        Some(&Arc::new(MockRedis::redis())),
    );

    let (auth, sentinel_auth) = auths(&connection);
    assert_eq!(Value::from("master-password"), auth);
    assert_eq!(Value::from("sentinel-password"), sentinel_auth);
}

#[rstest]
#[case::userinfo_user_pass("redis://user:pass@localhost/queue", PhpArray::new(), list(&["user", "pass"]), Value::Null)]
#[case::userinfo_with_at_query_auth_array(
    "redis://user@pass@localhost/queue?auth[]=otheruser&auth[]=otherpass",
    PhpArray::new(),
    list(&["otheruser", "otherpass"]),
    Value::Null
)]
#[case::query_auth_array("redis://localhost/queue?auth[]=user&auth[]=pass", PhpArray::new(), list(&["user", "pass"]), Value::Null)]
#[case::options_auth_array(
    "redis://localhost/queue",
    options(vec![("auth", list(&["user", "pass"]))]),
    list(&["user", "pass"]),
    Value::Null
)]
#[case::query_auth_beats_options_auth(
    "redis://localhost/queue?auth[]=query-user&auth[]=query-pass",
    options(vec![("auth", list(&["opt-user", "opt-pass"]))]),
    list(&["query-user", "query-pass"]),
    Value::Null
)]
#[case::sentinel_query_auth_master_userinfo(
    "redis://master-user:master-pass@localhost/queue?sentinel=mymaster&auth[]=sentinel-user&auth[]=sentinel-pass",
    PhpArray::new(),
    list(&["master-user", "master-pass"]),
    list(&["sentinel-user", "sentinel-pass"])
)]
#[case::sentinel_options_auth_when_query_missing(
    "redis://master-pass@localhost/queue?sentinel=mymaster",
    options(vec![("auth", list(&["sentinel-user", "sentinel-pass"]))]),
    Value::from("master-pass"),
    list(&["sentinel-user", "sentinel-pass"])
)]
#[case::sentinel_query_auth_beats_options_auth(
    "redis://master-pass@localhost/queue?sentinel=mymaster&auth[]=query-user&auth[]=query-pass",
    options(vec![("auth", list(&["opt-user", "opt-pass"]))]),
    Value::from("master-pass"),
    list(&["query-user", "query-pass"])
)]
fn testFromDsnAuthResolutionMatrix(
    #[case] dsn: &str,
    #[case] options: PhpArray,
    #[case] expected_master_auth: Value,
    #[case] expected_sentinel_auth: Value,
) {
    let mut all = lazy();
    all.union(&options);
    let connection = from_dsn(dsn, &all, Some(&Arc::new(MockRedis::redis())));

    let (auth, sentinel_auth) = auths(&connection);
    assert_eq!(expected_master_auth, auth);
    assert_eq!(expected_sentinel_auth, sentinel_auth);
}

#[test]
fn testNoAuthWithEmptyPassword() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(0)
            .with(vec![Value::from("")])
            .throws(Arc::new(php2rs_compatibility_tools::value::Thrown::new(
                "RuntimeException",
                "",
                0,
            ))),
    );

    from_dsn("redis://@localhost/queue", &PhpArray::new(), Some(&redis));
}

#[test]
fn testAuthZeroPassword() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1)
            .with(vec![Value::from("0")])
            .returns(true),
    );

    from_dsn("redis://0@localhost/queue", &PhpArray::new(), Some(&redis));
}

#[test]
fn testFailedAuth() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1)
            .with(vec![Value::from("password")])
            .returns(false),
    );

    let e = error(Connection::from_dsn(
        "redis://password@localhost/queue",
        &PhpArray::new(),
        client(&redis),
    ));
    assert!(e.is_a("InvalidArgumentException"));
    assert!(e.message().to_string().contains("Redis connection "));
}

#[test]
fn testGetPendingMessageFirst() {
    let redis = Arc::new(create_redis_mock());
    let message = "{\"body\":\"1\",\"headers\":[]}";
    redis.on(
        "xreadgroup",
        Expect::exactly(1)
            .with(read_args("0", 1))
            .returns(map(vec![(
                "queue",
                Value::Array(PhpArray::list([message_data(message)])),
            )])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    let message = connection.get(1).unwrap().unwrap();

    assert_eq!(Value::Int(0), message[0].id);
    assert_eq!(
        message_data(&json_encode(&map(vec![
            ("body", Value::from("1")),
            ("headers", empty()),
        ]))),
        message[0].data
    );
}

fn pending(id: &str, consumer: &str, idle: i64) -> Value {
    Value::Array(PhpArray::list([Value::Array(PhpArray::list([
        Value::from(id),
        Value::from(consumer),
        Value::Int(idle),
    ]))]))
}

fn claim_args(min_idle: i64, id: &str) -> Vec<Value> {
    vec![
        Value::from("queue"),
        Value::from("symfony"),
        Value::from("consumer"),
        Value::Int(min_idle),
        list(&[id]),
        list(&["JUSTID"]),
    ]
}

#[test]
fn testClaimAbandonedMessageWithRaceCondition() {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xreadgroup",
        Expect::exactly(3).callback(series(vec![
            // first call for pending messages
            (read_args("0", 1), empty()),
            // second call because of claimed message (redisid-123)
            (read_args("0", 1), empty()),
            // third call because of no result (other consumer claimed message redisid-123)
            (read_args(">", 1), empty()),
        ])),
    );

    redis.on(
        "xpending",
        Expect::once().returns(pending("redisid-123", "consumer-2", 3_600_001)),
    );

    redis.on(
        "xclaim",
        Expect::exactly(1)
            .with(claim_args(3_600_000, "redisid-123"))
            .returns(empty()),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.get(1).unwrap();
}

#[test]
fn testClaimAbandonedMessage() {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xreadgroup",
        Expect::exactly(2).callback(series(vec![
            // first call for pending messages
            (read_args("0", 1), empty()),
            // second call because of claimed message (redisid-123)
            (
                read_args("0", 1),
                map(vec![(
                    "queue",
                    Value::Array(PhpArray::list([message_data(
                        "{\"body\":\"1\",\"headers\":[]}",
                    )])),
                )]),
            ),
        ])),
    );

    redis.on(
        "xpending",
        Expect::once().returns(pending("redisid-123", "consumer-2", 3_600_001)),
    );

    redis.on(
        "xclaim",
        Expect::exactly(1)
            .with(claim_args(3_600_000, "redisid-123"))
            .returns(empty()),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.get(1).unwrap();
}

#[test]
fn testUnexpectedRedisError() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xreadgroup", Expect::once().returns(false));
    redis.on(
        "getLastError",
        Expect::once().returns("Redis error happens"),
    );

    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![("auto_setup", Value::Bool(false))]),
        Some(&redis),
    );
    let e = error(connection.get(1));
    assert!(e.is_a(TRANSPORT));
    assert_eq!("Redis error happens", e.message().to_string());
}

#[test]
fn testReconnectsAfterConnectionLoss() {
    let connected = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let redis = Arc::new(MockRedis::redis());
    let c = Arc::clone(&connected);
    redis.on(
        "connect",
        Expect::exactly(2).callback(move |_| {
            c.store(true, Ordering::SeqCst);
            Ok(Value::Bool(true))
        }),
    );
    let c = Arc::clone(&connected);
    redis.on(
        "isConnected",
        Expect::any().callback(move |_| Ok(Value::Bool(c.load(Ordering::SeqCst)))),
    );
    // like phpredis, the client stays broken until it connects again
    let c = Arc::clone(&connected);
    redis.on(
        "xadd",
        Expect::exactly(2).callback(move |_| {
            if 1 == calls.fetch_add(1, Ordering::SeqCst) + 1 {
                c.store(false, Ordering::SeqCst);

                return Err(redis_exception("Connection lost"));
            }

            if c.load(Ordering::SeqCst) {
                Ok(Value::from("1-0"))
            } else {
                Err(redis_exception("Redis server localhost:6379 went away"))
            }
        }),
    );

    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![("auto_setup", Value::Bool(false))]),
        Some(&redis),
    );

    let e = error(connection.add(&Value::from("1"), &empty(), 0));
    assert!(e.is_a(TRANSPORT));
    assert_eq!("Connection lost", e.message().to_string());

    assert_eq!(
        "1-0",
        connection.add(&Value::from("2"), &empty(), 0).unwrap()
    );
}

#[test]
fn testFailedConnectionThrowsTransportException() {
    let exception = redis_exception("Connection refused");
    let redis = Arc::new(MockRedis::redis());
    redis.on("isConnected", Expect::any().returns(false));
    redis.on("connect", Expect::once().throws(Arc::clone(&exception)));

    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![
            ("lazy", Value::Bool(true)),
            ("auto_setup", Value::Bool(false)),
        ]),
        Some(&redis),
    );

    let e = error(connection.add(&Value::from("1"), &empty(), 0));
    assert!(e.is_a(TRANSPORT));
    assert!(Arc::ptr_eq(&exception, &e.previous().unwrap()));
}

#[test]
fn testMaxEntries() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xadd",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("*"),
                message_data("{\"body\":\"1\",\"headers\":[]}"),
                Value::Int(20000),
                Value::Bool(true),
            ])
            .returns("1"),
    );

    let connection = from_dsn(
        "redis://localhost/queue?stream_max_entries=20000",
        &PhpArray::new(),
        Some(&redis),
    );
    connection.add(&Value::from("1"), &empty(), 0).unwrap();
}

fn ack_args() -> Vec<Value> {
    vec![Value::from("queue"), Value::from("symfony"), list(&["1"])]
}

fn del_args() -> Vec<Value> {
    vec![Value::from("queue"), list(&["1"])]
}

/// A mock whose `xack()` and `xdel()` return `$acked` and `$deleted`.
fn ack_mock(acked: i64, deleted: i64) -> Arc<MockRedis> {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xack",
        Expect::exactly(1)
            .with(ack_args())
            .returns(Value::Int(acked)),
    );
    redis.on(
        "xdel",
        Expect::exactly(1)
            .with(del_args())
            .returns(Value::Int(deleted)),
    );
    redis
}

#[test]
fn testDeleteAfterAck() {
    let redis = ack_mock(1, 1);
    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.ack("1").unwrap();
}

#[test]
fn testDeleteAfterAckDoesNotFailWhenAlreadyDeleted() {
    let redis = ack_mock(1, 0);
    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.ack("1").unwrap();
}

#[test]
fn testAckThrowsWhenNotAcknowledged() {
    let redis = ack_mock(0, 0);
    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let e = error(connection.ack("1"));
    assert!(e.is_a(TRANSPORT));
    assert_eq!(
        "Could not acknowledge redis message \"1\".",
        e.message().to_string()
    );
}

#[test]
fn testAckDeletesMessageNotInPendingList() {
    let redis = ack_mock(0, 1);
    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.ack("1").unwrap();
}

const REJECT_DSN: &str = "redis://localhost/queue?delete_after_reject=true";

#[test]
fn testDeleteAfterReject() {
    let redis = ack_mock(1, 1);
    let connection = from_dsn(REJECT_DSN, &PhpArray::new(), Some(&redis));
    connection.reject("1").unwrap();
}

#[test]
fn testDeleteAfterRejectDoesNotFailWhenAlreadyDeleted() {
    let redis = ack_mock(1, 0);
    let connection = from_dsn(REJECT_DSN, &PhpArray::new(), Some(&redis));
    connection.reject("1").unwrap();
}

#[test]
fn testRejectThrowsWhenNotInPendingList() {
    let redis = ack_mock(0, 0);
    let connection = from_dsn(REJECT_DSN, &PhpArray::new(), Some(&redis));

    let e = error(connection.reject("1"));
    assert!(e.is_a(TRANSPORT));
    assert_eq!(
        "Could not reject redis message \"1\".",
        e.message().to_string()
    );
}

#[test]
fn testRejectDeletesMessageNotInPendingList() {
    let redis = ack_mock(0, 1);
    let connection = from_dsn(REJECT_DSN, &PhpArray::new(), Some(&redis));
    connection.reject("1").unwrap();
}

#[test]
fn testLastErrorGetsCleared() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xadd", Expect::once().returns("0"));
    redis.on("xack", Expect::once().returns(Value::Int(0)));

    redis.on(
        "getLastError",
        Expect::any().consecutive(vec![Value::from("xadd error"), Value::from("xack error")]),
    );
    redis.on("clearLastError", Expect::exactly(2));

    let connection = from_dsn(
        "redis://localhost/messenger-clearlasterror",
        &options(vec![("auto_setup", Value::Bool(false))]),
        Some(&redis),
    );

    let e = error(connection.add(&Value::from("message"), &empty(), 0));
    assert_eq!("xadd error", e.message().to_string());

    let e = error(connection.ack("1"));
    assert_eq!("xack error", e.message().to_string());
}

#[rstest]
#[case::no_delay(0, "xadd", "THE_MESSAGE_ID")]
#[case::delay_100ms(100, "rawCommand", "1")]
fn testAddReturnId(#[case] delay: i64, #[case] method: &str, #[case] r#return: &str) {
    let redis = Arc::new(create_redis_mock());
    redis.on(method, Expect::at_least_once().returns(r#return));

    let id = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis))
        .add(&Value::from("body"), &empty(), delay)
        .unwrap();

    if delay == 0 {
        // /^THE_MESSAGE_ID$/
        assert_eq!("THE_MESSAGE_ID", id);
    } else {
        // /^[A-Z\d\/+]+$/i
        assert_ne!(0, id.len());
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'+'),
            "{id}"
        );
    }
}

#[test]
fn testInvalidSentinelMasterName() {
    let Ok(hosts) = std::env::var("REDIS_SENTINEL_HOSTS") else {
        eprintln!("skipped: REDIS_SENTINEL_HOSTS env var is not defined.");
        return;
    };
    let Ok(master) = std::env::var("MESSENGER_REDIS_SENTINEL_MASTER") else {
        eprintln!("skipped: Redis sentinel is not configured");
        return;
    };

    let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));

    if let Err(e) = Connection::from_dsn(
        &dsn,
        &options(vec![
            ("delete_after_ack", Value::Bool(true)),
            ("sentinel", Value::from(master.as_str())),
        ]),
        None,
    ) {
        eprintln!("skipped: {}", e.message());
        return;
    }

    let uid = php2rs_compatibility_tools::value::random::mt_rand();

    let e = error(Connection::from_dsn(
        &format!("{dsn}/messenger-clearlasterror"),
        &options(vec![
            ("delete_after_ack", Value::Bool(true)),
            ("sentinel", Value::Int(uid)),
        ]),
        None,
    ));
    assert_invalid_argument(
        &e,
        &format!("Failed to retrieve master information from sentinel \"{uid}\"."),
    );
}

fn unix_socket_options() -> PhpArray {
    options(vec![
        ("stream", Value::from("queue")),
        ("delete_after_ack", Value::Bool(true)),
    ])
}

fn unix_socket_test(auth: Value, dsn: &str) {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "auth",
        Expect::exactly(1).with(vec![auth.clone()]).returns(true),
    );

    let mut expected_options = unix_socket_options();
    expected_options.insert("host", Value::from("/var/run/redis/redis.sock"));
    expected_options.insert("port", Value::Int(0));
    expected_options.insert("auth", auth);
    let expected = Connection::new(expected_options, client(&redis)).unwrap();

    assert_equals_connection(
        &expected,
        &from_dsn(dsn, &unix_socket_options(), Some(&redis)),
    );
}

#[test]
fn testFromDsnOnUnixSocketWithUserAndPassword() {
    unix_socket_test(
        list(&["user", "password"]),
        "redis://user:password@/var/run/redis/redis.sock",
    );
}

#[test]
fn testFromDsnOnUnixSocketWithPassword() {
    unix_socket_test(
        Value::from("password"),
        "redis://password@/var/run/redis/redis.sock",
    );
}

#[test]
fn testFromDsnOnUnixSocketWithUser() {
    unix_socket_test(
        Value::from("user"),
        "redis://user:@/var/run/redis/redis.sock",
    );
}

/// The arguments of `eval()` of `keepalive('redisid-123')`.
fn assert_held_claim(args: &[Value]) {
    assert!(string_of(&args[0]).contains("XCLAIM"));
    assert_eq!(
        &[
            list(&["queue", "symfony", "consumer", "redisid-123", "JUSTID"]),
            Value::Int(1),
        ],
        &args[1..]
    );
}

fn assert_transport(e: &Throwable, message: &str) {
    assert!(e.is_a(TRANSPORT), "{e:?}");
    assert!(e.message().to_string().contains(message), "{e:?}");
}

#[test]
fn testKeepalive() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "eval",
        Expect::once().callback(|args| {
            assert_held_claim(args);
            Ok(empty())
        }),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    connection.keepalive("redisid-123", None).unwrap();
}

#[test]
fn testKeepaliveWhenARedisExceptionOccurs() {
    let redis = Arc::new(create_redis_mock());
    let message = format!(
        "Something went wrong {}",
        php2rs_compatibility_tools::value::clock::time()
    );
    let exception = redis_exception(&message);
    redis.on(
        "eval",
        Expect::once().callback(move |args| {
            assert_held_claim(args);
            Err(Arc::clone(&exception))
        }),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let e = error(connection.keepalive("redisid-123", None));
    assert!(e.is_a(TRANSPORT));
    assert_eq!(message, e.message().to_string());
    assert_eq!(Value::Int(0), e.code());
}

#[test]
fn testKeepaliveWhenTheScriptFails() {
    let redis = Arc::new(create_redis_mock());
    redis.on("eval", Expect::once().returns(false));
    redis.on(
        "getLastError",
        Expect::any().returns("ERR Error running script"),
    );
    redis.on("clearLastError", Expect::once());

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let e = error(connection.keepalive("redisid-123", None));
    assert_transport(&e, "ERR Error running script");
}

#[test]
fn testKeepaliveWithTooSmallTtl() {
    let redis = Arc::new(create_redis_mock());
    redis.on("eval", Expect::never());

    let connection = from_dsn(
        "redis://localhost/queue?redeliver_timeout=1",
        &PhpArray::new(),
        Some(&redis),
    );

    let e = error(connection.keepalive("redisid-123", Some(5)));
    assert!(e.is_a(TRANSPORT));
    assert_eq!(
        "Redis redeliver_timeout (1s) cannot be smaller than the keepalive interval (5s).",
        e.message().to_string()
    );
}

#[test]
fn testKeepaliveWithIntervalEqualToTtl() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "eval",
        Expect::once().callback(|args| {
            assert_held_claim(args);
            Ok(empty())
        }),
    );

    let connection = from_dsn(
        "redis://localhost/queue?redeliver_timeout=5",
        &PhpArray::new(),
        Some(&redis),
    );
    connection.keepalive("redisid-123", Some(5)).unwrap();
}

#[test]
fn testSkipAlreadyInflightPendingMessage() {
    let redis = Arc::new(create_redis_mock());
    let msg_a = || read_reply("msg-A", "{\"body\":\"1\",\"headers\":[]}");

    redis.on(
        "xreadgroup",
        Expect::exactly(5).callback(series(vec![
            // get #1: pending scan returns msg-A
            (read_args("0", 1), msg_a()),
            // get #2: pending scan from 'msg-A', no more pending
            (read_args("msg-A", 1), empty()),
            // get #2: claim resets cursor to '0', rescan returns msg-A again — skipped (in-flight)
            (read_args("0", 1), msg_a()),
            // get #2: cursor advances past msg-A, no more pending
            (read_args("msg-A", 1), empty()),
            // get #2: fallback to new messages
            (read_args(">", 1), empty()),
        ])),
    );

    redis.on(
        "xpending",
        Expect::once().returns(pending("other-msg", "consumer-2", 3_600_001)),
    );
    redis.on("xclaim", Expect::once().returns(empty()));

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert_eq!(
        Value::from("msg-A"),
        connection.get(1).unwrap().unwrap()[0].id
    );

    // msg-A is still in-flight, so when the claim resets the cursor and
    // the rescan encounters msg-A again, it must be skipped
    assert_eq!(None, connection.get(1).unwrap());
}

fn inflight_test(dsn: &str, reject: bool) {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xreadgroup",
        Expect::once()
            .with(read_args("0", 1))
            .returns(read_reply("msg-A", "{\"body\":\"1\",\"headers\":[]}")),
    );
    redis.on(
        "xack",
        Expect::once()
            .with(vec![
                Value::from("queue"),
                Value::from("symfony"),
                list(&["msg-A"]),
            ])
            .returns(Value::Int(1)),
    );
    redis.on(
        "xdel",
        Expect::once()
            .with(vec![Value::from("queue"), list(&["msg-A"])])
            .returns(Value::Int(1)),
    );

    let connection = from_dsn(dsn, &PhpArray::new(), Some(&redis));

    let msg = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("msg-A"), msg[0].id);
    assert!(
        connection
            .properties()
            .inflight_ids
            .contains_key(&Key::from("msg-A"))
    );

    if reject {
        connection.reject("msg-A").unwrap();
    } else {
        connection.ack("msg-A").unwrap();
    }
    assert!(connection.properties().inflight_ids.is_empty());
}

#[test]
fn testAckRemovesInflightId() {
    inflight_test("redis://localhost/queue", false);
}

#[test]
fn testRejectRemovesInflightId() {
    inflight_test("redis://localhost/queue?delete_after_reject=true", true);
}

#[test]
fn testClaimCanProcessMultipleMessagesWithinOneInterval() {
    let redis = Arc::new(create_redis_mock());

    // Flow:
    // get() #1: pending '0' → empty, claim finds claim-1, pending '0' → claim-1
    // ack('claim-1')
    // get() #2: pending 'claim-1' → empty, claim finds claim-2, pending '0' → claim-2
    redis.on(
        "xreadgroup",
        Expect::exactly(4).callback(series(vec![
            (read_args("0", 1), empty()),
            (
                read_args("0", 1),
                read_reply("claim-1", "{\"body\":\"1\",\"headers\":[]}"),
            ),
            (read_args("claim-1", 1), empty()),
            (
                read_args("0", 1),
                read_reply("claim-2", "{\"body\":\"2\",\"headers\":[]}"),
            ),
        ])),
    );

    redis.on(
        "xpending",
        Expect::exactly(2).consecutive(vec![
            pending("claim-1", "consumer-2", 3_600_001),
            pending("claim-2", "consumer-2", 3_600_001),
        ]),
    );

    redis.on("xclaim", Expect::exactly(2).returns(empty()));

    redis.on(
        "xack",
        Expect::once()
            .with(vec![
                Value::from("queue"),
                Value::from("symfony"),
                list(&["claim-1"]),
            ])
            .returns(Value::Int(1)),
    );
    redis.on(
        "xdel",
        Expect::once()
            .with(vec![Value::from("queue"), list(&["claim-1"])])
            .returns(Value::Int(1)),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let msg1 = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("claim-1"), msg1[0].id);

    connection.ack("claim-1").unwrap();

    let msg2 = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("claim-2"), msg2[0].id);
}

#[test]
fn testClaimIntervalAdvancedOnlyWhenNoClaimableMessages() {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xreadgroup",
        Expect::exactly(4).callback(series(vec![
            (read_args("0", 1), empty()),
            (
                read_args("0", 1),
                read_reply("msg-A", "{\"body\":\"1\",\"headers\":[]}"),
            ),
            (read_args("msg-A", 1), empty()),
            (read_args(">", 1), empty()),
        ])),
    );

    redis.on(
        "xpending",
        Expect::exactly(2).consecutive(vec![pending("msg-A", "consumer-2", 3_600_001), empty()]),
    );

    redis.on("xclaim", Expect::once().returns(empty()));
    redis.on("xack", Expect::once().returns(Value::Int(1)));
    redis.on("xdel", Expect::once().returns(Value::Int(1)));

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert_eq!(0.0, connection.properties().next_claim);

    let msg = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("msg-A"), msg[0].id);
    assert_eq!(0.0, connection.properties().next_claim);

    connection.ack("msg-A").unwrap();

    assert_eq!(None, connection.get(1).unwrap());
    assert!(connection.properties().next_claim > 0.0);
}

#[test]
fn testClaimSkipsPendingMessagesThatAreStillBeingHandled() {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xreadgroup",
        Expect::exactly(2).callback(series(vec![
            (read_args("0", 1), empty()),
            (read_args("0", 1), read_reply("3-0", ONE)),
        ])),
    );
    let entry = |id: &str, consumer: &str, idle: i64| {
        Value::Array(PhpArray::list([
            Value::from(id),
            Value::from(consumer),
            Value::Int(idle),
            Value::Int(1),
        ]))
    };
    redis.on(
        "xpending",
        Expect::once().returns(list_of(vec![
            entry("1-0", "consumer-2", 3_599_999),
            entry("2-0", "consumer", 3_600_001),
            entry("3-0", "consumer-3", 3_600_001),
        ])),
    );
    redis.on(
        "xclaim",
        Expect::once()
            .with(claim_args(3_600_000, "3-0"))
            .returns(list(&["3-0"])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert_eq!(vec!["3-0"], get_ids(&connection, 1));
}

#[test]
fn testClaimAdvancesIntervalWhenOldestPendingBelongsToOwnConsumer() {
    let redis = Arc::new(create_redis_mock());

    // get #1: pending scan from '0' returns msg-A
    // get #2: pending scan from 'msg-A' → empty (cursor exhausted)
    //         claim: xpending returns msg-A owned by OUR consumer → should advance nextClaim, NOT rescan
    //         fallback to new messages: none
    redis.on(
        "xreadgroup",
        Expect::exactly(3).callback(series(vec![
            (
                read_args("0", 1),
                read_reply("msg-A", "{\"body\":\"1\",\"headers\":[]}"),
            ),
            (read_args("msg-A", 1), empty()),
            (read_args(">", 1), empty()),
        ])),
    );

    redis.on(
        "xpending",
        Expect::once().returns(pending("msg-A", "consumer", 100)),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let msg = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("msg-A"), msg[0].id);
    assert_eq!(0.0, connection.properties().next_claim);

    assert_eq!(None, connection.get(1).unwrap());
    assert!(connection.properties().next_claim > 0.0);
}

fn range(entries: &[(&str, &str)]) -> Value {
    map(entries
        .iter()
        .map(|(id, body)| (*id, message_data(&envelope_json(body, empty()))))
        .collect())
}

#[test]
fn testFindAllReturnsAllMessages() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xRange",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("-"),
                Value::from("+"),
            ])
            .returns(range(&[
                ("1234567890-0", "test1"),
                ("1234567890-1", "test2"),
            ])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    let messages = connection.find_all(None).unwrap();

    assert_eq!(2, messages.len());
    assert_eq!(Value::from("1234567890-0"), messages[0].id);
    assert_eq!(Value::from("1234567890-1"), messages[1].id);
    assert!(matches!(messages[0].data, Value::Array(_)));
    assert!(matches!(messages[1].data, Value::Array(_)));
}

#[test]
fn testFindAllWithLimit() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xRange",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("-"),
                Value::from("+"),
                Value::Int(1),
            ])
            .returns(range(&[("1234567890-0", "test1")])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    let messages = connection.find_all(Some(1)).unwrap();

    assert_eq!(1, messages.len());
    assert_eq!(Value::from("1234567890-0"), messages[0].id);
}

#[test]
fn testFindAllWhenRedisExceptionOccurs() {
    let redis = Arc::new(create_redis_mock());
    let exception = redis_exception("Something went wrong");
    redis.on(
        "xRange",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("-"),
                Value::from("+"),
            ])
            .throws(Arc::clone(&exception)),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    let e = error(connection.find_all(None));
    assert!(e.is_a(TRANSPORT));
    assert_eq!("Something went wrong", e.message().to_string());
    assert_eq!(Value::Int(0), e.code());
}

#[test]
fn testFindReturnsMessageById() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xRange",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("1234567890-0"),
                Value::from("1234567890-0"),
                Value::Int(1),
            ])
            .returns(range(&[("1234567890-0", "test1")])),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    let message = connection
        .find(&Value::from("1234567890-0"))
        .unwrap()
        .unwrap();

    assert_eq!(Value::from("1234567890-0"), message.id);
    assert!(matches!(message.data, Value::Array(_)));
}

#[test]
fn testFindReturnsNullForNonExistentMessage() {
    let redis = Arc::new(create_redis_mock());
    redis.on(
        "xRange",
        Expect::exactly(1)
            .with(vec![
                Value::from("queue"),
                Value::from("9999999999-0"),
                Value::from("9999999999-0"),
                Value::Int(1),
            ])
            .returns(empty()),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));
    assert_eq!(None, connection.find(&Value::from("9999999999-0")).unwrap());
}

#[test]
fn testFindReturnsNullForInvalidId() {
    let connection = from_dsn(
        "redis://localhost/queue",
        &PhpArray::new(),
        Some(&Arc::new(create_redis_mock())),
    );
    assert_eq!(None, connection.find(&Value::Int(123)).unwrap());
}

/// What `XREADGROUP` answers for a group that is gone.
const NOGROUP: &str =
    "NOGROUP No such key 'queue' or consumer group 'symfony' in XREADGROUP with GROUP option";

#[test]
fn testGetRunsSetupAgainWhenTheGroupIsGone() {
    let group_exists = Arc::new(AtomicBool::new(false));
    let redis = Arc::new(create_redis_mock());
    let exists = Arc::clone(&group_exists);
    redis.on(
        "xgroup",
        Expect::exactly(2)
            .with(vec![
                Value::from("CREATE"),
                Value::from("queue"),
                Value::from("symfony"),
                Value::Int(0),
                Value::Bool(true),
            ])
            .callback(move |_| {
                exists.store(true, Ordering::SeqCst);
                Ok(Value::Bool(true))
            }),
    );
    let exists = Arc::clone(&group_exists);
    redis.on(
        "getLastError",
        Expect::any().callback(move |_| {
            Ok(if exists.load(Ordering::SeqCst) {
                Value::Null
            } else {
                Value::from(NOGROUP)
            })
        }),
    );
    let exists = Arc::clone(&group_exists);
    redis.on(
        "xreadgroup",
        Expect::any().callback(move |args| {
            Ok(if !exists.load(Ordering::SeqCst) {
                Value::Bool(false)
            } else if args[2] == streams(">") {
                read_reply("1-0", ONE)
            } else {
                empty()
            })
        }),
    );

    let exists = Arc::clone(&group_exists);
    redis.on(
        "xpending",
        Expect::any().callback(move |_| {
            Ok(if exists.load(Ordering::SeqCst) {
                empty()
            } else {
                Value::Bool(false)
            })
        }),
    );

    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![("claim_interval", Value::Int(0))]),
        Some(&redis),
    );
    assert_eq!(vec!["1-0"], get_ids(&connection, 1));

    // the stream and its group are lost, like when Redis restarts without persistence
    group_exists.store(false, Ordering::SeqCst);

    assert_eq!(vec!["1-0"], get_ids(&connection, 1));
}

fn without_auto_setup() -> PhpArray {
    options(vec![("auto_setup", Value::Bool(false))])
}

#[test]
fn testGetDoesNotRunSetupWhenTheGroupIsGoneWithoutAutoSetup() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xgroup", Expect::never());
    redis.on("xreadgroup", Expect::once().returns(false));
    redis.on("getLastError", Expect::any().returns(NOGROUP));

    let connection = from_dsn(
        "redis://localhost/queue",
        &without_auto_setup(),
        Some(&redis),
    );

    let e = error(connection.get(1));
    assert!(e.is_a(TRANSPORT));
    assert!(e.message().to_string().contains("NOGROUP"));
}

#[test]
fn testFindAllInBatchesReadsTheStreamInBatches() {
    let redis = Arc::new(create_redis_mock());
    let entries: Vec<(String, Value)> = (0..150)
        .map(|sequence| {
            (
                format!("1234567890-{sequence}"),
                message_data(&envelope_json(&sequence.to_string(), empty())),
            )
        })
        .collect();
    let slice = |entries: &[(String, Value)]| {
        map(entries
            .iter()
            .map(|(id, data)| (id.as_str(), data.clone()))
            .collect())
    };

    redis.on(
        "xRevRange",
        Expect::once()
            .with(vec![
                Value::from("queue"),
                Value::from("+"),
                Value::from("-"),
                Value::Int(1),
            ])
            .returns(slice(&entries[149..])),
    );
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let all = entries.clone();
    redis.on(
        "xRange",
        Expect::any().callback(move |args| {
            seen.lock().unwrap().push(args.to_vec());
            let start = string_of(&args[1]);
            let from = start
                .split_once('-')
                .and_then(|(_, sequence)| sequence.parse::<usize>().ok())
                .unwrap_or(0);
            Ok(slice(&all[from..all.len().min(from + 100)]))
        }),
    );

    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert_eq!(
        entries.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
        connection
            .find_all_in_batches()
            .map(|message| string_of(&message.unwrap().id))
            .collect::<Vec<_>>()
    );
    let call = |start: &str| {
        vec![
            Value::from("queue"),
            Value::from(start),
            Value::from("1234567890-149"),
            Value::Int(100),
        ]
    };
    assert_eq!(
        vec![call("-"), call("1234567890-100")],
        *calls.lock().unwrap_or_else(PoisonError::into_inner)
    );
}

fn new_message(body: impl Into<Value>, headers: Value, delay_in_ms: i64) -> NewMessage {
    NewMessage {
        body: body.into(),
        headers,
        delay_in_ms,
    }
}

/// `[$key => [$body, [], $delay], ...]`.
fn new_messages(messages: &[(&str, &str, i64)]) -> Vec<(Key, NewMessage)> {
    messages
        .iter()
        .map(|&(key, body, delay)| (Key::from(key), new_message(body, empty(), delay)))
        .collect()
}

fn batch_connection(redis: &Arc<MockRedis>) -> Connection {
    from_dsn(
        "redis://localhost/queue",
        &without_auto_setup(),
        Some(redis),
    )
}

/// The keys of the ids and of the exceptions.
fn keys_of<T>(list: &[(Key, T)]) -> Vec<Key> {
    list.iter().map(|(key, _)| key.clone()).collect()
}

fn keys(names: &[&str]) -> Vec<Key> {
    names.iter().map(|&name| Key::from(name)).collect()
}

#[test]
fn testAddBatch() {
    let redis = Arc::new(create_redis_mock());
    let commands = Arc::new(Mutex::new(Vec::new()));

    redis.on("pipeline", Expect::once());
    for name in ["xadd", "rawCommand"] {
        let commands = Arc::clone(&commands);
        redis.on(
            name,
            Expect::any().callback(move |args| {
                commands.lock().unwrap().push((name, args.to_vec()));
                Ok(Value::Null)
            }),
        );
    }
    redis.on(
        "exec",
        Expect::once().returns(list_of(vec![
            Value::from("1-0"),
            Value::Int(1),
            Value::from("1-1"),
        ])),
    );

    let connection = from_dsn(
        "redis://localhost/queue?stream_max_entries=20000",
        &without_auto_setup(),
        Some(&redis),
    );

    let batch = connection
        .add_batch(&[
            (Key::from("a"), new_message("1", empty(), 0)),
            (
                Key::from("b"),
                new_message("2", map(vec![("foo", Value::from("bar"))]), 100),
            ),
            (Key::from("c"), new_message("3", empty(), 0)),
        ])
        .unwrap();

    assert!(batch.exceptions.is_empty());
    assert_eq!(keys(&["a", "b", "c"]), keys_of(&batch.ids));
    assert_eq!("1-0", batch.ids[0].1);
    assert_eq!("1-1", batch.ids[2].1);

    let commands = commands.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(3, commands.len());
    let xadd = |body: &str| {
        (
            "xadd",
            vec![
                Value::from("queue"),
                Value::from("*"),
                message_data(&envelope_json(body, empty())),
                Value::Int(20000),
                Value::Bool(true),
            ],
        )
    };
    assert_eq!(xadd("1"), commands[0]);
    assert_eq!(xadd("3"), commands[2]);
    let (name, args) = &commands[1];
    assert_eq!("rawCommand", *name);
    assert_eq!(
        ["ZADD", "queue__queue", "NX"].map(Value::from).as_slice(),
        &args[..3]
    );
    assert_eq!(
        map(vec![
            ("body", Value::from("2")),
            ("headers", map(vec![("foo", Value::from("bar"))])),
            ("uniqid", Value::from(batch.ids[1].1.as_str())),
        ]),
        php2rs_compatibility_tools::value::json::decode_assoc(
            string_of(&args[4]).as_bytes(),
            512,
            false
        )
        .unwrap()
    );
}

#[test]
fn testAddBatchReportsFailedCommands() {
    const WRONGTYPE: &str = "WRONGTYPE Operation against a key holding the wrong kind of value";
    let redis = Arc::new(create_redis_mock());

    let exception = redis_exception("ERR from the pipeline");
    redis.on(
        "exec",
        Expect::once().returns(list_of(vec![
            Value::from("1-0"),
            Value::Bool(false),
            Value::from("1-2"),
            Value::Bool(false),
            Value::Null,
        ])),
    );
    *redis.exec_exception.lock().unwrap() = Some((4, Arc::clone(&exception)));
    redis.on("getLastError", Expect::any().returns(WRONGTYPE));
    redis.on("clearLastError", Expect::once());

    let batch = batch_connection(&redis)
        .add_batch(&new_messages(&[
            ("a", "1", 0),
            ("b", "2", 0),
            ("c", "3", 0),
            ("d", "4", 100),
            ("e", "5", 0),
        ]))
        .unwrap();

    assert_eq!(
        vec![
            (Key::from("a"), "1-0".to_owned()),
            (Key::from("c"), "1-2".to_owned())
        ],
        batch.ids
    );
    assert_eq!(keys(&["b", "d", "e"]), keys_of(&batch.exceptions));
    let messages: Vec<String> = batch
        .exceptions
        .iter()
        .map(|(_, e)| {
            assert!(e.is_a(TRANSPORT));
            e.message().to_string()
        })
        .collect();
    assert_eq!(
        vec![WRONGTYPE, WRONGTYPE, "ERR from the pipeline"],
        messages
    );
    assert!(Arc::ptr_eq(
        &exception,
        &batch.exceptions[2].1.previous().unwrap()
    ));
}

#[test]
fn testAddBatchReportsMessagesThatCannotBeEncoded() {
    let redis = Arc::new(create_redis_mock());

    redis.on(
        "xadd",
        Expect::once().with(vec![
            Value::from("queue"),
            Value::from("*"),
            message_data(ONE),
        ]),
    );
    redis.on(
        "exec",
        Expect::once().returns(list_of(vec![Value::from("1-0")])),
    );

    let batch = batch_connection(&redis)
        .add_batch(&[
            (
                Key::from("a"),
                new_message(Value::String(b"\xB1\x31".as_slice().into()), empty(), 0),
            ),
            (Key::from("b"), new_message("1", empty(), 0)),
        ])
        .unwrap();

    assert_eq!(vec![(Key::from("b"), "1-0".to_owned())], batch.ids);
    assert_eq!(keys(&["a"]), keys_of(&batch.exceptions));
    let e = &batch.exceptions[0].1;
    assert!(e.is_a(TRANSPORT));
    assert_eq!(
        "Malformed UTF-8 characters, possibly incorrectly encoded",
        e.message().to_string()
    );
}

/// `array_fill(0, $count, [$body, [], 0])`.
fn filled(count: i64, body: &str) -> Vec<(Key, NewMessage)> {
    (0..count)
        .map(|i| (Key::from(i), new_message(body, empty(), 0)))
        .collect()
}

/// `array_fill(0, $commands, '1-0')`.
fn filled_results(commands: usize) -> Value {
    list_of(vec![Value::from("1-0"); commands])
}

#[rstest]
#[case::by_commands(filled(1001, "1"), &[1000, 1])]
#[case::by_size(filled(3, &"a".repeat(400_000)), &[2, 1])]
fn testAddBatchSplitsPipelines(
    #[case] messages: Vec<(Key, NewMessage)>,
    #[case] pipelines: &[usize],
) {
    let redis = Arc::new(create_redis_mock());

    redis.on("pipeline", Expect::exactly(pipelines.len()));
    redis.on(
        "exec",
        Expect::exactly(pipelines.len()).consecutive(
            pipelines
                .iter()
                .map(|&commands| filled_results(commands))
                .collect(),
        ),
    );

    let batch = batch_connection(&redis).add_batch(&messages).unwrap();

    assert_eq!(messages.len(), batch.ids.len());
    assert!(batch.exceptions.is_empty());
}

/// Upstream's mock also expects `discard()`, which is the client's part
/// here.
#[test]
fn testAddBatchStopsAtTheFirstFailingPipeline() {
    let redis = Arc::new(create_redis_mock());

    let exception = redis_exception("Connection closed");
    let mut results =
        std::collections::VecDeque::from([Ok(filled_results(1000)), Err(Arc::clone(&exception))]);
    redis.on("pipeline", Expect::exactly(2));
    redis.on(
        "exec",
        Expect::exactly(2).callback(move |_| results.pop_front().expect("an unexpected call")),
    );

    let batch = batch_connection(&redis)
        .add_batch(&filled(2001, "1"))
        .unwrap();

    assert_eq!(
        (0..1000).map(Key::from).collect::<Vec<_>>(),
        keys_of(&batch.ids)
    );
    assert_eq!(
        (1000..2001).map(Key::from).collect::<Vec<_>>(),
        keys_of(&batch.exceptions)
    );
    let (first, last) = (&batch.exceptions[0].1, &batch.exceptions[1000].1);
    assert!(first.is_a(TRANSPORT));
    assert_eq!("Connection closed", first.message().to_string());
    assert!(Arc::ptr_eq(&exception, &first.previous().unwrap()));
    assert!(Arc::ptr_eq(first, last));
}

#[test]
fn testAddBatchReportsPipelinesWithoutResults() {
    let redis = Arc::new(create_redis_mock());

    redis.on("exec", Expect::once().returns(false));
    redis.on("getLastError", Expect::any().returns("Connection lost"));
    redis.on("clearLastError", Expect::once());

    let batch = batch_connection(&redis)
        .add_batch(&new_messages(&[("a", "1", 0), ("b", "2", 0)]))
        .unwrap();

    assert_eq!(0, batch.ids.len());
    assert_eq!(keys(&["a", "b"]), keys_of(&batch.exceptions));
    let (a, b) = (&batch.exceptions[0].1, &batch.exceptions[1].1);
    assert!(a.is_a(TRANSPORT));
    assert_eq!("Connection lost", a.message().to_string());
    assert!(Arc::ptr_eq(a, b));
}

#[test]
fn testAddBatchOnRedisClusterSendsMessagesOneByOne() {
    let redis = Arc::new(MockRedis::cluster());

    let exception = redis_cluster_exception("Connection lost");
    let mut results =
        std::collections::VecDeque::from([Ok(Value::from("1-0")), Err(Arc::clone(&exception))]);
    redis.on(
        "xadd",
        Expect::exactly(2).callback(move |_| results.pop_front().expect("an unexpected call")),
    );
    redis.on(
        "rawCommand",
        Expect::once()
            .with(
                ["queue__queue", "ZADD", "queue__queue", "NX"]
                    .map(Value::from)
                    .to_vec(),
            )
            .returns(Value::Int(1)),
    );

    let batch = batch_connection(&redis)
        .add_batch(&new_messages(&[
            ("a", "1", 0),
            ("b", "2", 100),
            ("c", "3", 0),
            ("d", "4", 0),
        ]))
        .unwrap();

    assert_eq!(keys(&["a", "b"]), keys_of(&batch.ids));
    assert_eq!("1-0", batch.ids[0].1);
    assert_eq!(keys(&["c", "d"]), keys_of(&batch.exceptions));
    let (c, d) = (&batch.exceptions[0].1, &batch.exceptions[1].1);
    assert!(c.is_a(TRANSPORT));
    assert_eq!("Connection lost", c.message().to_string());
    assert!(Arc::ptr_eq(&exception, &c.previous().unwrap()));
    assert!(Arc::ptr_eq(c, d));
}

/// A mock whose stream has no message for the consumer.
fn create_redis_mock_without_messages() -> MockRedis {
    let redis = create_redis_mock();
    redis.on("rawCommand", Expect::any().returns(0));
    redis.on("xreadgroup", Expect::any().returns(empty()));
    redis
}

#[test]
fn testRecoveryReportsPendingFailure() {
    let redis = Arc::new(create_redis_mock_without_messages());
    redis.on("xpending", Expect::any().returns(false));
    redis.on("getLastError", Expect::any().returns("XPENDING failed"));
    redis.on("clearLastError", Expect::once());

    let connection = from_dsn(
        "redis://localhost/queue",
        &without_auto_setup(),
        Some(&redis),
    );
    assert_transport(&error(connection.get(1)), "XPENDING failed");
}

#[test]
fn testRecoveryReportsClaimFailure() {
    let redis = Arc::new(create_redis_mock_without_messages());
    redis.on(
        "xpending",
        Expect::any().returns(pending("1-0", "other", 3_600_001)),
    );
    redis.on("xclaim", Expect::any().returns(false));
    redis.on("getLastError", Expect::any().returns("XCLAIM failed"));
    redis.on("clearLastError", Expect::once());

    let connection = from_dsn(
        "redis://localhost/queue",
        &without_auto_setup(),
        Some(&redis),
    );
    assert_transport(&error(connection.get(1)), "XCLAIM failed");
}

#[rstest]
#[case::ack(Connection::ack)]
#[case::reject(Connection::reject)]
fn testCleanupFailureDoesNotUndoAcknowledgement(
    #[case] method: fn(&Connection, &str) -> Result<(), Throwable>,
) {
    let redis = Arc::new(create_redis_mock());
    redis.on("xack", Expect::once().returns(1));
    redis.on(
        "xdel",
        Expect::once().throws(redis_exception("Connection lost")),
    );

    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![
            ("delete_after_ack", Value::Bool(true)),
            ("delete_after_reject", Value::Bool(true)),
        ]),
        Some(&redis),
    );
    method(&connection, "1").unwrap();
}

#[test]
fn testSetupReportsGroupCreationFailure() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xgroup", Expect::any().returns(false));
    redis.on(
        "getLastError",
        Expect::any().returns("OOM command not allowed when used memory > maxmemory."),
    );
    let connection = from_dsn("redis://localhost/queue", &PhpArray::new(), Some(&redis));

    assert_transport(&error(connection.setup()), "OOM command not allowed");
}

#[test]
fn testSetupAcceptsExistingConsumerGroup() {
    let redis = Arc::new(create_redis_mock());
    redis.on("xgroup", Expect::any().returns(false));
    redis.on(
        "getLastError",
        Expect::any().returns("BUSYGROUP Consumer Group name already exists"),
    );
    redis.on("clearLastError", Expect::once());
    let connection = from_dsn(
        "redis://localhost/queue",
        &options(vec![
            ("delete_after_ack", Value::Bool(false)),
            ("delete_after_reject", Value::Bool(false)),
        ]),
        Some(&redis),
    );

    connection.setup().unwrap();
}
