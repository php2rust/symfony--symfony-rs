//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisExtIntegrationTest.php.
//!
//! The tests run against the Redis server of `MESSENGER_REDIS_DSN` and
//! skip without it, as upstream. They share the server's `messages`
//! stream, so they run one at a time ([`serial`]). Upstream's
//! `time-sensitive` group mocks `sleep()`; here the tests sleep for real.
//! The partial mocks of `\Redis` (`onlyMethods(['xadd', 'rawCommand'])`)
//! are [`PartialRedis`]: a real client with those two methods replaced.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisExtIntegrationTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, MutexGuard};
use std::thread::sleep;
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_redis_messenger::transport::{
    AddCommand, Client, ConnectArgs, Connection, ConnectionInterface, Message, PhpRedis,
    RedisClient, RedisReceivedStamp, RedisReceiver, RedisResult, RedisTransport,
};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, downcast};
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::CloseableTransportInterface;
use symfony_messenger::transport::receiver::{ListableReceiverInterface, ReceiverInterface};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::{
    DUMMY_MESSAGE, assert_object_equals, dummy, dummy_headers, json_encode, map, redis_exception,
    serial, string_of,
};

const TRANSPORT: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// Upstream's `$this->redis` and `$this->connection`, made by `setUp()`.
struct Context {
    redis: Arc<PhpRedis>,
    connection: Arc<Connection>,
    dsn: String,
    _serial: MutexGuard<'static, ()>,
}

/// `setUp()`: `None` when the test is skipped.
fn set_up() -> Option<Context> {
    let guard = serial();
    let Ok(dsn) = std::env::var("MESSENGER_REDIS_DSN") else {
        eprintln!("skipped: The \"MESSENGER_REDIS_DSN\" environment variable is required.");
        return None;
    };
    let redis = create_redis_client();
    let connection = match Connection::from_dsn(&dsn, &PhpArray::new(), Some(client(&redis))) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("skipped: {}", e.message());
            return None;
        }
    };
    if let Err(e) = connection.cleanup().and_then(|()| connection.setup()) {
        eprintln!("skipped: {}", e.message());
        return None;
    }
    Some(Context {
        redis,
        connection: Arc::new(connection),
        dsn,
        _serial: guard,
    })
}

/// `createRedisClient()`.
fn create_redis_client() -> Arc<PhpRedis> {
    Arc::new(PhpRedis::new())
}

fn client(redis: &Arc<PhpRedis>) -> Client {
    Arc::clone(redis) as Client
}

