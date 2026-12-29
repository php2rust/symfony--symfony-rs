//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\ConnectionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/ConnectionTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_mongodb_messenger::transport::collection::Documents;
use php2rs_rustfony_mongodb_messenger::transport::{
    ClientInterface, CollectionInterface, Configuration, Connection, ConnectionInterface, Message,
    WriteOptions,
};
use rstest::rstest;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_console::pcntl::{self, SignalDisposition};
use symfony_messenger::exception::Throwable;
use symfony_php_mongodb::{
    Bson, Document, Manager, MongoException, MongoResult, ObjectId, Session, WriteConcern,
    WriteError,
};

use crate::support::{INVALID_ARGUMENT_EXCEPTION, TRANSPORT_EXCEPTION, lock, server};

/// `\SIGUSR1`.
const SIGUSR1: i64 = 10;

/// A call of a [`MockCollection`].
#[derive(Debug, Clone)]
struct Call {
    method: &'static str,
    arguments: Vec<Bson>,
    /// The documents of `insertOne()` and `insertMany()`.
    documents: Vec<Document>,
    write_concern: Option<WriteConcern>,
    session: Option<Arc<Session>>,
    limit: Option<i64>,
}

/// What a method of a [`MockCollection`] gives.
enum Will {
    Document(Option<Document>),
    Count(i64),
    Id(ObjectId),
    Done,
    Throw(MongoException),
    /// Runs before the next answer.
    Do(Box<dyn FnOnce() + Send>),
}

/// `$this->createMock(Collection::class)`: it records its calls, and gives
/// its answers in order.
#[derive(Default)]
struct MockCollection {
    calls: Mutex<Vec<Call>>,
    answers: Mutex<VecDeque<Will>>,
}

impl MockCollection {
    fn new(answers: impl IntoIterator<Item = Will>) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::default(),
            answers: Mutex::new(answers.into_iter().collect()),
        })
    }

    fn call(
        &self,
        method: &'static str,
        arguments: Vec<Document>,
        documents: Vec<Document>,
        options: Option<&WriteOptions>,
        limit: Option<i64>,
    ) -> MongoResult<Will> {
        lock(&self.calls).push(Call {
            method,
            arguments: arguments.into_iter().map(Bson::from).collect(),
            documents,
            write_concern: options.map(|options| options.write_concern),
            session: options.and_then(|options| options.session.clone()),
            limit,
        });
        loop {
            let answer = lock(&self.answers).pop_front();
            match answer {
                Some(Will::Do(callback)) => callback(),
                Some(Will::Throw(e)) => return Err(e),
                Some(answer) => return Ok(answer),
                None => panic!("{method}() was not expected"),
            }
        }
    }

    fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }

    /// The only call.
    fn the_call(&self) -> Call {
        let calls = self.calls();
        assert_eq!(1, calls.len());
        calls[0].clone()
    }
}

fn document_of(answer: Will) -> Option<Document> {
    match answer {
        Will::Document(document) => document,
        _ => panic!("a document was expected"),
    }
}

fn count_of(answer: &Will) -> i64 {
    match answer {
        Will::Count(count) => *count,
        _ => panic!("a count was expected"),
    }
}

impl CollectionInterface for MockCollection {
    fn count_documents(&self, filter: Document) -> MongoResult<i64> {
        self.call("countDocuments", vec![filter], vec![], None, None)
            .map(|answer| count_of(&answer))
    }

    fn create_index(&self, key: Document, unique: bool) -> MongoResult<String> {
        assert!(!unique);
        self.call("createIndex", vec![key], vec![], None, None)
            .map(|_| String::new())
    }

    fn delete_many(&self, filter: Document) -> MongoResult<i64> {
        self.call("deleteMany", vec![filter], vec![], None, None)
            .map(|answer| count_of(&answer))
    }

    fn delete_one(&self, filter: Document, options: &WriteOptions) -> MongoResult<i64> {
        self.call("deleteOne", vec![filter], vec![], Some(options), None)
            .map(|answer| count_of(&answer))
    }

    fn find(&self, filter: Document, limit: Option<i64>) -> MongoResult<Documents<'_>> {
        let answer = self.call("find", vec![filter], vec![], None, limit)?;
        Ok(Box::new(document_of(answer).into_iter().map(Ok)))
    }

    fn find_one(&self, filter: Document) -> MongoResult<Option<Document>> {
        self.call("findOne", vec![filter], vec![], None, None)
            .map(document_of)
    }

    fn find_one_and_update(
        &self,
        filter: Document,
        update: Document,
        sort: Document,
        options: &WriteOptions,
    ) -> MongoResult<Option<Document>> {
        let arguments = vec![filter, update, sort];
        self.call("findOneAndUpdate", arguments, vec![], Some(options), None)
            .map(document_of)
    }

    fn insert_many(
        &self,
        documents: Vec<Document>,
        ordered: bool,
        options: &WriteOptions,
    ) -> MongoResult<()> {
        assert!(!ordered);
        self.call("insertMany", vec![], documents, Some(options), None)
            .map(|_| ())
    }

    fn insert_one(&self, document: Document, options: &WriteOptions) -> MongoResult<ObjectId> {
        match self.call("insertOne", vec![], vec![document], Some(options), None)? {
            Will::Id(id) => Ok(id),
            _ => panic!("an id was expected"),
        }
    }

    fn update_one(
        &self,
        filter: Document,
        update: Document,
        options: &WriteOptions,
    ) -> MongoResult<()> {
        self.call(
            "updateOne",
            vec![filter, update],
            vec![],
            Some(options),
            None,
        )
        .map(|_| ())
    }
}

