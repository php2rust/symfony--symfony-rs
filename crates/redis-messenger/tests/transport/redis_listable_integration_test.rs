//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisListableIntegrationTest.php.
//!
//! Runs against the Redis server on 127.0.0.1:6379 and skips when there
//! is none, as upstream.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisListableIntegrationTest.php

use std::sync::{Arc, MutexGuard};

use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::TransportMessageIdStamp;
use symfony_messenger::transport::receiver::{ListableReceiverInterface, ReceiverInterface};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_redis_messenger::transport::{
    Client, ConnectArgs, Connection, ConnectionInterface, PhpRedis, RedisClient,
    RedisReceivedStamp, RedisReceiver,
};

use crate::support::{assert_object_equals, dummy, object_serializer, serial, string_of};

/// Upstream's properties, made by `setUp()`; `tearDown()` is [`Drop`].
struct Context {
    connection: Arc<Connection>,
    redis: Arc<PhpRedis>,
    stream_name: String,
    _serial: MutexGuard<'static, ()>,
}

impl Drop for Context {
    fn drop(&mut self) {
        let _ = self.redis.del(&[self.stream_name.as_str()]);
    }
}

/// `uniqid()`: the time in microseconds, in hexadecimal.
fn uniqid() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{:08x}{:05x}", now.as_secs(), now.subsec_micros())
}

/// `setUp()`: `None` when Redis is not available.
fn set_up() -> Option<Context> {
    let guard = serial();
    let stream_name = format!("test-stream-{}", uniqid());
    let redis = Arc::new(PhpRedis::new());

    let connected = redis.connect(
        false,
        &ConnectArgs {
            host: "127.0.0.1".to_owned(),
            port: 6379,
            timeout: 0.0,
            persistent_id: None,
            retry_interval: 0,
            read_timeout: 0.0,
            context: PhpArray::new(),
        },
    );
    if let Err(e) = connected {
        eprintln!("skipped: Redis server is not available: {}", e.message());
        return None;
    }

    let connection = Connection::from_dsn(
        &format!("redis://127.0.0.1:6379/{stream_name}"),
        &PhpArray::new(),
        Some(Arc::clone(&redis) as Client),
    )
    .unwrap();
    Some(Context {
        connection: Arc::new(connection),
        redis,
        stream_name,
        _serial: guard,
    })
}

fn create_receiver(ctx: &Context) -> RedisReceiver {
    RedisReceiver::new(
        Arc::clone(&ctx.connection) as Arc<dyn ConnectionInterface>,
        Some(create_serializer()),
    )
}

fn create_serializer() -> Arc<dyn SerializerInterface> {
    object_serializer()
}

fn add_envelope(ctx: &Context, envelope: &Envelope) {
    let encoded = create_serializer().encode(envelope).unwrap();
    let body = encoded.get(&"body".into()).cloned().unwrap_or(Value::Null);
    let headers = encoded
        .get(&"headers".into())
        .cloned()
        .unwrap_or(Value::Null);
    ctx.connection.add(&body, &headers, 0).unwrap();
}

fn first_id(ctx: &Context) -> Value {
    Value::from(string_of(&ctx.connection.find_all(None).unwrap()[0].id).as_str())
}

fn has_stamps(envelope: &Envelope) -> bool {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .is_some()
        && envelope
            .last_of::<RedisReceivedStamp>(RedisReceivedStamp::CLASS)
            .is_some()
}

#[test]
fn testAllReturnsAllMessages() {
    let Some(ctx) = set_up() else { return };
    let receiver = create_receiver(&ctx);
    let _: &dyn ListableReceiverInterface = &receiver;

    add_envelope(&ctx, &Envelope::new(dummy("Hi"), Vec::new()));
    add_envelope(&ctx, &Envelope::new(dummy("Hello"), Vec::new()));

    let envelopes = receiver.all(None).unwrap();
    assert_eq!(2, envelopes.len());

    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
    assert_object_equals(&dummy("Hello"), envelopes[1].get_message());

    assert!(has_stamps(&envelopes[0]));
}

#[test]
fn testAllWithLimit() {
    let Some(ctx) = set_up() else { return };
    add_envelope(&ctx, &Envelope::new(dummy("Hi"), Vec::new()));
    add_envelope(&ctx, &Envelope::new(dummy("Hello"), Vec::new()));

    let envelopes = create_receiver(&ctx).all(Some(1)).unwrap();
    assert_eq!(1, envelopes.len());
}

#[test]
fn testFindReturnsMessageById() {
    let Some(ctx) = set_up() else { return };
    add_envelope(&ctx, &Envelope::new(dummy("Hi"), Vec::new()));

    let message_id = first_id(&ctx);

    let found_envelope = create_receiver(&ctx)
        .find(&message_id)
        .unwrap()
        .expect("an envelope");
    assert_object_equals(&dummy("Hi"), found_envelope.get_message());
    assert!(has_stamps(&found_envelope));
}

#[test]
fn testFindReturnsNullForNonExistentMessage() {
    let Some(ctx) = set_up() else { return };
    assert!(
        create_receiver(&ctx)
            .find(&Value::from("9999999999-0"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn testAckDeletesListedMessage() {
    let Some(ctx) = set_up() else { return };
    add_envelope(&ctx, &Envelope::new(dummy("Hi"), Vec::new()));

    let receiver = create_receiver(&ctx);
    let envelope = receiver
        .find(&first_id(&ctx))
        .unwrap()
        .expect("an envelope");
    receiver.ack(&envelope).unwrap();

    assert_eq!(0, ctx.connection.find_all(None).unwrap().len());
}

#[test]
fn testRejectDeletesListedMessage() {
    let Some(ctx) = set_up() else { return };
    add_envelope(&ctx, &Envelope::new(dummy("Hi"), Vec::new()));

    let receiver = create_receiver(&ctx);
    let envelope = receiver
        .find(&first_id(&ctx))
        .unwrap()
        .expect("an envelope");
    receiver.reject(&envelope).unwrap();

    assert_eq!(0, ctx.connection.find_all(None).unwrap().len());
}
