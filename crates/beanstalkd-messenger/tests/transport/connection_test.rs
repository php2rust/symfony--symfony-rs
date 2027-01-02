//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\ConnectionTest.php.
//!
//! `assertEquals()` of two connections compares their debug output: the
//! configuration, the tube and the options (Pheanstalk's client does not
//! show its host and port). The mock client compares a `JobId` argument
//! by its id and a `TubeName` by its name, as upstream's `with()` and
//! `$this->callback()` do.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/ConnectionTest.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use pheanstalk::{
    Error as PheanstalkError, Job, JobId, JobState, JobStats, Pheanstalk, TubeList, TubeName,
    TubeStats,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_beanstalkd_messenger::transport::{
    BeanstalkdEnvelope, Connection, ConnectionInterface,
};
use rstest::rstest;
use symfony_messenger::exception::Throwable;

use crate::support::{ClientExpect, MockClient, lock, map, thrown, value};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const MESSENGER_INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

fn connection(configuration: Vec<(&str, Value)>, client: &Arc<MockClient>) -> Connection {
    Connection::new(&map(configuration), Arc::clone(client) as _).unwrap()
}

fn tube_name(name: &str) -> TubeName {
    TubeName::new(name).unwrap()
}

fn job(id: &str, data: &str) -> Job {
    Job::new(&JobId::new(id).unwrap(), data)
}

/// `new ConnectionException('123', 'foobar')`.
fn connection_exception() -> PheanstalkError {
    PheanstalkError::connection(123, "foobar")
}

/// `$this->expectExceptionObject(new TransportException($message, 0,
/// $previous))`: class, message and code; and the previous exception.
fn assert_transport_exception(e: &Throwable, message: &str, previous: &PheanstalkError) {
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{e:?}");
    assert_eq!(PhpString::from(message), e.message());
    assert_eq!(Value::Int(0), e.code());
    let previous_thrown = e.previous().expect("a previous exception");
    assert_eq!(previous.class(), previous_thrown.class());
    assert_eq!(
        PhpString::from(previous.message()),
        previous_thrown.message()
    );
}