fn options(pairs: Vec<(&str, Value)>) -> PhpArray {
    match map(pairs) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

/// `['message' => json_encode(['body' => $body, 'headers' => $headers])]`.
fn data(body: &str, headers: Value) -> Value {
    map(vec![(
        "message",
        Value::from(
            json_encode(&map(vec![
                ("body", Value::from(body)),
                ("headers", headers),
            ]))
            .as_str(),
        ),
    )])
}

fn no_headers() -> Value {
    Value::Array(PhpArray::new())
}

fn add(connection: &Connection, body: &str, headers: &Value, delay: i64) {
    connection.add(&Value::from(body), headers, delay).unwrap();
}

/// `$connection->get()`.
fn get(connection: &Connection) -> Option<Vec<Message>> {
    connection.get(1).unwrap()
}

fn first_data(message: Option<Vec<Message>>) -> Value {
    message.expect("a message")[0].data.clone()
}

fn first_id(message: Option<&Vec<Message>>) -> String {
    string_of(&message.expect("a message")[0].id)
}

/// `getConnectionStream()`.
fn stream(connection: &Connection) -> String {
    connection.properties().stream
}

/// `getConnectionGroup()`.
fn group(connection: &Connection) -> String {
    connection.properties().group
}

fn raw(redis: &PhpRedis, key: &str, command: &str, args: &[Value]) -> Value {
    redis.raw_command(key, command, args).unwrap()
}

fn assert_transport_exception<T: std::fmt::Debug>(
    result: symfony_messenger::exception::Result<T>,
    message: &str,
) {
    match result {
        Err(e) => assert!(e.is_a(TRANSPORT), "{e:?}"),
        Ok(v) => panic!("{message} {v:?}"),
    }
}

/// `skipIfRedisClusterUnavailable()`: the cluster hosts, `None` to skip.
fn cluster_hosts() -> Option<Vec<String>> {
    let hosts: Vec<String> = std::env::var("REDIS_CLUSTER_HOSTS")
        .unwrap_or_default()
        .split(' ')
        .filter(|h| !h.is_empty())
        .map(str::to_owned)
        .collect();
    match symfony_cache::php_redis_cluster::RedisCluster::connect(&hosts, 0.0, 0.0, None) {
        Ok(_) if !hosts.is_empty() => Some(hosts),
        Ok(_) => {
            eprintln!("skipped: Must pass seeds");
            None
        }
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

fn host_list(hosts: &[String]) -> Value {
    let mut list = PhpArray::new();
    for host in hosts {
        let _ = list.push(Value::from(host.as_str()));
    }
    Value::Array(list)
}

type XaddFn =
    dyn Fn(&str, &str, &PhpArray, Option<(i64, bool)>) -> RedisResult<Value> + Send + Sync;
type RawCommandFn = dyn Fn(&str, &str, &[Value]) -> RedisResult<Value> + Send + Sync;

/// `$this->getMockBuilder(\Redis::class)->onlyMethods([...])->getMock()`:
/// a new `\Redis` whose `xadd()` (and `rawCommand()`) are replaced.
struct PartialRedis {
    real: PhpRedis,
    xadd: Box<XaddFn>,
    raw_command: Option<Box<RawCommandFn>>,
    xadd_calls: AtomicUsize,
}

impl Drop for PartialRedis {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(
                1,
                self.xadd_calls.load(Ordering::SeqCst),
                "Expectation failed for method name is \"xadd\" when invoked 1 time"
            );
        }
    }
}

impl RedisClient for PartialRedis {
    fn is_connected(&self) -> bool {
        self.real.is_connected()
    }

    fn connect(&self, persistent: bool, args: &ConnectArgs) -> RedisResult<bool> {
        self.real.connect(persistent, args)
    }

    fn set_option(&self, option: i64, value: &Value) -> RedisResult<bool> {
        self.real.set_option(option, value)
    }

    fn auth(&self, credentials: &Value) -> RedisResult<bool> {
        self.real.auth(credentials)
    }

    fn select(&self, db: i64) -> RedisResult<bool> {
        self.real.select(db)
    }

    fn get_last_error(&self) -> Option<String> {
        self.real.get_last_error()
    }

    fn clear_last_error(&self) {
        self.real.clear_last_error();
    }

    fn xadd(
        &self,
        key: &str,
        id: &str,
        values: &PhpArray,
        max_len: Option<(i64, bool)>,
    ) -> RedisResult<Value> {
        self.xadd_calls.fetch_add(1, Ordering::SeqCst);
        (self.xadd)(key, id, values, max_len)
    }

    fn xreadgroup(
        &self,
        group: &str,
        consumer: &str,
        streams: &PhpArray,
        count: i64,
        block: i64,
    ) -> RedisResult<Value> {
        self.real.xreadgroup(group, consumer, streams, count, block)
    }

    fn xpending(
        &self,
        key: &str,
        group: &str,
        start: &str,
        end: &str,
        count: i64,
    ) -> RedisResult<Value> {
        self.real.xpending(key, group, start, end, count)
    }

    fn xclaim(
        &self,
        key: &str,
        group: &str,
        consumer: &str,
        min_idle: i64,
        ids: &[String],
        options: &[&str],
    ) -> RedisResult<Value> {
        self.real
            .xclaim(key, group, consumer, min_idle, ids, options)
    }

    fn xack(&self, key: &str, group: &str, ids: &[String]) -> RedisResult<Value> {
        self.real.xack(key, group, ids)
    }

    fn xdel(&self, key: &str, ids: &[String]) -> RedisResult<Value> {
        self.real.xdel(key, ids)
    }

    fn xgroup(
        &self,
        operation: &str,
        key: &str,
        group: &str,
        id: &Value,
        mkstream: bool,
    ) -> RedisResult<Value> {
        self.real.xgroup(operation, key, group, id, mkstream)
    }

    fn xinfo(&self, operation: &str, key: &str) -> RedisResult<Value> {
        self.real.xinfo(operation, key)
    }

    fn xrange(&self, key: &str, start: &str, end: &str, count: Option<i64>) -> RedisResult<Value> {
        self.real.xrange(key, start, end, count)
    }

    fn xrevrange(&self, key: &str, end: &str, start: &str, count: i64) -> RedisResult<Value> {
        self.real.xrevrange(key, end, start, count)
    }

    fn pipeline(&self, commands: &[AddCommand]) -> RedisResult<Option<Vec<RedisResult<Value>>>> {
        self.real.pipeline(commands)
    }

    fn raw_command(&self, key: &str, command: &str, args: &[Value]) -> RedisResult<Value> {
        match &self.raw_command {
            Some(raw_command) => raw_command(key, command, args),
            None => self.real.raw_command(key, command, args),
        }
    }

    fn eval(&self, script: &str, args: &[Value], num_keys: usize) -> RedisResult<Value> {
        self.real.eval(script, args, num_keys)
    }

    fn unlink(&self, keys: &[&str]) -> RedisResult<Value> {
        self.real.unlink(keys)
    }

    fn del(&self, keys: &[&str]) -> RedisResult<Value> {
        self.real.del(keys)
    }
}

#[test]
fn testConnectionSendAndGet() {
    let Some(ctx) = set_up() else { return };
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        0,
    );
    let message = get(&ctx.connection);
    assert_eq!(
        data("{\"message\": \"Hi\"}", dummy_headers()),
        first_data(message)
    );
}

#[test]
fn testGetTheFirstAvailableMessage() {
    let Some(ctx) = set_up() else { return };
    add(
        &ctx.connection,
        "{\"message\": \"Hi1\"}",
        &dummy_headers(),
        0,
    );
    add(
        &ctx.connection,
        "{\"message\": \"Hi2\"}",
        &dummy_headers(),
        0,
    );
    let message = get(&ctx.connection);
    assert_eq!(
        data("{\"message\": \"Hi1\"}", dummy_headers()),
        first_data(message)
    );
    let message = get(&ctx.connection);
    assert_eq!(
        data("{\"message\": \"Hi2\"}", dummy_headers()),
        first_data(message)
    );
}

#[test]
fn testConnectionSendWithSameContent() {
    let Some(ctx) = set_up() else { return };
    let body = "{\"message\": \"Hi\"}";

    add(&ctx.connection, body, &dummy_headers(), 0);
    add(&ctx.connection, body, &dummy_headers(), 0);

    let message = get(&ctx.connection);
    assert_eq!(data(body, dummy_headers()), first_data(message));

    let message = get(&ctx.connection);
    assert_eq!(data(body, dummy_headers()), first_data(message));
}

#[test]
fn testConnectionSendAndGetDelayed() {
    let Some(ctx) = set_up() else { return };
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        500,
    );
    let message = get(&ctx.connection);
    assert!(message.is_none());
    sleep(Duration::from_secs(2));
    let message = get(&ctx.connection);
    assert_eq!(
        data("{\"message\": \"Hi\"}", dummy_headers()),
        first_data(message)
    );
}