/// `$this->createMock(Client::class)`.
#[derive(Default)]
struct MockClient(Mutex<Vec<(String, String)>>);

impl ClientInterface for MockClient {
    fn get_collection(
        &self,
        database_name: &str,
        collection_name: &str,
    ) -> Arc<dyn CollectionInterface> {
        lock(&self.0).push((database_name.to_owned(), collection_name.to_owned()));
        MockCollection::new([])
    }
}

fn options(options: &[(&str, Value)]) -> PhpArray {
    options.iter().cloned().collect()
}

fn connection(collection: &Arc<MockCollection>, queue_name: &str, timeout: i64) -> Connection {
    Connection::new(collection.clone(), queue_name, timeout, None).unwrap()
}

fn clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("now", None).unwrap())
}

fn connection_at(
    collection: &Arc<MockCollection>,
    queue_name: &str,
    timeout: i64,
    clock: &Arc<MockClock>,
) -> Connection {
    Connection::new(collection.clone(), queue_name, timeout, Some(clock.clone())).unwrap()
}

/// `new UTCDateTime($clock->now()->modify("$seconds seconds"))`.
fn at(clock: &MockClock, seconds: i64) -> Bson {
    let now = PsrClockInterface::now(clock);
    Bson::DateTime((now.get_timestamp() + seconds) * 1000 + i64::from(now.get_microsecond() / 1000))
}

/// `new RuntimeException($message)`.
fn runtime_exception(message: &str) -> MongoException {
    MongoException::new("RuntimeException", message, 0)
}

fn assert_exception(e: &Throwable, class: &str, message: &str) {
    assert_eq!(message, e.message().to_string_lossy());
    assert!(e.is_a(class));
}

fn doc(fields: Vec<(&str, Bson)>) -> Document {
    fields
        .into_iter()
        .fold(Document::new(), |document, (name, value)| {
            document.with(name, value)
        })
}

/// `createDocumentDeliveredTo($deliveredTo)`.
fn document_delivered_to(delivered_to: &str) -> Document {
    Document::new().with("deliveredTo", delivered_to)
}

/// `createSession()`.
fn session() -> Arc<Session> {
    Arc::new(Arc::new(Manager::default()).start_session())
}

/// `createBulkWriteException($insertedCount, $writeConcernError, $writeErrors)`.
fn bulk_write_exception(
    inserted: i64,
    has_write_concern_error: bool,
    write_errors: &[(i64, &str)],
) -> MongoException {
    MongoException {
        inserted,
        has_write_concern_error,
        write_errors: write_errors
            .iter()
            .map(|(index, message)| WriteError {
                index: *index,
                code: 0,
                message: (*message).to_owned(),
            })
            .collect(),
        ..MongoException::new("BulkWriteException", "Write failed.", 0)
    }
}

fn message(body: &str) -> Message {
    Message {
        body: PhpString::from(body),
        ..Message::default()
    }
}

fn message_in(body: &str, session: &Arc<Session>) -> Message {
    Message {
        session: Some(Arc::clone(session)),
        ..message(body)
    }
}

/// `[$key => $message, ...]`.
fn keyed<const N: usize>(messages: [(&str, Message); N]) -> Vec<(Key, Message)> {
    messages
        .into_iter()
        .map(|(key, message)| (Key::from(key), message))
        .collect()
}

fn keys<T>(items: &[(Key, T)]) -> Vec<String> {
    items
        .iter()
        .map(|(key, _)| String::from_utf8(key.bytes().into_owned()).unwrap())
        .collect()
}

/// `$exceptions[$key]`.
fn exception<'a>(exceptions: &'a [(Key, Throwable)], key: &str) -> &'a Throwable {
    let key = Key::from(key);
    &exceptions
        .iter()
        .find(|(known, _)| *known == key)
        .unwrap()
        .1
}

fn message_text(e: &Throwable) -> String {
    e.message().to_string_lossy().into_owned()
}

#[test]
fn testFromDsn() {
    let client = MockClient::default();

    Connection::from_dsn(
        "mongodb://localhost:27017/db",
        &PhpArray::new(),
        Some(&client),
        None,
    )
    .unwrap();

    assert_eq!(
        vec![("db".to_owned(), "messenger_messages".to_owned())],
        *lock(&client.0)
    );
}

#[test]
fn testFromDsnWithOptions() {
    let client = MockClient::default();
    let options = options(&[
        ("database", Value::from("some_db")),
        ("collection", Value::from("some_collection")),
    ]);

    Connection::from_dsn("mongodb://localhost:27017", &options, Some(&client), None).unwrap();

    assert_eq!(
        vec![("some_db".to_owned(), "some_collection".to_owned())],
        *lock(&client.0)
    );
}