/// `$configuration[$key]`.
fn config(connection: &Connection, key: &str) -> Value {
    connection
        .get_configuration()
        .get(&Key::from(key))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `json_encode(['body' => $body, 'headers' => $headers])` of upstream's
/// envelopes.
const FOO_BAR_ENVELOPE: &str = r#"{"body":"foo","headers":{"type":"bar"}}"#;
const FOO_TEST_ENVELOPE: &str = r#"{"body":"foo","headers":{"test":"bar"}}"#;

fn foo_bar_envelope(id: &str) -> BeanstalkdEnvelope {
    BeanstalkdEnvelope {
        id: id.to_owned(),
        body: Some(PhpString::from("foo")),
        headers: Some(map(vec![("type", Value::from("bar"))])),
    }
}

fn test_headers() -> PhpArray {
    map(vec![("test", Value::from("bar"))])
}

fn reacquire_message(id: &str) -> String {
    format!(
        "Failed to reacquire the reservation for the Beanstalkd job \"{id}\": the job no longer exists or was reserved by another consumer."
    )
}

#[test]
fn testFromInvalidDsn() {
    let e = Connection::from_dsn("beanstalkd://", &PhpArray::new()).unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
    assert_eq!(
        PhpString::from("The given Beanstalkd DSN is invalid."),
        e.message()
    );
}

#[test]
fn testFromDsn() {
    let connection = Connection::new(
        &PhpArray::new(),
        Arc::new(Pheanstalk::create("127.0.0.1", 11300, None, None)),
    )
    .unwrap();
    assert_eq!(
        format!("{connection:?}"),
        format!(
            "{:?}",
            Connection::from_dsn("beanstalkd://127.0.0.1", &PhpArray::new()).unwrap()
        )
    );

    assert_eq!(Value::from("default"), config(&connection, "tube_name"));
    assert_eq!(Value::Int(0), config(&connection, "timeout"));
    assert_eq!(Value::Int(90), config(&connection, "ttr"));
    assert_eq!(Value::Bool(false), config(&connection, "bury_on_reject"));
    assert_eq!(Value::Bool(false), config(&connection, "body_only"));

    let connection = Connection::new(
        &PhpArray::new(),
        Arc::new(Pheanstalk::create("foobar", 15555, None, None)),
    )
    .unwrap();
    assert_eq!(
        format!("{connection:?}"),
        format!(
            "{:?}",
            Connection::from_dsn("beanstalkd://foobar:15555", &PhpArray::new()).unwrap()
        )
    );

    assert_eq!(Value::from("default"), config(&connection, "tube_name"));
    assert_eq!(Value::Int(0), config(&connection, "timeout"));
    assert_eq!(Value::Int(90), config(&connection, "ttr"));
    assert_eq!(Value::Bool(false), config(&connection, "bury_on_reject"));
    assert_eq!(Value::Bool(false), config(&connection, "body_only"));
    assert_eq!("default", connection.get_tube());
}

#[test]
fn testFromDsnWithOptions() {
    let connection_with_options = Connection::from_dsn(
        "beanstalkd://localhost",
        &map(vec![
            ("tube_name", Value::from("foo")),
            ("timeout", Value::Int(10)),
            ("ttr", Value::Int(5000)),
            ("bury_on_reject", Value::Bool(true)),
            ("body_only", Value::Bool(true)),
        ]),
    )
    .unwrap();
    let connection_with_query = Connection::from_dsn(
        "beanstalkd://localhost?tube_name=foo&timeout=10&ttr=5000&bury_on_reject=true&body_only=true",
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        format!("{connection_with_options:?}"),
        format!("{connection_with_query:?}")
    );

    for connection in [&connection_with_options, &connection_with_query] {
        assert_eq!(Value::from("foo"), config(connection, "tube_name"));
        assert_eq!(Value::Int(10), config(connection, "timeout"));
        assert_eq!(Value::Int(5000), config(connection, "ttr"));
        assert_eq!(Value::Bool(true), config(connection, "bury_on_reject"));
        assert_eq!(Value::Bool(true), config(connection, "body_only"));
        assert_eq!("foo", connection_with_options.get_tube());
    }
}

#[test]
fn testFromDsnOptionsArrayWinsOverOptionsFromDsn() {
    let options = map(vec![
        ("tube_name", Value::from("bar")),
        ("timeout", Value::Int(20)),
        ("ttr", Value::Int(6000)),
        ("bury_on_reject", Value::Bool(false)),
        ("body_only", Value::Bool(false)),
    ]);

    let connection = Connection::new(
        &options,
        Arc::new(Pheanstalk::create("localhost", 11333, None, None)),
    )
    .unwrap();
    assert_eq!(
        format!("{connection:?}"),
        format!(
            "{:?}",
            Connection::from_dsn(
                "beanstalkd://localhost:11333?tube_name=foo&timeout=10&ttr=5000&bury_on_reject=true&body_only=true",
                &options
            )
            .unwrap()
        )
    );

    for key in ["tube_name", "timeout", "ttr", "bury_on_reject", "body_only"] {
        assert_eq!(
            options.get(&Key::from(key)).cloned().unwrap(),
            config(&connection, key)
        );
    }
    assert_eq!("bar", connection.get_tube());
}

#[test]
fn testItThrowsAnExceptionIfAnExtraOptionIsDefined() {
    let e = Connection::from_dsn(
        "beanstalkd://127.0.0.1",
        &map(vec![("new_option", Value::from("woops"))]),
    )
    .unwrap_err();
    assert!(e.is_a(MESSENGER_INVALID_ARGUMENT_EXCEPTION));
}

#[test]
fn testItThrowsAnExceptionIfAnExtraOptionIsDefinedInDSN() {
    let e = Connection::from_dsn("beanstalkd://127.0.0.1?new_option=woops", &PhpArray::new())
        .unwrap_err();
    assert!(e.is_a(MESSENGER_INVALID_ARGUMENT_EXCEPTION));
}

#[test]
fn testFromDsnWithInvalidQueryOptions() {
    let cases = [
        (
            "ttr=1.5",
            "Option \"ttr\" of the Beanstalkd Messenger transport must be an integer.",
        ),
        (
            "ttr=",
            "Option \"ttr\" of the Beanstalkd Messenger transport must be an integer.",
        ),
        (
            "timeout=10s",
            "Option \"timeout\" of the Beanstalkd Messenger transport must be an integer.",
        ),
        (
            "bury_on_reject=nope",
            "Option \"bury_on_reject\" of the Beanstalkd Messenger transport must be a boolean.",
        ),
    ];

    for (query, message) in cases {
        match Connection::from_dsn(&format!("beanstalkd://127.0.0.1?{query}"), &PhpArray::new()) {
            Ok(_) => panic!("\"{query}\" should have been rejected."),
            Err(e) => {
                assert!(e.is_a(MESSENGER_INVALID_ARGUMENT_EXCEPTION));
                assert_eq!(PhpString::from(message), e.message());
            }
        }
    }
}

#[test]
fn testFromDsnWithInvalidOptions() {
    let e = Connection::from_dsn(
        "beanstalkd://127.0.0.1",
        &map(vec![("ttr", Value::from("abc"))]),
    )
    .unwrap_err();
    assert!(e.is_a(MESSENGER_INVALID_ARGUMENT_EXCEPTION));
    assert_eq!(
        PhpString::from("Option \"ttr\" of the Beanstalkd Messenger transport must be an integer."),
        e.message()
    );
}

#[test]
fn testGet() {
    let id = "1234";
    let id2 = "1235";

    let tube = "baz";
    let timeout = 44;

    let tube_list = TubeList::new(vec![tube_name(tube), tube_name("default")]);

    let client = MockClient::new()
        .on(
            "watch",
            ClientExpect::once()
                .with(vec![Value::from(tube)])
                .returns(2_i64),
        )
        .on("listTubesWatched", ClientExpect::once().returns(tube_list))
        .on(
            "ignore",
            ClientExpect::once()
                .with(vec![Value::from("default")])
                .returns(1_i64),
        )
        .on(
            "reserveWithTimeout",
            ClientExpect::exactly(2)
                .with(vec![Value::Int(timeout)])
                .consecutive(vec![
                    value(Some(job(id, FOO_BAR_ENVELOPE))),
                    value(Some(job(id2, FOO_BAR_ENVELOPE))),
                ]),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("timeout", Value::Int(timeout)),
        ],
        &client,
    );

    assert_eq!(Some(foo_bar_envelope(id)), connection.get().unwrap());

    assert_eq!(Some(foo_bar_envelope(id2)), connection.get().unwrap());
}

