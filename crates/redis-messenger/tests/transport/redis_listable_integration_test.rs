//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisListableIntegrationTest.php.
//!
//! Runs against the Redis server on 127.0.0.1:6379 and skips when there
//! is none, as upstream.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisListableIntegrationTest.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_redis_messenger::transport::{
    Client, ConnectArgs, Connection, ConnectionInterface, Message, PhpRedis, RedisClient,
    RedisReceivedStamp, RedisReceiver,
};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::TransportMessageIdStamp;
use symfony_messenger::transport::receiver::{ListableReceiverInterface, ReceiverInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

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

/// `new Envelope(new DummyMessage((string) $i))`.
fn numbered(i: i64) -> Envelope {
    Envelope::new(dummy(&i.to_string()), Vec::new())
}

/// The text of a listed entry's message.
fn listed_text(message: &Message) -> String {
    let field = |value: &Value, name: &str| match value {
        Value::Array(fields) => fields.get(&name.into()).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let decode = |json: &Value| {
        php2rs_compatibility_tools::value::json::decode_assoc(
            string_of(json).as_bytes(),
            512,
            false,
        )
        .unwrap()
    };
    let entry = decode(&field(&message.data, "message"));
    string_of(&field(&decode(&field(&entry, "body")), "message"))
}

/// Upstream reads the generator of `all()`; here `all()` gives a list, so
/// the lazy reading is tested on the connection's iterator.
#[test]
fn testAllReadsTheStreamInBatches() {
    let Some(ctx) = set_up() else { return };
    for i in 1..=150 {
        add_envelope(&ctx, &numbered(i));
    }
    assert_eq!(150, create_receiver(&ctx).all(None).unwrap().len());

    let mut entries = ctx.connection.find_all_in_batches();
    let first = entries.next().expect("an entry").unwrap();
    assert_eq!("1", listed_text(&first));

    let deleted = string_of(&ctx.connection.find_all(None).unwrap()[119].id);
    ctx.redis.xdel(&ctx.stream_name, &[deleted]).unwrap();
    add_envelope(&ctx, &numbered(151));

    let messages: Vec<String> = std::iter::once(Ok(first))
        .chain(entries)
        .map(|message| listed_text(&message.unwrap()))
        .collect();

    assert_eq!(
        (1..=119)
            .chain(121..=150)
            .map(|i: i64| i.to_string())
            .collect::<Vec<_>>(),
        messages
    );
}

#[test]
fn testAllEndsWhenEachListedMessageIsAddedAgain() {
    let Some(ctx) = set_up() else { return };
    for i in 1..=150 {
        add_envelope(&ctx, &numbered(i));
    }

    let mut messages = Vec::new();
    for message in ctx.connection.find_all_in_batches() {
        let text = listed_text(&message.unwrap());
        messages.push(text.clone());

        if messages.len() == 300 {
            break;
        }

        add_envelope(&ctx, &Envelope::new(dummy(&text), Vec::new()));
    }

    assert_eq!(
        (1..=150).map(|i: i64| i.to_string()).collect::<Vec<_>>(),
        messages
    );
}

#[test]
fn testAllListsNothingWhenTheStreamIsEmpty() {
    let Some(ctx) = set_up() else { return };
    assert!(create_receiver(&ctx).all(None).unwrap().is_empty());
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