/// `$expected + $defaultConfiguration`.
fn configuration(expected: &[(&str, &str)]) -> Configuration {
    let get = |name: &str, default: &str| {
        expected
            .iter()
            .find(|(known, _)| *known == name)
            .map_or(default, |(_, value)| *value)
            .to_owned()
    };
    Configuration {
        database: get("database", "db"),
        collection: get("collection", "messenger_messages"),
        queue_name: get("queue_name", "default"),
        redeliver_timeout: get("redeliver_timeout", "3600").parse().unwrap(),
    }
}

#[rstest]
#[case::database_from_the_dsn_path(
    "mongodb://localhost:27017/db",
    &[],
    &[],
    "mongodb://localhost:27017/db"
)]
#[case::database_path_encoded(
    "mongodb://localhost/%61pp",
    &[],
    &[("database", "app")],
    "mongodb://localhost/%61pp"
)]
#[case::database_path_encoded_percent(
    "mongodb://localhost/%2561pp",
    &[],
    &[("database", "%61pp")],
    "mongodb://localhost/%2561pp"
)]
#[case::database_path_0(
    "mongodb://localhost/0",
    &[],
    &[("database", "0")],
    "mongodb://localhost/0"
)]
#[case::database_path_encoded_0(
    "mongodb://localhost/%30",
    &[],
    &[("database", "0")],
    "mongodb://localhost/%30"
)]
#[case::multiple_hosts_with_ports(
    "mongodb://host1:27017,host2:27017/db",
    &[],
    &[],
    "mongodb://host1:27017,host2:27017/db"
)]
#[case::multiple_hosts_without_ports(
    "mongodb://host1,host2/db",
    &[],
    &[],
    "mongodb://host1,host2/db"
)]
#[case::multiple_hosts_with_credentials_and_uri_options(
    "mongodb://user:pass@host1:27017,host2:27017/db?retryWrites=true",
    &[],
    &[],
    "mongodb://user:pass@host1:27017,host2:27017/db?retryWrites=true"
)]
#[case::percent_encoded_database_in_the_path(
    "mongodb://localhost/my%2Ddb",
    &[],
    &[("database", "my-db")],
    "mongodb://localhost/my%2Ddb"
)]
#[case::database_named_zero(
    "mongodb://localhost/0",
    &[],
    &[("database", "0")],
    "mongodb://localhost/0"
)]
#[case::question_mark_in_a_value(
    "mongodb://localhost/app?collection=c&appName=a?b",
    &[],
    &[("database", "app"), ("collection", "c")],
    "mongodb://localhost/app?appName=a?b"
)]
#[case::database_from_the_path_takes_precedence_over_the_query(
    "mongodb://localhost/path_db?database=query_db",
    &[],
    &[("database", "path_db")],
    "mongodb://localhost/path_db"
)]
#[case::fragment_is_kept_in_the_uri(
    "mongodb://localhost/app#frag",
    &[],
    &[("database", "app")],
    "mongodb://localhost/app#frag"
)]
#[case::settings_from_the_dsn_query_string_are_extracted(
    "mongodb://localhost:27017/db?collection=my_collection&queue_name=my_queue&redeliver_timeout=100",
    &[],
    &[("collection", "my_collection"), ("queue_name", "my_queue"), ("redeliver_timeout", "100")],
    "mongodb://localhost:27017/db"
)]
#[case::driver_options_in_the_query_string_are_kept(
    "mongodb+srv://localhost/db?replicaSet=repl&queue_name=my_queue&appname=my_app",
    &[],
    &[("queue_name", "my_queue")],
    "mongodb+srv://localhost/db?replicaSet=repl&appname=my_app"
)]
#[case::options_take_precedence_over_the_dsn(
    "mongodb://localhost:27017/db?queue_name=from_query",
    &[("database", "other_db"), ("queue_name", "from_options")],
    &[("database", "other_db"), ("queue_name", "from_options")],
    "mongodb://localhost:27017/db"
)]
#[case::bare_dsn_uses_the_defaults(
    "mongodb://localhost",
    &[],
    &[("database", "app")],
    "mongodb://localhost"
)]
#[case::transport_options_are_removed_from_the_middle(
    "mongodb://localhost/db?retryWrites=true&queue_name=my_queue&w=majority",
    &[],
    &[("queue_name", "my_queue")],
    "mongodb://localhost/db?retryWrites=true&w=majority"
)]
#[case::repeated_transport_options_are_all_removed(
    "mongodb://localhost/db?queue_name=a&queue_name=b&w=1",
    &[],
    &[("queue_name", "b")],
    "mongodb://localhost/db?w=1"
)]
#[case::repeated_uri_options_are_kept_in_order(
    "mongodb://localhost/db?readPreferenceTags=dc:ny&queue_name=q&readPreferenceTags=dc:sf",
    &[],
    &[("queue_name", "q")],
    "mongodb://localhost/db?readPreferenceTags=dc:ny&readPreferenceTags=dc:sf"
)]
#[case::encoded_ampersand_in_a_value_is_kept(
    "mongodb://localhost/db?appName=my%26app&queue_name=q&w=majority",
    &[],
    &[("queue_name", "q")],
    "mongodb://localhost/db?appName=my%26app&w=majority"
)]
#[case::equals_sign_in_a_value_is_kept(
    "mongodb://localhost/db?appName=a=b&queue_name=q",
    &[],
    &[("queue_name", "q")],
    "mongodb://localhost/db?appName=a=b"
)]
fn testBuildConfiguration(
    #[case] dsn: &str,
    #[case] given: &[(&str, &str)],
    #[case] expected_configuration: &[(&str, &str)],
    #[case] expected_uri: &str,
) {
    let given = given
        .iter()
        .map(|(name, value)| (*name, Value::from(*value)))
        .collect();

    assert_eq!(
        (
            configuration(expected_configuration),
            expected_uri.to_owned()
        ),
        Connection::build_configuration(dsn, &given).unwrap()
    );
}