fn body_only(client: &Arc<MockClient>) -> Connection {
    connection(vec![("body_only", Value::Bool(true))], client)
}

#[rstest]
#[case::d0("foo")]
#[case::d1("\"foo\"")]
#[case::d2(r#"{"name":"Ime"}"#)]
#[case::d3(r#"{"body":"foo","headers":{"type":"bar"}}"#)]
#[case::d4(r#"{"body":"foo"}"#)]
#[case::d5(r#"{"body":"foo","symfony_headers":{},"name":"Ime"}"#)]
#[case::d6(r#"{"body":{"name":"Ime"},"symfony_headers":{}}"#)]
#[case::d7(r#"{"body":"foo","symfony_headers":"bar"}"#)]
fn testGetWithBodyOnlyReturnsTheJobAsTheBodyOfTheMessage(#[case] data: &str) {
    let client = MockClient::new().on(
        "reserveWithTimeout",
        ClientExpect::once().returns(Some(job("1234", data))),
    );

    assert_eq!(
        Some(BeanstalkdEnvelope {
            id: "1234".to_owned(),
            body: Some(PhpString::from(data)),
            headers: Some(PhpArray::new()),
        }),
        body_only(&client).get().unwrap()
    );
}

#[rstest]
#[case::d0(
    r#"{"body":"foo","symfony_headers":{"type":"bar"}}"#,
    map(vec![("type", Value::from("bar"))])
)]
#[case::d1(
    r#"{"symfony_headers":{"type":"bar"},"body":"foo"}"#,
    map(vec![("type", Value::from("bar"))])
)]
#[case::d2(r#"{"body":"foo","symfony_headers":[]}"#, PhpArray::new())]
fn testGetWithBodyOnlyReadsTheHeadersOfRetries(#[case] data: &str, #[case] headers: PhpArray) {
    let client = MockClient::new().on(
        "reserveWithTimeout",
        ClientExpect::once().returns(Some(job("1234", data))),
    );

    assert_eq!(
        Some(BeanstalkdEnvelope {
            id: "1234".to_owned(),
            body: Some(PhpString::from("foo")),
            headers: Some(headers),
        }),
        body_only(&client).get().unwrap()
    );
}

#[test]
fn testGetOnReconnect() {
    let id = "1234";

    let tube = "baz";
    let timeout = 44;

    let tube_list = TubeList::new(vec![tube_name(tube), tube_name("default")]);

    let client = MockClient::new()
        .on(
            "watch",
            ClientExpect::exactly(2)
                .with(vec![Value::from(tube)])
                .returns(2_i64),
        )
        .on(
            "listTubesWatched",
            ClientExpect::exactly(2).returns(tube_list),
        )
        .on(
            "ignore",
            ClientExpect::exactly(2)
                .with(vec![Value::from("default")])
                .returns(1_i64),
        )
        .on(
            "reserveWithTimeout",
            ClientExpect::exactly(2)
                .with(vec![Value::Int(timeout)])
                .consecutive(vec![
                    thrown(connection_exception()),
                    value(Some(job(id, FOO_BAR_ENVELOPE))),
                ]),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("timeout", Value::Int(timeout)),
        ],
        &client,
    );

    assert_eq!(Some(foo_bar_envelope(id)), connection.get().unwrap());
}