#[test]
fn testConnectionSendDelayedMessagesWithSameContent() {
    let Some(ctx) = set_up() else { return };
    let body = "{\"message\": \"Hi\"}";

    add(&ctx.connection, body, &dummy_headers(), 500);
    add(&ctx.connection, body, &dummy_headers(), 500);
    sleep(Duration::from_secs(2));
    let message = get(&ctx.connection);
    assert_eq!(data(body, dummy_headers()), first_data(message));

    let message = get(&ctx.connection);
    assert_eq!(data(body, dummy_headers()), first_data(message));
}

#[test]
fn testDelayedMessageIsNotLostWhenAddingItToTheStreamFails() {
    let Some(ctx) = set_up() else { return };
    let body = "{\"message\": \"Hi\"}";
    let stream = stream(&ctx.connection);

    add(&ctx.connection, body, &dummy_headers(), 500);
    sleep(Duration::from_secs(2));

    // make XADD fail by exhausting the stream IDs, reading the stream still works
    raw(
        &ctx.redis,
        &stream,
        "XSETID",
        &[
            Value::from(stream.as_str()),
            Value::from("18446744073709551615-18446744073709551615"),
        ],
    );

    assert_transport_exception(
        ctx.connection.get(1),
        "Adding the message to the stream should have failed.",
    );

    ctx.redis.del(&[stream.as_str()]).unwrap();
    ctx.connection.setup().unwrap();

    let message = get(&ctx.connection);
    assert!(message.is_some(), "The delayed message has been lost.");
    assert_eq!(data(body, dummy_headers()), first_data(message));
}

#[test]
fn testStreamIsConsumedWhenAddingDelayedMessagesToItFails() {
    let Some(ctx) = set_up() else { return };
    let body = "{\"message\": \"Hi\"}";
    let delayed_body = "{\"message\": \"Delayed\"}";
    let stream = stream(&ctx.connection);

    add(&ctx.connection, delayed_body, &dummy_headers(), 500);
    add(&ctx.connection, body, &dummy_headers(), 0);
    sleep(Duration::from_secs(2));

    raw(
        &ctx.redis,
        &stream,
        "XSETID",
        &[
            Value::from(stream.as_str()),
            Value::from("18446744073709551615-18446744073709551615"),
        ],
    );

    let message = get(&ctx.connection);
    assert!(
        message.is_some(),
        "The message already in the stream should have been consumed."
    );
    assert_eq!(data(body, dummy_headers()), first_data(message));

    assert_transport_exception(
        ctx.connection.get(1),
        "Adding the delayed message to the stream should have failed.",
    );

    let queue = format!("{stream}__queue");
    assert_eq!(
        Value::Int(1),
        raw(&ctx.redis, &queue, "ZCARD", &[Value::from(queue.as_str())]),
        "The delayed message should still be in the sorted set."
    );

    ctx.redis.del(&[stream.as_str()]).unwrap();
    ctx.connection.setup().unwrap();

    let message = get(&ctx.connection);
    assert!(message.is_some(), "The delayed message has been lost.");
    assert_eq!(data(delayed_body, dummy_headers()), first_data(message));
}

#[test]
fn testAbandonedDelayedMessageIsRetriedAfterRedeliverTimeout() {
    let Some(ctx) = set_up() else { return };
    let body = "{\"message\": \"Hi\"}";

    add(&ctx.connection, body, &dummy_headers(), 500);
    sleep(Duration::from_secs(2));

    let connection_lost = Arc::new(AtomicBool::new(false));
    let lost = Arc::clone(&connection_lost);
    let real = Arc::clone(&ctx.redis);
    let redis = Arc::new(PartialRedis {
        real: PhpRedis::new(),
        xadd: Box::new(move |_, _, _, _| {
            lost.store(true, Ordering::SeqCst);
            Err(redis_exception("Connection lost"))
        }),
        raw_command: Some(Box::new(move |key, command, args| {
            if connection_lost.load(Ordering::SeqCst) {
                return Err(redis_exception("Connection lost"));
            }
            real.raw_command(key, command, args)
        })),
        xadd_calls: AtomicUsize::new(0),
    });
    let connection = Connection::from_dsn(
        &ctx.dsn,
        &options(vec![("redeliver_timeout", Value::Int(1))]),
        Some(Arc::clone(&redis) as Client),
    )
    .unwrap();

    assert_transport_exception(
        connection.get(1),
        "Adding the message to the stream should have failed.",
    );

    assert!(
        get(&ctx.connection).is_none(),
        "The message should not be available before redeliver_timeout."
    );

    sleep(Duration::from_secs(2));

    let message = get(&ctx.connection);
    assert!(message.is_some(), "The delayed message has been lost.");
    assert_eq!(data(body, dummy_headers()), first_data(message));
}

#[test]
fn testDelayedMessageIsNotMovedTwiceWithZeroRedeliverTimeout() {
    let Some(ctx) = set_up() else { return };
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        500,
    );
    sleep(Duration::from_secs(2));

    let outer = Arc::clone(&ctx.connection);
    let real = Arc::clone(&ctx.redis);
    let redis = Arc::new(PartialRedis {
        real: PhpRedis::new(),
        xadd: Box::new(move |key, id, values, max_len| {
            outer.get(1).unwrap();

            real.xadd(key, id, values, max_len)
        }),
        raw_command: None,
        xadd_calls: AtomicUsize::new(0),
    });
    let connection = Connection::from_dsn(
        &ctx.dsn,
        &options(vec![("redeliver_timeout", Value::Int(0))]),
        Some(Arc::clone(&redis) as Client),
    )
    .unwrap();

    connection.get(1).unwrap();

    let stream = stream(&ctx.connection);
    assert_eq!(
        Value::Int(1),
        raw(&ctx.redis, &stream, "XLEN", &[Value::from(stream.as_str())])
    );
}