#[rstest]
#[case::invalid_scheme(
    "doctrine://default",
    None,
    "The given MongoDB Messenger DSN is invalid. Expecting \"mongodb://\" or \"mongodb+srv://\"."
)]
#[case::last_host_without_port(
    "mongodb://host1:27017,host2/db",
    None,
    "The given MongoDB DSN is invalid. When it lists several hosts, add the port of the last one too."
)]
#[case::question_mark_in_user_information(
    "mongodb://user:p?ss@localhost/app",
    None,
    "The given MongoDB DSN is invalid."
)]
#[case::empty_collection_in_the_dsn(
    "mongodb://localhost/app?collection=",
    None,
    "The \"collection\" DSN option must not be empty."
)]
#[case::empty_database_in_the_dsn(
    "mongodb://localhost/app?database=",
    None,
    "The \"database\" DSN option must not be empty."
)]
#[case::empty_collection_option(
    "mongodb://localhost/app",
    Some(("collection", "")),
    "The \"collection\" option must not be empty."
)]
#[case::unknown_option(
    "mongodb://localhost:27017/db",
    Some(("foo", "bar")),
    "Unknown option found: [foo]. Allowed options are [database, collection, queue_name, redeliver_timeout]."
)]
#[case::invalid_redeliver_timeout(
    "mongodb://localhost:27017/db",
    Some(("redeliver_timeout", "invalid")),
    "The \"redeliver_timeout\" option must be an integer, \"string\" given."
)]
fn testInvalidDsn(
    #[case] dsn: &str,
    #[case] option: Option<(&str, &str)>,
    #[case] expected_message: &str,
) {
    let options = option
        .into_iter()
        .map(|(name, value)| (name, Value::from(value)))
        .collect();

    let e = Connection::build_configuration(dsn, &options).unwrap_err();

    assert_exception(&e, INVALID_ARGUMENT_EXCEPTION, expected_message);
}

/// Checks the filter, the update, the sort and the options of the
/// `findOneAndUpdate()` of a connection to messages that expire after 100
/// seconds.
fn assert_claims(call: &Call, clock: &MockClock, unique_id: &str, queue_names: &[&str]) {
    let queue_names = queue_names.iter().map(|name| Bson::from(*name)).collect();
    let expired = doc(vec![("$lt", at(clock, -100))]);
    let any_of = vec![
        Bson::from(doc(vec![("deliveredAt", Bson::Null)])),
        Bson::from(doc(vec![("deliveredAt", expired.into())])),
    ];
    let delivered = doc(vec![
        ("deliveredTo", unique_id.into()),
        ("deliveredAt", at(clock, 0)),
    ]);

    assert_eq!("findOneAndUpdate", call.method);
    assert_eq!(
        vec![
            Bson::from(doc(vec![
                ("$or", Bson::Array(any_of)),
                ("availableAt", doc(vec![("$lte", at(clock, 0))]).into()),
                (
                    "queueName",
                    doc(vec![("$in", Bson::Array(queue_names))]).into()
                ),
            ])),
            doc(vec![("$set", delivered.into())]).into(),
            Document::new().with("availableAt", 1).into(),
        ],
        call.arguments
    );
    assert_eq!(Some(WriteConcern::Majority), call.write_concern);
    assert!(call.session.is_none());
}

/// `get()` of a connection to the queue `foobar` with a document that is
/// delivered to it.
fn get(queue_names: Option<&[&str]>, claimed: &[&str]) {
    let clock = clock();
    let collection = MockCollection::new([]);
    let connection = connection_at(&collection, "foobar", 100, &clock);
    let document = document_delivered_to(connection.get_unique_id());
    lock(&collection.answers).push_back(Will::Document(Some(document.clone())));

    let queue_names: Option<Vec<String>> =
        queue_names.map(|names| names.iter().map(|name| (*name).to_owned()).collect());

    assert_eq!(
        Some(document),
        connection.get(queue_names.as_deref()).unwrap()
    );
    assert_claims(
        &collection.the_call(),
        &clock,
        connection.get_unique_id(),
        claimed,
    );
}

#[test]
fn testGet() {
    get(None, &["foobar"]);
}

#[test]
fn testGetClaimsAcrossSeveralQueuesWithASingleRequest() {
    get(Some(&["foo", "bar"]), &["foo", "bar"]);
}

#[test]
fn testGetSupportsASingleQueue() {
    get(Some(&["single"]), &["single"]);
}

#[test]
fn testGetThrowsWhenNoQueueIsGiven() {
    let connection = connection(&MockCollection::new([]), "foobar", 100);

    assert_exception(
        &connection.get(Some(&[])).unwrap_err(),
        INVALID_ARGUMENT_EXCEPTION,
        "At least one queue name is required.",
    );
}