#[test]
fn testGetAfterAFailedReconnect() {
    let client = MockClient::new()
        .on(
            "watch",
            ClientExpect::exactly(3)
                .with(vec![Value::from("baz")])
                .returns(1_i64),
        )
        .on(
            "reserveWithTimeout",
            ClientExpect::exactly(3).consecutive(vec![
                thrown(connection_exception()),
                thrown(connection_exception()),
                value(Some(job("1234", r#"{"body":"foo","headers":[]}"#))),
            ]),
        );

    let connection = connection(vec![("tube_name", Value::from("baz"))], &client);

    let e = connection
        .get()
        .expect_err("The second connection failure should not be retried.");
    assert!(e.is_a(TRANSPORT_EXCEPTION));

    assert_eq!("1234", connection.get().unwrap().unwrap().id);
}

#[test]
fn testCloseDisconnectsAndTheNextCommandsUseAndWatchTheTubeAgain() {
    let tube = Value::from("baz");

    let client = MockClient::new()
        .on("disconnect", ClientExpect::once())
        .on("useTube", ClientExpect::exactly(2).with(vec![tube.clone()]))
        .on(
            "put",
            ClientExpect::exactly(2).returns(JobId::new("1234").unwrap()),
        )
        .on(
            "watch",
            ClientExpect::exactly(2).with(vec![tube]).returns(1_i64),
        )
        .on(
            "reserveWithTimeout",
            ClientExpect::exactly(2).returns(None::<Job>),
        );

    let connection = connection(vec![("tube_name", Value::from("baz"))], &client);
    send_foo(&connection, None).unwrap();
    connection.get().unwrap();

    connection.close();

    send_foo(&connection, None).unwrap();
    connection.get().unwrap();
}

#[test]
fn testGetWhenThereIsNoJobInTheTube() {
    let tube = "baz";
    let timeout = 44;

    let client = MockClient::new()
        .on(
            "watch",
            ClientExpect::once()
                .with(vec![Value::from(tube)])
                .returns(1_i64),
        )
        .on("listTubesWatched", ClientExpect::never())
        .on("ignore", ClientExpect::never())
        .on(
            "reserveWithTimeout",
            ClientExpect::once()
                .with(vec![Value::Int(timeout)])
                .returns(None::<Job>),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("timeout", Value::Int(timeout)),
        ],
        &client,
    );

    assert_eq!(None, connection.get().unwrap());
}

#[test]
fn testGetWhenTheJobIsNotAMessengerEnvelope() {
    let client = MockClient::new().on(
        "reserveWithTimeout",
        ClientExpect::exactly(5).consecutive(vec![
            value(Some(job("1", "foo"))),
            value(Some(job("2", "\"foo\""))),
            value(Some(job("3", r#"{"foo":"bar"}"#))),
            value(Some(job(
                "4",
                r#"{"body":["foo"],"headers":{"type":"bar"}}"#,
            ))),
            value(Some(job("5", r#"{"body":"foo","headers":"bar"}"#))),
        ]),
    );

    let connection = connection(vec![], &client);

    let envelope = |id: &str, body: Option<&str>, headers: Option<PhpArray>| {
        Some(BeanstalkdEnvelope {
            id: id.to_owned(),
            body: body.map(PhpString::from),
            headers,
        })
    };
    assert_eq!(envelope("1", None, None), connection.get().unwrap());
    assert_eq!(envelope("2", None, None), connection.get().unwrap());
    assert_eq!(envelope("3", None, None), connection.get().unwrap());
    assert_eq!(
        envelope("4", None, Some(map(vec![("type", Value::from("bar"))]))),
        connection.get().unwrap()
    );
    assert_eq!(envelope("5", Some("foo"), None), connection.get().unwrap());
}

#[test]
fn testGetWhenABeanstalkdExceptionOccurs() {
    let tube = "baz";
    let timeout = 44;

    // `new DeadlineSoonException('foo error')`: the port's exception has
    // no message of its own
    let exception = PheanstalkError::DeadlineSoon;

    let client = MockClient::new()
        .on(
            "watch",
            ClientExpect::once()
                .with(vec![Value::from(tube)])
                .returns(1_i64),
        )
        .on("listTubesWatched", ClientExpect::never())
        .on("ignore", ClientExpect::never())
        .on(
            "reserveWithTimeout",
            ClientExpect::once()
                .with(vec![Value::Int(timeout)])
                .throws(exception.clone()),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("timeout", Value::Int(timeout)),
        ],
        &client,
    );

    let e = connection.get().unwrap_err();
    assert_transport_exception(&e, &exception.message(), &exception);
}

#[test]
fn testAck() {
    let id = "123456";

    let tube = "xyz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on("delete", ClientExpect::once().with(vec![Value::from(id)]));

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    connection.ack(id).unwrap();
}

#[test]
fn testAckWhenABeanstalkdExceptionOccurs() {
    let id = "123456";

    let tube = "xyzw";

    let exception = PheanstalkError::Server("baz error".to_owned());

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "delete",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.ack(id).unwrap_err();
    assert_transport_exception(&e, "baz error", &exception);
}

/// A `willReturnCallback()` that throws a `ConnectionException` on its
/// first call only.
fn fails_once() -> impl FnMut(&[Value]) -> crate::support::Answer + Send + 'static {
    let mut calls = 0;
    move |_| {
        calls += 1;
        if calls == 1 {
            return Err(connection_exception());
        }
        Ok(Box::new(()))
    }
}

#[test]
fn testAckOnReconnect() {
    let id = "123456";

    let tube = "xyz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(2).with(vec![Value::from(tube)]),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .returns(job(id, "foobar")),
        )
        .on(
            "delete",
            ClientExpect::exactly(2)
                .with(vec![Value::from(id)])
                .callback(fails_once()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    connection.ack(id).unwrap();
}

#[test]
fn testAckOnReconnectWhenTheJobHasBeenReservedByAnotherConsumer() {
    let id = "123456";

    let tube = "xyz";

    let exception = PheanstalkError::JobNotFound;

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "delete",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(connection_exception()),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.ack(id).unwrap_err();
    assert_transport_exception(&e, &reacquire_message(id), &exception);
}

#[rstest]
#[case(false, false)]
#[case(false, true)]
#[case(true, true)]
fn testReject(#[case] bury_on_reject: bool, #[case] force_delete: bool) {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on("delete", ClientExpect::once().with(vec![Value::from(id)]));

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(bury_on_reject)),
        ],
        &client,
    );

    connection.reject(id, None, force_delete).unwrap();
}

#[test]
fn testRejectWithBury() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "bury",
            ClientExpect::once().with(vec![Value::from(id), Value::Int(1024)]),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(true)),
        ],
        &client,
    );

    connection.reject(id, None, false).unwrap();
}