#[test]
fn testMalformedDelayedMessageDoesNotBlockTheTransport() {
    let Some(ctx) = set_up() else { return };
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        0,
    );
    let queue = format!("{}__queue", stream(&ctx.connection));
    raw(
        &ctx.redis,
        &queue,
        "ZADD",
        &[
            Value::from(queue.as_str()),
            Value::from("0"),
            Value::from("not json"),
        ],
    );

    let message = get(&ctx.connection);
    assert_eq!(
        data("{\"message\": \"Hi\"}", dummy_headers()),
        first_data(message)
    );

    let message = get(&ctx.connection);
    assert_eq!(data("not json", no_headers()), first_data(message));
}

#[rstest]
#[case::body("{\"body\":{\"id\":42}}")]
#[case::headers("{\"body\":\"order\",\"headers\":\"external\"}")]
fn testDelayedExternalPayloadDoesNotBlockTheTransport(#[case] payload: &str) {
    let Some(ctx) = set_up() else { return };
    add(&ctx.connection, "ready", &no_headers(), 0);
    let queue = format!("{}__queue", stream(&ctx.connection));
    raw(
        &ctx.redis,
        &queue,
        "ZADD",
        &[
            Value::from(queue.as_str()),
            Value::from("0"),
            Value::from(payload),
        ],
    );

    assert_eq!(
        data("ready", no_headers()),
        first_data(get(&ctx.connection))
    );
    assert_eq!(
        data(payload, no_headers()),
        first_data(get(&ctx.connection))
    );
}

#[test]
fn testConnectionBelowRedeliverTimeout() {
    let Some(ctx) = set_up() else { return };
    // lower redeliver timeout and claim interval
    let connection =
        Connection::from_dsn(&ctx.dsn, &PhpArray::new(), Some(client(&ctx.redis))).unwrap();

    connection.cleanup().unwrap();
    connection.setup().unwrap();

    // Add two messages
    add(&connection, "{\"message\": \"Hi\"}", &dummy_headers(), 0);

    // Read first message with other consumer
    let mut streams = PhpArray::new();
    streams.insert(stream(&connection), Value::from(">"));
    ctx.redis
        .xreadgroup(&group(&connection), "other-consumer2", &streams, 1, -1)
        .unwrap();

    // Queue will not have any messages yet
    assert!(get(&connection).is_none());
}

#[test]
fn testConnectionClaimAndRedeliver() {
    let Some(ctx) = set_up() else { return };
    // lower redeliver timeout and claim interval
    let connection = Connection::from_dsn(
        &ctx.dsn,
        &options(vec![
            ("redeliver_timeout", Value::Int(0)),
            ("claim_interval", Value::Int(500)),
        ]),
        Some(client(&ctx.redis)),
    )
    .unwrap();

    connection.cleanup().unwrap();
    connection.setup().unwrap();

    let body1 = "{\"message\": \"Hi\"}";
    let body2 = "{\"message\": \"Bye\"}";

    // Add two messages
    add(&connection, body1, &dummy_headers(), 0);
    add(&connection, body2, &dummy_headers(), 0);

    // Read first message with other consumer
    let mut streams = PhpArray::new();
    streams.insert(stream(&connection), Value::from(">"));
    ctx.redis
        .xreadgroup(&group(&connection), "other-consumer2", &streams, 1, -1)
        .unwrap();

    // Queue will return the pending message first because redeliver_timeout = 0
    let message = get(&connection);
    let id = first_id(message.as_ref());
    assert_eq!(data(body1, dummy_headers()), first_data(message));
    connection.ack(&id).unwrap();

    // Queue will return the second message
    let message = get(&connection);
    let id = first_id(message.as_ref());
    assert_eq!(data(body2, dummy_headers()), first_data(message));
    connection.ack(&id).unwrap();
}

/// `new Connection(['stream' => ..., 'group' => ..., 'consumer' =>
/// $consumer] + $options, $this->redis)`.
fn consumer_connection(ctx: &Context, consumer: &str, extra: Vec<(&str, Value)>) -> Connection {
    let mut pairs = vec![
        ("stream", Value::from(stream(&ctx.connection))),
        ("group", Value::from(group(&ctx.connection))),
        ("consumer", Value::from(consumer)),
    ];
    pairs.extend(extra);
    Connection::new(options(pairs), Some(client(&ctx.redis))).unwrap()
}

/// The consumers of `xpending($stream, $group, '-', '+', 1000)`.
fn pending_consumers(ctx: &Context) -> Vec<String> {
    let pending = ctx
        .redis
        .xpending(
            &stream(&ctx.connection),
            &group(&ctx.connection),
            "-",
            "+",
            1000,
        )
        .unwrap();
    let Value::Array(pending) = pending else {
        return vec![];
    };
    pending
        .values()
        .map(|message| match message {
            Value::Array(message) => string_of(message.get(&Key::Int(1)).unwrap()),
            _ => String::new(),
        })
        .collect()
}