#[test]
fn testGetWrapsMongoExceptions() {
    let collection = MockCollection::new([Will::Throw(runtime_exception("Foo bar baz"))]);

    let e = connection(&collection, "queueName", 100)
        .get(None)
        .unwrap_err();

    assert_exception(&e, TRANSPORT_EXCEPTION, "Foo bar baz");
    assert!(
        e.previous()
            .unwrap()
            .is_a("MongoDB\\Driver\\Exception\\RuntimeException")
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testGetDispatchesTheSignalsRaisedWhileWaitingOnTheServer(#[case] fails: bool) {
    let received = Arc::new(Mutex::new(false));
    let previous_handler = pcntl::pcntl_signal_get_handler(SIGUSR1).unwrap();
    let previous_async = pcntl::pcntl_async_signals(Some(true));
    let flag = Arc::clone(&received);
    pcntl::pcntl_signal(
        SIGUSR1,
        SignalDisposition::handler(move |_| {
            *lock(&flag) = true;
            Ok(())
        }),
    )
    .unwrap();

    let flag = Arc::clone(&received);
    let collection = MockCollection::new([
        Will::Do(Box::new(move || {
            pcntl::posix_kill(pcntl::posix_getpid(), SIGUSR1).unwrap();

            assert!(!*lock(&flag));
        })),
        if fails {
            Will::Throw(runtime_exception("No suitable servers found."))
        } else {
            Will::Document(None)
        },
    ]);

    match connection(&collection, "default", 3_600).get(None) {
        Ok(document) => {
            assert!(document.is_none());
            assert!(!fails);
        }
        Err(e) => {
            assert!(fails, "{}", message_text(&e));
            assert!(e.is_a(TRANSPORT_EXCEPTION));
        }
    }

    assert!(*lock(&received));
    assert!(pcntl::pcntl_async_signals(None));

    pcntl::pcntl_signal(SIGUSR1, previous_handler).unwrap();
    pcntl::pcntl_async_signals(Some(previous_async));
}

#[test]
fn testGetWithEmptyCollection() {
    let collection = MockCollection::new([Will::Document(None)]);
    let connection = connection(&collection, "default", 3_600);

    assert!(connection.get(None).unwrap().is_none());
}

#[test]
fn testGetWithUnmatchedDeliveredAt() {
    let document = document_delivered_to("someoneElse");
    let collection = MockCollection::new([Will::Document(Some(document))]);
    let connection = connection(&collection, "default", 3_600);

    assert!(connection.get(None).unwrap().is_none());
}

/// The only document of the only `insertOne()`, which has the majority
/// write concern.
fn inserted(collection: &MockCollection) -> Document {
    let mut call = collection.the_call();
    assert_eq!("insertOne", call.method);
    assert_eq!(Some(WriteConcern::Majority), call.write_concern);
    assert!(call.session.is_none());
    assert_eq!(1, call.documents.len());
    call.documents.remove(0)
}

fn headers(headers: &[(&str, &str)]) -> PhpArray {
    headers
        .iter()
        .map(|(name, value)| (*name, Value::from(*value)))
        .collect()
}

#[test]
fn testSend() {
    let object_id = ObjectId::new();
    let clock = clock();
    let collection = MockCollection::new([Will::Id(object_id)]);

    let connection = connection_at(&collection, "foobar", 3_600, &clock);
    let id = connection.send(&Message {
        headers: headers(&[("type", "foo")]),
        ..message("serializedEnvelope")
    });

    assert_eq!(object_id, id.unwrap());
    assert_eq!(
        doc(vec![
            ("body", "serializedEnvelope".into()),
            ("headers", Document::new().with("type", "foo").into()),
            ("queueName", "foobar".into()),
            ("createdAt", at(&clock, 0)),
            ("availableAt", at(&clock, 0)),
        ]),
        inserted(&collection)
    );
}

#[test]
fn testSendReadsTheTimeWithoutAClock() {
    // 2024-05-02 12:00:00
    let _guard = php2rs_compatibility_tools::value::clock::mock(1_714_651_200);

    let collection = MockCollection::new([Will::Id(ObjectId::new())]);
    connection(&collection, "foobar", 3_600)
        .send(&message("serializedEnvelope"))
        .unwrap();

    assert_eq!(
        Some(&Bson::DateTime(1_714_651_200_000)),
        inserted(&collection).get("createdAt")
    );
}

#[test]
fn testSendWithDelay() {
    let object_id = ObjectId::new();
    let clock = clock();
    let collection = MockCollection::new([Will::Id(object_id)]);

    let connection = connection_at(&collection, "foobar", 3_600, &clock);
    let id = connection.send(&Message {
        delay: 100_000,
        ..message("serializedEnvelope")
    });

    assert_eq!(object_id, id.unwrap());
    let document = inserted(&collection);
    assert_eq!(Some(&at(&clock, 0)), document.get("createdAt"));
    assert_eq!(Some(&at(&clock, 100)), document.get("availableAt"));
}

#[test]
fn testSendWithAnExplicitQueue() {
    let collection = MockCollection::new([Will::Id(ObjectId::new())]);

    connection(&collection, "foobar", 3_600)
        .send(&Message {
            queue_name: Some("bar".to_owned()),
            ..message("serializedEnvelope")
        })
        .unwrap();

    assert_eq!(
        Some(&Bson::from("bar")),
        inserted(&collection).get("queueName")
    );
}

#[test]
fn testSendWrapsMongoExceptions() {
    let collection = MockCollection::new([Will::Throw(runtime_exception("Foo bar baz"))]);

    let e = connection(&collection, "queueName", 100)
        .send(&message("body"))
        .unwrap_err();

    assert_exception(&e, TRANSPORT_EXCEPTION, "Foo bar baz");
}

#[test]
fn the_driver_refuses_a_body_that_is_not_utf8() {
    let body = Message {
        body: PhpString::from(b"\xff".to_vec()),
        ..Message::default()
    };
    let header = Message {
        headers: std::iter::once(("type", Value::string(b"\xff".to_vec()))).collect(),
        ..Message::default()
    };
    let connection = connection(&MockCollection::new([]), "queueName", 100);

    for (message, path) in [(body, "body"), (header, "headers.type")] {
        let expected = format!("Detected invalid UTF-8 for field path \"{path}\": \u{fffd}");
        let e = connection.send(&message).unwrap_err();
        assert_exception(&e, TRANSPORT_EXCEPTION, &expected);
        let sent = connection
            .send_batch(&keyed([("a", message.clone()), ("b", Message::default())]))
            .unwrap();
        assert_eq!(vec!["a", "b"], keys(&sent.exceptions));
        assert_exception(&sent.exceptions[1].1, TRANSPORT_EXCEPTION, &expected);
    }
}

#[test]
fn a_transaction_has_its_own_write_concern() {
    // The driver asks the server if it has transactions, as PHP's does
    if server().is_none() {
        return;
    }
    let collection = MockCollection::new([Will::Id(ObjectId::new())]);
    let session = session();
    session.start_transaction().unwrap();

    connection(&collection, "foobar", 100)
        .send(&message_in("body", &session))
        .unwrap();

    let call = collection.the_call();
    assert_eq!(Some(WriteConcern::Default), call.write_concern);
    assert!(Arc::ptr_eq(&session, &call.session.unwrap()));
}

/// The documents of the only `insertMany()`, without their ids, and the
/// ids.
fn split_ids(call: &Call) -> (Vec<Document>, Vec<ObjectId>) {
    call.documents
        .iter()
        .map(|document| {
            let id = match document.get("_id") {
                Some(Bson::ObjectId(id)) => ObjectId::from(*id),
                id => panic!("{id:?}"),
            };
            let fields = document.fields().iter().filter(|(name, _)| name != "_id");
            let document = fields.fold(Document::new(), |document, (name, value)| {
                document.with(name, value.clone())
            });
            (document, id)
        })
        .unzip()
}

#[test]
fn testSendBatch() {
    let clock = clock();
    let collection = MockCollection::new([Will::Done]);

    let connection = connection_at(&collection, "foobar", 3_600, &clock);
    let batch = connection
        .send_batch(&keyed([
            (
                "a",
                Message {
                    headers: headers(&[("type", "foo")]),
                    ..message("first")
                },
            ),
            (
                "b",
                Message {
                    delay: 100_000,
                    queue_name: Some("bar".to_owned()),
                    ..message("second")
                },
            ),
        ]))
        .unwrap();

    let call = collection.the_call();
    assert_eq!("insertMany", call.method);
    assert_eq!(Some(WriteConcern::Majority), call.write_concern);
    assert!(call.session.is_none());
    let (documents, ids) = split_ids(&call);
    assert_eq!(
        vec![
            doc(vec![
                ("body", "first".into()),
                ("headers", Document::new().with("type", "foo").into()),
                ("queueName", "foobar".into()),
                ("createdAt", at(&clock, 0)),
                ("availableAt", at(&clock, 0)),
            ]),
            doc(vec![
                ("body", "second".into()),
                ("headers", Document::new().into()),
                ("queueName", "bar".into()),
                ("createdAt", at(&clock, 0)),
                ("availableAt", at(&clock, 100)),
            ]),
        ],
        documents
    );
    assert_eq!(
        vec![(Key::from("a"), ids[0]), (Key::from("b"), ids[1])],
        batch.ids
    );
    assert!(batch.exceptions.is_empty());
}

#[test]
fn testSendBatchInsertsTheMessagesOfEachSessionWithTheirOwnRequest() {
    let first = session();
    let other = session();
    let collection = MockCollection::new([Will::Done, Will::Done, Will::Done, Will::Done]);

    let batch = connection(&collection, "foobar", 3_600)
        .send_batch(&keyed([
            ("0", message("a")),
            ("1", message_in("b", &first)),
            ("2", message_in("c", &first)),
            ("3", message_in("d", &other)),
            ("4", message("e")),
        ]))
        .unwrap();

    let requests = collection.calls();
    let bodies: Vec<Vec<&str>> = requests
        .iter()
        .map(|call| {
            call.documents
                .iter()
                .map(|document| document.get("body").and_then(Bson::as_str).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(
        vec![vec!["a"], vec!["b", "c"], vec!["d"], vec!["e"]],
        bodies
    );
    let is = |request: usize, session: &Arc<Session>| {
        Arc::ptr_eq(session, requests[request].session.as_ref().unwrap())
    };
    assert!(requests[0].session.is_none());
    assert!(is(1, &first));
    assert!(is(2, &other));
    assert!(requests[3].session.is_none());
    assert_eq!(vec!["0", "1", "2", "3", "4"], keys(&batch.ids));
    assert!(batch.exceptions.is_empty());
}

#[test]
fn testSendBatchReportsTheMessagesTheServerRejected() {
    let e = bulk_write_exception(2, false, &[(1, "E11000 duplicate key error")]);
    let collection = MockCollection::new([Will::Throw(e), Will::Done]);

    let batch = connection(&collection, "foobar", 3_600)
        .send_batch(&keyed([
            ("a", message("a")),
            ("b", message("b")),
            ("c", message("c")),
            ("d", message_in("d", &session())),
        ]))
        .unwrap();

    assert_eq!(2, collection.calls().len());
    assert_eq!(vec!["a", "c", "d"], keys(&batch.ids));
    assert_eq!(vec!["b"], keys(&batch.exceptions));
    assert_exception(
        exception(&batch.exceptions, "b"),
        TRANSPORT_EXCEPTION,
        "E11000 duplicate key error",
    );
}

#[test]
fn testSendBatchReportsTheMessagesNotSentAfterAnErrorStoppedTheInsert() {
    let e = bulk_write_exception(1, false, &[(1, "E11000 duplicate key error")]);
    let collection = MockCollection::new([Will::Throw(e)]);

    let batch = connection(&collection, "foobar", 3_600)
        .send_batch(&keyed([
            ("a", message("a")),
            ("b", message("b")),
            ("c", message("c")),
            ("d", message_in("d", &session())),
        ]))
        .unwrap();

    assert_eq!(1, collection.calls().len());
    assert_eq!(vec!["a"], keys(&batch.ids));
    assert_eq!(vec!["b", "c", "d"], keys(&batch.exceptions));
    let of = |key| exception(&batch.exceptions, key);
    assert_eq!("E11000 duplicate key error", message_text(of("b")));
    assert_eq!("Write failed.", message_text(of("c")));
    let previous = of("c").previous().unwrap();
    assert!(previous.is_a("MongoDB\\Driver\\Exception\\BulkWriteException"));
    assert!(Arc::ptr_eq(of("c"), of("d")));
}

#[test]
fn testSendBatchReportsAllMessagesOfARequestThatFailedItsWriteConcernAsNotInserted() {
    let collection = MockCollection::new([Will::Throw(bulk_write_exception(2, true, &[]))]);

    let batch = connection(&collection, "foobar", 3_600)
        .send_batch(&keyed([("0", message("a")), ("1", message("b"))]))
        .unwrap();

    assert_eq!(Vec::<(Key, ObjectId)>::new(), batch.ids);
    assert_eq!(vec!["0", "1"], keys(&batch.exceptions));
}

#[test]
fn testSendBatchStopsAtTheFirstFailedRequest() {
    let session = session();
    let collection =
        MockCollection::new([Will::Done, Will::Throw(runtime_exception("Foo bar baz"))]);

    let batch = connection(&collection, "foobar", 3_600)
        .send_batch(&keyed([
            ("a", message("a")),
            ("b", message_in("b", &session)),
            ("c", message_in("c", &session)),
            ("d", message("d")),
        ]))
        .unwrap();

    assert_eq!(2, collection.calls().len());
    assert_eq!(vec!["a"], keys(&batch.ids));
    assert_eq!(vec!["b", "c", "d"], keys(&batch.exceptions));
    assert_eq!(
        "Foo bar baz",
        message_text(exception(&batch.exceptions, "d"))
    );
}

#[test]
fn testSendBatchWrapsMongoExceptions() {
    let collection = MockCollection::new([Will::Throw(runtime_exception("Foo bar baz"))]);

    let batch = connection(&collection, "queueName", 100)
        .send_batch(&keyed([("a", message("a")), ("b", message("b"))]))
        .unwrap();

    assert_eq!(Vec::<(Key, ObjectId)>::new(), batch.ids);
    assert_eq!(vec!["a", "b"], keys(&batch.exceptions));
    let a = exception(&batch.exceptions, "a");
    assert_exception(a, TRANSPORT_EXCEPTION, "Foo bar baz");
    assert!(Arc::ptr_eq(a, exception(&batch.exceptions, "b")));
}

fn id_filter(id: ObjectId) -> Bson {
    Document::new().with("_id", id).into()
}

#[rstest]
#[case(2, true)]
#[case(1, true)]
#[case(0, false)]
fn testAck(#[case] deleted_count: i64, #[case] expected_result: bool) {
    let collection = MockCollection::new([Will::Count(deleted_count)]);
    let object_id = ObjectId::new();

    let connection = connection(&collection, "queueName", 100);

    assert_eq!(
        expected_result,
        connection.ack(&object_id.to_string()).unwrap()
    );
    let call = collection.the_call();
    assert_eq!("deleteOne", call.method);
    assert_eq!(vec![id_filter(object_id)], call.arguments);
}

#[test]
fn testAckWrapsMongoExceptions() {
    let collection = MockCollection::new([Will::Throw(runtime_exception("Foo bar baz"))]);

    let e = connection(&collection, "queueName", 100)
        .ack(&ObjectId::new().to_string())
        .unwrap_err();

    assert_exception(&e, TRANSPORT_EXCEPTION, "Foo bar baz");
}

#[test]
fn an_id_that_is_not_an_object_id_is_refused() {
    let e = connection(&MockCollection::new([]), "queueName", 100)
        .ack("some_id")
        .unwrap_err();

    assert_exception(
        &e,
        TRANSPORT_EXCEPTION,
        "Error parsing ObjectId string: some_id",
    );
}

#[rstest]
#[case(2, true)]
#[case(1, true)]
#[case(0, false)]
fn testReject(#[case] deleted_count: i64, #[case] expected_result: bool) {
    let collection = MockCollection::new([Will::Count(deleted_count)]);
    let object_id = ObjectId::new();

    let connection = connection(&collection, "queueName", 100);

    assert_eq!(
        expected_result,
        connection.reject(&object_id.to_string()).unwrap()
    );
    let call = collection.the_call();
    assert_eq!("deleteOne", call.method);
    assert_eq!(vec![id_filter(object_id)], call.arguments);
}

#[rstest]
#[case::no_interval(None)]
#[case::interval_equal_to_the_redeliver_timeout(Some(100))]
fn testKeepaliveRenewsTheLeaseOfTheMessagesItClaimed(#[case] seconds: Option<i64>) {
    let clock = clock();
    let collection = MockCollection::new([Will::Done]);
    let connection = connection_at(&collection, "queueName", 100, &clock);
    let object_id = ObjectId::new();

    connection
        .keepalive(&object_id.to_string(), seconds)
        .unwrap();

    let call = collection.the_call();
    assert_eq!("updateOne", call.method);
    let delivered = doc(vec![("deliveredAt", at(&clock, 0))]);
    assert_eq!(
        vec![
            Document::new()
                .with("_id", object_id)
                .with("deliveredTo", connection.get_unique_id())
                .into(),
            Bson::from(doc(vec![("$set", delivered.into())])),
        ],
        call.arguments
    );
    assert_eq!(Some(WriteConcern::Majority), call.write_concern);
}

#[test]
fn testKeepaliveThrowsWhenTheIntervalIsLongerThanTheRedeliverTimeout() {
    let e = connection(&MockCollection::new([]), "queueName", 100)
        .keepalive(&ObjectId::new().to_string(), Some(101))
        .unwrap_err();

    assert_exception(
        &e,
        TRANSPORT_EXCEPTION,
        "MongoDB redeliver_timeout (100s) cannot be smaller than the keepalive interval (101s).",
    );
}

#[test]
fn testKeepaliveWrapsMongoExceptions() {
    let collection = MockCollection::new([Will::Throw(runtime_exception("Foo bar baz"))]);

    let e = connection(&collection, "queueName", 100)
        .keepalive(&ObjectId::new().to_string(), None)
        .unwrap_err();

    assert_exception(&e, TRANSPORT_EXCEPTION, "Foo bar baz");
}

#[test]
fn testGetMessageCount() {
    let collection = MockCollection::new([Will::Count(7)]);

    let connection = connection(&collection, "queueName", 100);

    assert_eq!(7, connection.get_message_count().unwrap());
    assert_eq!("countDocuments", collection.the_call().method);
}

#[test]
fn testFind() {
    let document = Document::new();
    let object_id = ObjectId::new();
    let collection = MockCollection::new([Will::Document(Some(document.clone()))]);

    let connection = connection(&collection, "queueName", 100);

    assert_eq!(
        Some(document),
        connection.find(&object_id.to_string()).unwrap()
    );
    let call = collection.the_call();
    assert_eq!("findOne", call.method);
    assert_eq!(vec![id_filter(object_id)], call.arguments);
}

#[test]
fn testFindAll() {
    let document = Document::new().with("body", "...");
    let collection = MockCollection::new([Will::Document(Some(document.clone()))]);

    let connection = connection(&collection, "queueName", 100);
    let documents: Vec<Document> = connection
        .find_all(Some(50))
        .unwrap()
        .map(|document| document.unwrap())
        .collect();

    assert_eq!(vec![document], documents);
    let call = collection.the_call();
    assert_eq!("find", call.method);
    assert_eq!(Some(50), call.limit);
}

#[test]
fn testDeleteAll() {
    let collection = MockCollection::new([Will::Count(1)]);

    connection(&collection, "queueName", 100)
        .delete_all()
        .unwrap();

    let call = collection.the_call();
    assert_eq!("deleteMany", call.method);
    assert_eq!(
        vec![Bson::from(Document::new().with("queueName", "queueName"))],
        call.arguments
    );
}

#[test]
fn testSetup() {
    let collection = MockCollection::new([Will::Done]);

    connection(&collection, "queueName", 100).setup().unwrap();

    let call = collection.the_call();
    assert_eq!("createIndex", call.method);
    assert_eq!(
        vec![Bson::from(
            Document::new()
                .with("availableAt", 1)
                .with("queueName", 1)
                .with("deliveredAt", 1)
        )],
        call.arguments
    );
}