#[test]
fn testRejectWithBuryAndPriority() {
    let id = "123456";
    let priority = 2;

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "bury",
            ClientExpect::once().with(vec![Value::from(id), Value::Int(priority)]),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(true)),
        ],
        &client,
    );

    connection.reject(id, Some(priority), false).unwrap();
}

#[test]
fn testRejectOnReconnect() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(2).with(vec![Value::from(tube)]),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .returns(job(id, "foobar")),
        )
        .on(
            "delete",
            ClientExpect::exactly(2)
                .with(vec![Value::from(id)])
                .callback(fails_once()),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(true)),
        ],
        &client,
    );

    connection.reject(id, None, true).unwrap();
}

#[test]
fn testRejectWithBuryOnReconnect() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(2).with(vec![Value::from(tube)]),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .returns(job(id, "foobar")),
        )
        .on(
            "bury",
            ClientExpect::exactly(2)
                .with(vec![Value::from(id), Value::Int(1024)])
                .callback(fails_once()),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(true)),
        ],
        &client,
    );

    connection.reject(id, None, false).unwrap();
}

#[test]
fn testRejectWithBuryOnReconnectWhenTheJobHasBeenReservedByAnotherConsumer() {
    let id = "123456";

    let tube = "baz";

    let exception = PheanstalkError::JobNotFound;

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "bury",
            ClientExpect::once()
                .with(vec![Value::from(id), Value::Int(1024)])
                .throws(connection_exception()),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(
        vec![
            ("tube_name", Value::from(tube)),
            ("bury_on_reject", Value::Bool(true)),
        ],
        &client,
    );

    let e = connection.reject(id, None, false).unwrap_err();
    assert_transport_exception(&e, &reacquire_message(id), &exception);
}