#[rstest]
#[case::handled_by_another_consumer(1, "busy-consumer")]
#[case::handled_by_the_same_consumer(1, "consumer")]
#[case::more_than_one_page(250, "busy-consumer")]
fn testClaimAbandonedMessageBehindMessagesThatCannotBeClaimed(
    #[case] count: usize,
    #[case] holder_name: &str,
) {
    let Some(ctx) = set_up() else { return };
    let connection = consumer_connection(&ctx, "consumer", vec![("claim_interval", Value::Int(0))]);
    let other = consumer_connection(&ctx, holder_name, vec![]);
    let same = "consumer" == holder_name;
    let holder = if same { &connection } else { &other };

    for _ in 0..count {
        add(&connection, "{\"message\": \"held\"}", &dummy_headers(), 0);
        assert!(get(holder).is_some());
    }

    let id = connection
        .add(
            &Value::from("{\"message\": \"abandoned\"}"),
            &dummy_headers(),
            0,
        )
        .unwrap();
    let mut streams = PhpArray::new();
    streams.insert(stream(&connection), Value::from(">"));
    ctx.redis
        .xreadgroup(&group(&connection), "dead-consumer", &streams, 1, -1)
        .unwrap();
    // xclaim(..., 0, [$id], ['IDLE' => 3600001, 'JUSTID'])
    ctx.redis
        .xclaim(
            &stream(&connection),
            &group(&connection),
            "dead-consumer",
            0,
            std::slice::from_ref(&id),
            &["IDLE", "3600001", "JUSTID"],
        )
        .unwrap();

    assert_eq!(id, first_id(get(&connection).as_ref()));
    assert!(get(&connection).is_none());
    let held = pending_consumers(&ctx)
        .iter()
        .filter(|consumer| *consumer == holder_name)
        .count();
    assert_eq!(
        if same { count + 1 } else { count },
        held,
        "The messages that are being handled stay with their consumer."
    );
}

#[test]
fn testKeepaliveDoesNotTakeBackAMessageThatAnotherConsumerClaimed() {
    let Some(ctx) = set_up() else { return };
    let consumer = consumer_connection(&ctx, "consumer-a", vec![]);
    add(&consumer, "{\"message\": \"1\"}", &dummy_headers(), 0);
    let id = first_id(get(&consumer).as_ref());

    let other = consumer_connection(
        &ctx,
        "consumer-b",
        vec![("redeliver_timeout", Value::Int(0))],
    );
    assert_eq!(id, first_id(get(&other).as_ref()));

    consumer.keepalive(&id, None).unwrap();

    assert_eq!(vec!["consumer-b"], pending_consumers(&ctx));
}

/// The DSN and master of `REDIS_SENTINEL_HOSTS` and
/// `MESSENGER_REDIS_SENTINEL_MASTER`, `None` to skip.
fn sentinel() -> Option<(String, String)> {
    let Some(hosts) = std::env::var("REDIS_SENTINEL_HOSTS")
        .ok()
        .filter(|h| !h.is_empty())
    else {
        eprintln!("skipped: REDIS_SENTINEL_HOSTS env var is not defined.");
        return None;
    };
    let Some(master) = std::env::var("MESSENGER_REDIS_SENTINEL_MASTER")
        .ok()
        .filter(|m| !m.is_empty())
    else {
        eprintln!("skipped: MESSENGER_REDIS_SENTINEL_MASTER env var is not defined.");
        return None;
    };
    Some((
        format!("redis:?host[{}]", hosts.replace(' ', "]&host[")),
        master,
    ))
}

fn assert_add_get_reject_cleanup(connection: &Connection) {
    add(connection, "1", &no_headers(), 0);
    let message = get(connection);
    assert!(message.as_ref().is_some_and(|m| !m.is_empty()));
    let id = first_id(message.as_ref());
    assert_eq!(data("1", no_headers()), first_data(message));
    connection.reject(&id).unwrap();
    connection.cleanup().unwrap();
}

#[rstest]
#[case::case_0("sentinel")]
#[case::case_1("redis_sentinel")]
#[case::case_2("sentinel_master")]
fn testSentinel(#[case] sentinel_option_name: &str) {
    let Some(ctx) = set_up() else { return };
    let Some((dsn, master)) = sentinel() else {
        return;
    };

    let connection = Connection::from_dsn(
        &dsn,
        &options(vec![
            ("delete_after_ack", Value::Bool(true)),
            (sentinel_option_name, Value::from(master.as_str())),
        ]),
        Some(client(&ctx.redis)),
    )
    .unwrap();

    assert_add_get_reject_cleanup(&connection);
}

#[test]
fn testLazySentinel() {
    let Some(ctx) = set_up() else { return };
    let Some((dsn, master)) = sentinel() else {
        return;
    };

    let connection = Connection::from_dsn(
        &dsn,
        &options(vec![
            ("lazy", Value::Bool(true)),
            ("delete_after_ack", Value::Bool(true)),
            ("sentinel", Value::from(master.as_str())),
        ]),
        Some(client(&ctx.redis)),
    )
    .unwrap();

    assert_add_get_reject_cleanup(&connection);
}

#[test]
fn testLazyCluster() {
    let Some(_ctx) = set_up() else { return };
    let Some(hosts) = cluster_hosts() else { return };

    let connection = Connection::new(
        options(vec![
            ("lazy", Value::Bool(true)),
            ("host", host_list(&hosts)),
        ]),
        None,
    )
    .unwrap();

    assert_add_get_reject_cleanup(&connection);
}

#[test]
fn testDelayedMessageWithCluster() {
    let Some(_ctx) = set_up() else { return };
    let Some(hosts) = cluster_hosts() else { return };

    let connection = Connection::new(options(vec![("host", host_list(&hosts))]), None).unwrap();
    connection.cleanup().unwrap();

    add(&connection, "1", &no_headers(), 500);
    assert!(get(&connection).is_none());
    sleep(Duration::from_secs(2));
    let message = get(&connection);
    assert!(message.as_ref().is_some_and(|m| !m.is_empty()));
    let id = first_id(message.as_ref());
    assert_eq!(data("1", no_headers()), first_data(message));
    connection.ack(&id).unwrap();
    connection.cleanup().unwrap();
}