#[test]
fn testRejectWhenABeanstalkdExceptionOccurs() {
    let id = "123456";

    let tube = "baz123";

    let exception = PheanstalkError::Server("baz error".to_owned());

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "delete",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.reject(id, None, false).unwrap_err();
    assert_transport_exception(&e, "baz error", &exception);
}

#[test]
fn testMessageCount() {
    let tube = "baz";

    let count = 51;

    let response = TubeStats {
        name: tube_name(tube),
        current_jobs_urgent: 0,
        current_jobs_ready: 51,
        current_jobs_reserved: 0,
        current_jobs_delayed: 0,
        current_jobs_buried: 0,
        total_jobs: 0,
        current_using: 0,
        current_waiting: 0,
        current_watching: 0,
        pause: 0,
        cmd_delete: 0,
        cmd_pause_tube: 0,
        pause_time_left: 0,
    };

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "statsTube",
            ClientExpect::once()
                .with(vec![Value::from(tube)])
                .returns(response),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    assert_eq!(count, connection.get_message_count().unwrap());
}

#[test]
fn testMessageCountWhenABeanstalkdExceptionOccurs() {
    let tube = "baz1234";

    let exception = PheanstalkError::Client("foobar error".to_owned());

    let client = MockClient::new().on(
        "statsTube",
        ClientExpect::once()
            .with(vec![Value::from(tube)])
            .throws(exception.clone()),
    );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.get_message_count().unwrap_err();
    assert_transport_exception(&e, "foobar error", &exception);
}

#[test]
fn testMessagePriority() {
    let id = "123456";
    let priority = 51;

    let tube = "baz";

    let response = JobStats {
        id: JobId::new(id).unwrap(),
        tube: tube_name(tube),
        state: JobState::Ready,
        priority,
        age: 0,
        delay: 0,
        time_to_release: 0,
        time_left: 0,
        file: 0,
        reserves: 0,
        timeouts: 0,
        releases: 0,
        buries: 0,
        kicks: 0,
    };

    let client = MockClient::new().on(
        "statsJob",
        ClientExpect::once()
            .with(vec![Value::from(id)])
            .returns(response),
    );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    assert_eq!(priority, connection.get_message_priority(id).unwrap());
}

#[test]
fn testMessagePriorityWhenABeanstalkdExceptionOccurs() {
    let id = "123456";

    let tube = "baz1234";

    let exception = PheanstalkError::Client("foobar error".to_owned());

    let client = MockClient::new().on(
        "statsJob",
        ClientExpect::once()
            .with(vec![Value::from(id)])
            .throws(exception.clone()),
    );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.get_message_priority(id).unwrap_err();
    assert_transport_exception(&e, "foobar error", &exception);
}

/// `put()`'s arguments: the message, the priority, the delay and the ttr.
fn put_args(priority: i64, delay: i64) -> Vec<Value> {
    vec![
        Value::from(FOO_TEST_ENVELOPE),
        Value::Int(priority),
        Value::Int(delay),
        Value::Int(90),
    ]
}

#[test]
fn testSend() {
    let tube = "xyz";

    let body = PhpString::from("foo");
    let headers = test_headers();
    let delay = 1000;
    let expected_delay = delay / 1000;

    let id = "110";
    let id2 = "111";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "put",
            ClientExpect::exactly(2)
                .with(put_args(1024, expected_delay))
                .consecutive(vec![
                    value(JobId::new(id).unwrap()),
                    value(JobId::new(id2).unwrap()),
                ]),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let returned_id = connection
        .send(&body, &headers, delay, None, None, false)
        .unwrap();

    assert_eq!(id, returned_id);

    let returned_id = connection
        .send(&body, &headers, delay, None, None, false)
        .unwrap();

    assert_eq!(id2, returned_id);
}

#[test]
fn testSendOnReconnect() {
    let tube = "xyz";

    let body = PhpString::from("foo");
    let headers = test_headers();
    let delay = 1000;
    let expected_delay = delay / 1000;

    let id = "110";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(2).with(vec![Value::from(tube)]),
        )
        .on(
            "put",
            ClientExpect::exactly(2)
                .with(put_args(1024, expected_delay))
                .consecutive(vec![
                    thrown(connection_exception()),
                    value(JobId::new(id).unwrap()),
                ]),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let returned_id = connection
        .send(&body, &headers, delay, None, None, false)
        .unwrap();

    assert_eq!(id, returned_id);
}