#[test]
fn testLazy() {
    let Some(_ctx) = set_up() else { return };
    let redis = create_redis_client();
    let connection = Connection::from_dsn(
        "redis://localhost/messenger-lazy?lazy=1",
        &PhpArray::new(),
        Some(client(&redis)),
    )
    .unwrap();

    add(&connection, "1", &no_headers(), 0);

    let message = get(&connection);
    redis.unlink(&["messenger-lazy"]).unwrap();
    assert!(message.as_ref().is_some_and(|m| !m.is_empty()));
    assert_eq!(data("1", no_headers()), first_data(message));
}

#[test]
fn testDbIndex() {
    let Some(_ctx) = set_up() else { return };
    let redis = create_redis_client();

    Connection::from_dsn(
        "redis://localhost/queue?dbindex=2",
        &PhpArray::new(),
        Some(client(&redis)),
    )
    .unwrap();

    assert_eq!(2, redis.inner().get_db_num().unwrap());
}

#[test]
fn testPersistentConnectionSelectsTheDefaultDatabase() {
    let Some(ctx) = set_up() else { return };
    let persistent_id = format!("messenger{:x}", std::process::id());

    Connection::from_dsn(
        &ctx.dsn,
        &options(vec![
            ("persistent_id", Value::from(persistent_id.as_str())),
            ("dbindex", Value::Int(2)),
        ]),
        None,
    )
    .unwrap()
    .close();

    let connection = Connection::from_dsn(
        &ctx.dsn,
        &options(vec![("persistent_id", Value::from(persistent_id.as_str()))]),
        None,
    )
    .unwrap();

    add(&connection, "{\"message\": \"Hi\"}", &dummy_headers(), 0);

    let message = get(&ctx.connection);
    connection.cleanup().unwrap();
    assert!(
        message.is_some(),
        "The message was not added to the default database."
    );
}

#[test]
fn testFromDsnWithMultipleHosts() {
    let Some(_ctx) = set_up() else { return };
    let Some(hosts) = cluster_hosts() else { return };

    let dsn = hosts
        .iter()
        .map(|host| format!("redis://{host}"))
        .collect::<Vec<_>>()
        .join(",");

    assert!(Connection::from_dsn(&dsn, &PhpArray::new(), None).is_ok());
}

#[test]
fn testJsonError() {
    let Some(_ctx) = set_up() else { return };
    let redis = create_redis_client();
    let connection = Connection::from_dsn(
        "redis://localhost/messenger-json-error",
        &PhpArray::new(),
        Some(client(&redis)),
    )
    .unwrap();
    let result = connection.add(
        &Value::String(php2rs_compatibility_tools::value::PhpString::from(
            b"\xB1\x31".to_vec(),
        )),
        &no_headers(),
        0,
    );
    redis.unlink(&["messenger-json-error"]).unwrap();
    let Err(e) = result else {
        panic!("Expected exception to be thrown.");
    };
    assert!(e.is_a(TRANSPORT), "{e:?}");
    assert_eq!(
        "Malformed UTF-8 characters, possibly incorrectly encoded",
        e.message().to_string()
    );
}

#[test]
fn testGetNonBlocking() {
    let Some(_ctx) = set_up() else { return };
    let redis = create_redis_client();

    let connection = Connection::from_dsn(
        "redis://localhost/messenger-getnonblocking",
        &options(vec![("sentinel", Value::Null)]),
        Some(client(&redis)),
    )
    .unwrap();

    assert!(get(&connection).is_none()); // no message, should return null immediately
    add(&connection, "1", &no_headers(), 0);
    let message = get(&connection);
    assert!(message.as_ref().is_some_and(|m| !m.is_empty()));
    connection.reject(&first_id(message.as_ref())).unwrap();
    redis.unlink(&["messenger-getnonblocking"]).unwrap();
}

#[test]
fn testGetAfterReject() {
    let Some(_ctx) = set_up() else { return };
    let redis = create_redis_client();
    let dsn = "redis://localhost/messenger-rejectthenget";
    let sentinel = options(vec![("sentinel", Value::Null)]);
    let connection = Connection::from_dsn(dsn, &sentinel, Some(client(&redis))).unwrap();

    add(&connection, "1", &no_headers(), 0);
    add(&connection, "2", &no_headers(), 0);

    let failing = get(&connection);
    connection.reject(&first_id(failing.as_ref())).unwrap();

    let connection = Connection::from_dsn(dsn, &sentinel, Some(client(&redis))).unwrap();
    let message = get(&connection);
    redis.unlink(&["messenger-rejectthenget"]).unwrap();
    assert!(message.is_some());
}

fn default_serializer() -> Arc<dyn SerializerInterface> {
    crate::support::default_serializer()
}