#[test]
fn testSendAfterAFailedReconnect() {
    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(3).with(vec![Value::from("xyz")]),
        )
        .on(
            "put",
            ClientExpect::exactly(3).consecutive(vec![
                thrown(connection_exception()),
                thrown(connection_exception()),
                value(JobId::new("110").unwrap()),
            ]),
        );

    let connection = connection(vec![("tube_name", Value::from("xyz"))], &client);

    let e = connection
        .send(
            &PhpString::from("foo"),
            &PhpArray::new(),
            0,
            None,
            None,
            false,
        )
        .expect_err("The second connection failure should not be retried.");
    assert!(e.is_a(TRANSPORT_EXCEPTION));

    assert_eq!(
        "110",
        connection
            .send(
                &PhpString::from("foo"),
                &PhpArray::new(),
                0,
                None,
                None,
                false
            )
            .unwrap()
    );
}

#[test]
fn testSendWithPriority() {
    let tube = "xyz";

    let body = PhpString::from("foo");
    let headers = test_headers();
    let delay = 1000;
    let priority = 2;
    let expected_delay = delay / 1000;

    let id = "110";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "put",
            ClientExpect::once()
                .with(put_args(priority, expected_delay))
                .returns(JobId::new(id).unwrap()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let returned_id = connection
        .send(&body, &headers, delay, Some(priority), None, false)
        .unwrap();

    assert_eq!(id, returned_id);
}

/// `$connection->send('foo', [], 0, null, $tube)`.
fn send_foo(
    connection: &Connection,
    tube: Option<&str>,
) -> symfony_messenger::exception::Result<String> {
    connection.send(
        &PhpString::from("foo"),
        &PhpArray::new(),
        0,
        None,
        tube,
        false,
    )
}

/// A `useTube()` that keeps the names of the tubes.
fn used_tubes(times: usize) -> (Arc<Mutex<Vec<Value>>>, ClientExpect) {
    let used = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&used);
    let expect = ClientExpect::exactly(times).callback(move |args| {
        lock(&seen).push(args[0].clone());
        value(())
    });
    (used, expect)
}

#[test]
fn testSendToAnotherTube() {
    let (used_tubes, use_tube) = used_tubes(5);

    let client = MockClient::new().on("useTube", use_tube).on(
        "put",
        ClientExpect::exactly(6).returns(JobId::new("110").unwrap()),
    );

    let connection = connection(vec![("tube_name", Value::from("xyz"))], &client);

    for tube in [None, Some("abc"), Some("abc"), Some("xyz"), Some("0"), None] {
        send_foo(&connection, tube).unwrap();
    }

    assert_eq!(
        ["xyz", "abc", "xyz", "0", "xyz"].map(Value::from).to_vec(),
        *lock(&used_tubes)
    );
}

#[test]
fn testSendToAnotherTubeOnReconnect() {
    let (used_tubes, use_tube) = used_tubes(3);

    let client = MockClient::new().on("useTube", use_tube).on(
        "put",
        ClientExpect::exactly(3).consecutive(vec![
            thrown(connection_exception()),
            value(JobId::new("110").unwrap()),
            value(JobId::new("111").unwrap()),
        ]),
    );

    let connection = connection(vec![("tube_name", Value::from("xyz"))], &client);

    assert_eq!("110", send_foo(&connection, Some("abc")).unwrap());
    assert_eq!("111", send_foo(&connection, None).unwrap());
    assert_eq!(
        ["abc", "abc", "xyz"].map(Value::from).to_vec(),
        *lock(&used_tubes)
    );
}

/// The id of `['type' => 'bar']` with the body `foo`, sent with
/// `body_only`; the job's data must be `data`.
fn send_with_body_only(data: &str, keep_headers: bool) -> String {
    let client = MockClient::new().on(
        "put",
        ClientExpect::once()
            .with(vec![
                Value::from(data),
                Value::Int(1024),
                Value::Int(0),
                Value::Int(90),
            ])
            .returns(JobId::new("110").unwrap()),
    );

    body_only(&client)
        .send(
            &PhpString::from("foo"),
            &map(vec![("type", Value::from("bar"))]),
            0,
            None,
            None,
            keep_headers,
        )
        .unwrap()
}

#[test]
fn testSendWithBodyOnlyPutsOnlyTheBodyInTheJob() {
    assert_eq!("110", send_with_body_only("foo", false));
}