#[test]
fn testItProperlyHandlesEmptyMessages() {
    let Some(ctx) = set_up() else { return };
    let redis_receiver = RedisReceiver::new(
        Arc::clone(&ctx.connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );

    add(
        &ctx.connection,
        "{\"message\": \"Hi1\"}",
        &dummy_headers(),
        0,
    );
    add(
        &ctx.connection,
        "{\"message\": \"Hi2\"}",
        &dummy_headers(),
        0,
    );

    redis_receiver.get(None).unwrap();
    raw(
        &ctx.redis,
        "messages",
        "XTRIM",
        &[
            Value::from("messages"),
            Value::from("MAXLEN"),
            Value::Int(1),
        ],
    );

    // The consumer died during handling a message while performing xtrim in parallel process
    let redis = create_redis_client();
    let connection = Connection::from_dsn(
        &ctx.dsn,
        &options(vec![("delete_after_ack", Value::Bool(true))]),
        Some(client(&redis)),
    )
    .unwrap();
    let redis_receiver = RedisReceiver::new(Arc::new(connection), Some(default_serializer()));

    let envelope = redis_receiver.get(None).unwrap();
    assert_eq!(1, envelope.len());

    let message = envelope[0].get_message();
    assert_eq!(DUMMY_MESSAGE, message.class());
    assert_object_equals(&dummy("Hi2"), message);
}

#[test]
fn testItConsumesEntriesAddedWithARawXadd() {
    let Some(ctx) = set_up() else { return };
    raw(
        &ctx.redis,
        "messages",
        "XADD",
        &[
            Value::from("messages"),
            Value::from("*"),
            Value::from("body"),
            Value::from("{\"message\": \"Hi\"}"),
            Value::from("headers"),
            Value::from(json_encode(&dummy_headers()).as_str()),
        ],
    );

    let receiver = RedisReceiver::new(
        Arc::clone(&ctx.connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
}

#[test]
fn testTheExtensionDoesNotUnserializeEntries() {
    let Some(ctx) = set_up() else { return };
    let message = json_encode(&map(vec![
        ("body", Value::from("{\"message\": \"Hi\"}")),
        ("headers", dummy_headers()),
    ]));
    // serialize(new \ArrayObject()), recorded with PHP 8.4.
    let note = "O:11:\"ArrayObject\":4:{i:0;i:0;i:1;a:0:{}i:2;a:0:{}i:3;N;}";
    raw(
        &ctx.redis,
        "messages",
        "XADD",
        &[
            Value::from("messages"),
            Value::from("*"),
            Value::from("message"),
            Value::from(message.as_str()),
            Value::from("note"),
            Value::from(note),
        ],
    );

    assert_eq!(
        map(vec![
            ("message", Value::from(message.as_str())),
            ("note", Value::from(note)),
        ]),
        first_data(get(&ctx.connection))
    );
}

#[test]
fn testItConsumesEntriesAddedWithThePhpSerializerOfTheExtension() {
    let Some(ctx) = set_up() else { return };
    let json = json_encode(&map(vec![
        ("body", Value::from("{\"message\": \"Hi\"}")),
        ("headers", dummy_headers()),
    ]));
    raw(
        &ctx.redis,
        "messages",
        "XADD",
        &[
            Value::from("messages"),
            Value::from("*"),
            Value::from("message"),
            Value::String(php2rs_compatibility_tools::value::serialize::serialize(
                &Value::from(json.as_str()),
            )),
        ],
    );

    let receiver = RedisReceiver::new(
        Arc::clone(&ctx.connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());

    let id = envelopes[0]
        .last_of::<RedisReceivedStamp>(RedisReceivedStamp::CLASS)
        .expect("a RedisReceivedStamp")
        .get_id()
        .to_owned();
    let found = receiver
        .find(&Value::from(id.as_str()))
        .unwrap()
        .expect("an envelope");
    assert_object_equals(&dummy("Hi"), found.get_message());
    assert_eq!(1, receiver.all(None).unwrap().len());
}

#[test]
fn testItCountMessages() {
    let Some(ctx) = set_up() else { return };
    assert_eq!(0, ctx.connection.get_message_count().unwrap());

    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        0,
    );
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        0,
    );
    add(
        &ctx.connection,
        "{\"message\": \"Hi\"}",
        &dummy_headers(),
        0,
    );

    assert_eq!(3, ctx.connection.get_message_count().unwrap());

    let message = get(&ctx.connection);
    ctx.connection.ack(&first_id(message.as_ref())).unwrap();

    assert_eq!(2, ctx.connection.get_message_count().unwrap());

    let message = get(&ctx.connection);
    ctx.connection.reject(&first_id(message.as_ref())).unwrap();

    assert_eq!(1, ctx.connection.get_message_count().unwrap());
}

#[test]
fn testPendingMessagesAreNotReturnedAsDuplicatesBeforeAck() {
    let Some(ctx) = set_up() else { return };
    add(&ctx.connection, "{\"message\": \"1\"}", &dummy_headers(), 0);
    add(&ctx.connection, "{\"message\": \"2\"}", &dummy_headers(), 0);
    add(&ctx.connection, "{\"message\": \"3\"}", &dummy_headers(), 0);

    // Fetch all 3 without acking — simulates a batch handler collecting messages.
    // The old code would return msg-1 three times because it always read from ID '0'.
    let msg1 = get(&ctx.connection);
    let msg2 = get(&ctx.connection);
    let msg3 = get(&ctx.connection);

    assert!(msg1.is_some());
    assert!(msg2.is_some());
    assert!(msg3.is_some());

    let mut ids = vec![
        first_id(msg1.as_ref()),
        first_id(msg2.as_ref()),
        first_id(msg3.as_ref()),
    ];
    ids.sort();
    ids.dedup();
    assert_eq!(
        3,
        ids.len(),
        "Each get() must return a distinct message, not duplicates"
    );

    // After all pending are consumed, next get() must return null (no new messages)
    assert!(get(&ctx.connection).is_none());

    ctx.connection.ack(&first_id(msg1.as_ref())).unwrap();
    ctx.connection.ack(&first_id(msg2.as_ref())).unwrap();
    ctx.connection.ack(&first_id(msg3.as_ref())).unwrap();

    assert!(get(&ctx.connection).is_none());
}

/// The client, the connection and the transport of the batch tests.
/// Upstream's `finally` is [`Drop`].
struct Batch {
    redis: Arc<PhpRedis>,
    connection: Arc<Connection>,
    transport: RedisTransport,
    _context: Context,
}

impl Drop for Batch {
    fn drop(&mut self) {
        let _ = self
            .redis
            .unlink(&["messenger-batch", "messenger-batch__queue"]);
    }
}

fn batch() -> Option<Batch> {
    let context = set_up()?;
    let redis = create_redis_client();
    let connection = Arc::new(
        Connection::from_dsn(
            "redis://localhost/messenger-batch",
            &PhpArray::new(),
            Some(client(&redis)),
        )
        .unwrap(),
    );
    connection.cleanup().unwrap();
    let transport = RedisTransport::new(
        Arc::clone(&connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );
    Some(Batch {
        redis,
        connection,
        transport,
        _context: context,
    })
}

/// `a`, `b` (delayed) and `c`.
fn batch_envelopes() -> KeyedEnvelopes {
    vec![
        (Key::from("a"), Envelope::new(dummy("Hi1"), Vec::new())),
        (
            Key::from("b"),
            Envelope::new(dummy("Hi2"), vec![stamp(DelayStamp::new(60000))]),
        ),
        (Key::from("c"), Envelope::new(dummy("Hi3"), Vec::new())),
    ]
}

fn transport_id(envelope: &Envelope) -> String {
    string_of(
        envelope
            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
            .expect("a TransportMessageIdStamp")
            .get_id(),
    )
}

fn received_id(envelope: &Envelope) -> String {
    envelope
        .last_of::<RedisReceivedStamp>(RedisReceivedStamp::CLASS)
        .expect("a RedisReceivedStamp")
        .get_id()
        .to_owned()
}

fn batch_keys(envelopes: &KeyedEnvelopes) -> Vec<Key> {
    envelopes.iter().map(|(key, _)| key.clone()).collect()
}

#[test]
fn testSendBatch() {
    let Some(batch) = batch() else { return };

    let sent = batch.transport.send_batch(batch_envelopes()).unwrap();

    assert_eq!(["a", "b", "c"].map(Key::from).to_vec(), batch_keys(&sent));

    let received = batch.transport.get(Some(3)).unwrap();

    assert_eq!(2, received.len());
    assert_object_equals(&dummy("Hi1"), received[0].get_message());
    assert_eq!(transport_id(&sent[0].1), received_id(&received[0]));
    assert_object_equals(&dummy("Hi3"), received[1].get_message());
    assert_eq!(transport_id(&sent[2].1), received_id(&received[1]));

    let delayed = raw(
        &batch.redis,
        "messenger-batch__queue",
        "ZRANGEBYSCORE",
        &[
            Value::from("messenger-batch__queue"),
            Value::from("-inf"),
            Value::from("+inf"),
        ],
    );
    let Value::Array(delayed) = delayed else {
        panic!("a list of delayed messages")
    };

    assert_eq!(1, delayed.len());
    let json = string_of(delayed.first().expect("a delayed message").1);
    let Ok(Value::Array(delayed)) =
        php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
    else {
        panic!("a JSON object")
    };
    assert_eq!(
        Some(&Value::from(transport_id(&sent[1].1).as_str())),
        delayed.get(&Key::from("uniqid"))
    );
}

#[test]
fn testSendBatchTellsWhichMessagesWereSent() {
    let Some(batch) = batch() else { return };
    batch
        .redis
        .inner()
        .set(b"messenger-batch__queue", b"not a sorted set")
        .unwrap();

    let e = batch
        .transport
        .send_batch(batch_envelopes())
        .expect_err("An exception should have been thrown.");
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");

    assert_eq!(
        ["a", "c"].map(Key::from).to_vec(),
        batch_keys(&e.get_envelopes().to_vec())
    );
    assert_eq!(1, e.get_exceptions().len());
    assert_eq!(Key::from("b"), e.get_exceptions()[0].0);
    assert!(e.get_exceptions()[0].1.is_a(TRANSPORT));
    assert_eq!(
        e.get_envelopes()
            .iter()
            .map(|(_, envelope)| transport_id(envelope))
            .collect::<Vec<_>>(),
        batch
            .connection
            .find_all(None)
            .unwrap()
            .iter()
            .map(|message| string_of(&message.id))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testTheTransportConnectsAgainAfterBeingClosed() {
    let Some(ctx) = set_up() else { return };
    let connection = Arc::new(Connection::from_dsn(&ctx.dsn, &PhpArray::new(), None).unwrap());
    let transport = RedisTransport::new(
        Arc::clone(&connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );
    transport
        .send(Envelope::new(dummy("Hi"), Vec::new()))
        .unwrap();
    assert!(connection.properties().has_redis);

    transport.close().unwrap();
    assert!(!connection.properties().has_redis);

    let received = transport.get(None).unwrap();
    assert_eq!(1, received.len());
    assert_object_equals(&dummy("Hi"), received[0].get_message());
}

#[test]
fn testPendingMessagesAreReadAgainAfterClosing() {
    let Some(ctx) = set_up() else { return };
    let transport = RedisTransport::new(
        Arc::clone(&ctx.connection) as Arc<dyn ConnectionInterface>,
        Some(default_serializer()),
    );

    transport
        .send(Envelope::new(dummy("Hi"), Vec::new()))
        .unwrap();
    transport
        .send(Envelope::new(dummy("Bye"), Vec::new()))
        .unwrap();

    let received = transport.get(None).unwrap();
    assert_object_equals(&dummy("Hi"), received[0].get_message());

    transport.close().unwrap();

    let received = transport.get(None).unwrap();
    assert_object_equals(&dummy("Hi"), received[0].get_message());
}