#[test]
fn testSendWithBodyOnlyPutsTheHeadersInTheJobWhenAskedToKeepThem() {
    assert_eq!(
        "110",
        send_with_body_only(r#"{"body":"foo","symfony_headers":{"type":"bar"}}"#, true)
    );
}

#[test]
fn testSendWhenABeanstalkdExceptionOccurs() {
    let tube = "xyz";

    let body = PhpString::from("foo");
    let headers = test_headers();
    let delay = 1000;
    let expected_delay = delay / 1000;

    let exception = PheanstalkError::Exception("foo bar".to_owned());

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "put",
            ClientExpect::once()
                .with(put_args(1024, expected_delay))
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection
        .send(&body, &headers, delay, None, None, false)
        .unwrap_err();
    assert_transport_exception(&e, "foo bar", &exception);
}

#[test]
fn testKeepalive() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on("touch", ClientExpect::once().with(vec![Value::from(id)]));

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    connection.keepalive(id, None).unwrap();
}

#[test]
fn testKeepaliveWhenABeanstalkdExceptionOccurs() {
    let id = "123456";

    let tube = "baz123";

    let exception = PheanstalkError::Server("baz error".to_owned());

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "touch",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.keepalive(id, None).unwrap_err();
    assert_transport_exception(&e, "baz error", &exception);
}

#[test]
fn testKeepaliveOnReconnect() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::exactly(2).with(vec![Value::from(tube)]),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .returns(job(id, "foobar")),
        )
        .on(
            "touch",
            ClientExpect::exactly(2)
                .with(vec![Value::from(id)])
                .callback(fails_once()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    connection.keepalive(id, None).unwrap();
}

#[test]
fn testKeepaliveOnReconnectWhenTheJobHasBeenReservedByAnotherConsumer() {
    let id = "123456";

    let tube = "baz";

    let exception = PheanstalkError::JobNotFound;

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "touch",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(connection_exception()),
        )
        .on(
            "reserveJob",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(exception.clone()),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection.keepalive(id, None).unwrap_err();
    assert_transport_exception(&e, &reacquire_message(id), &exception);
}

#[test]
fn testKeepaliveIsSkippedWhileAnotherCommandIsInFlight() {
    let id = "123456";

    let tube = "baz";

    // the connection, set once it is made: the client's callback calls it
    let slot: Arc<OnceLock<Weak<Connection>>> = Arc::new(OnceLock::new());
    let callback_slot = Arc::clone(&slot);
    let keepalive_result: Arc<Mutex<Option<bool>>> = Arc::new(Mutex::new(None));
    let callback_result = Arc::clone(&keepalive_result);

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on("touch", ClientExpect::never())
        .on(
            "delete",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .callback(move |_| {
                    let connection = callback_slot
                        .get()
                        .and_then(Weak::upgrade)
                        .expect("the connection");
                    *lock(&callback_result) = Some(connection.keepalive(id, None).is_ok());
                    Ok(Box::new(()))
                }),
        );

    let connection = Arc::new(connection(vec![("tube_name", Value::from(tube))], &client));
    drop(client);
    slot.set(Arc::downgrade(&connection)).unwrap();

    connection.ack(id).unwrap();
    assert_eq!(Some(true), *lock(&keepalive_result));
}

#[test]
fn testKeepaliveAfterAFailedCommand() {
    let id = "123456";

    let tube = "baz";

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "delete",
            ClientExpect::once()
                .with(vec![Value::from(id)])
                .throws(PheanstalkError::Server("baz error".to_owned())),
        )
        .on("touch", ClientExpect::once().with(vec![Value::from(id)]));

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);

    let e = connection
        .ack(id)
        .expect_err("TransportException should have been thrown.");
    assert!(e.is_a(TRANSPORT_EXCEPTION));

    connection.keepalive(id, None).unwrap();
}

#[rstest]
#[case(0, 0)]
#[case(1, 1)]
#[case(920, 1)]
#[case(1000, 1)]
#[case(1001, 2)]
fn testSendRoundsDelayUpToTheNextSecond(#[case] delay: i64, #[case] expected_delay: i64) {
    let tube = "xyz";
    let body = PhpString::from("foo");
    let headers = test_headers();

    let client = MockClient::new()
        .on(
            "useTube",
            ClientExpect::once().with(vec![Value::from(tube)]),
        )
        .on(
            "put",
            ClientExpect::once().callback(move |args| {
                assert_eq!(Some(&Value::Int(expected_delay)), args.get(2));
                Ok(Box::new(JobId::new(0).unwrap()))
            }),
        );

    let connection = connection(vec![("tube_name", Value::from(tube))], &client);
    connection
        .send(&body, &headers, delay, None, None, false)
        .unwrap();
}
