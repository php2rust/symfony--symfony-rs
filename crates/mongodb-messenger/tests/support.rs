//! `Fixtures\DummyMessage` and the test doubles of the tests.
//!
//! Upstream: symfony/mongodb-messenger Tests/Fixtures/DummyMessage.php

use std::collections::VecDeque;
use std::env;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_mongodb_messenger::stamp::MongoDbReceivedStamp;
use php2rs_rustfony_mongodb_messenger::transport::connection::FoundDocuments;
use php2rs_rustfony_mongodb_messenger::transport::{
    Client, ClientInterface, ConnectionInterface, Message, SentBatch,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface, classes};
use symfony_php_mongodb::{Document, ObjectId};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Tests\\Fixtures\\DummyMessage";
pub const LOGIC_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\LogicException";
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";
pub const TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\TransportException";

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `DummyMessage`: `private string $message`.
#[derive(Debug)]
struct DummyMessage(Value);

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        DUMMY_MESSAGE
    }

    fn properties(&self) -> PhpArray {
        std::iter::once((format!("\0{DUMMY_MESSAGE}\0message"), self.0.clone())).collect()
    }
}

/// `new Envelope(new DummyMessage($message), $stamps)`.
pub fn dummy(message: &str, stamps: Vec<Stamp>) -> Envelope {
    classes::register_class(DUMMY_MESSAGE, |properties| {
        let message = properties.iter().next().map(|(_, value)| value.clone());
        Ok(Arc::new(DummyMessage(message.unwrap_or_default())))
    });
    Envelope::new(Arc::new(DummyMessage(Value::from(message))), stamps)
}

/// `$envelope->getMessage()->getMessage()`.
pub fn message_of(envelope: &Envelope) -> String {
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    match envelope.get_message().properties().iter().next() {
        Some((_, Value::String(value))) => value.to_string_lossy().into_owned(),
        value => panic!("{value:?}"),
    }
}

pub fn messages_of(envelopes: &[Envelope]) -> Vec<String> {
    envelopes.iter().map(message_of).collect()
}

/// `$envelope->last(TransportMessageIdStamp::class)?->getId()`.
pub fn message_id(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|stamp| match stamp.get_id() {
            Value::String(id) => id.to_string_lossy().into_owned(),
            id => panic!("{id:?}"),
        })
}

/// `$envelope->last(MongoDbReceivedStamp::class)`.
pub fn received(envelope: &Envelope) -> MongoDbReceivedStamp {
    envelope
        .last_of::<MongoDbReceivedStamp>(MongoDbReceivedStamp::CLASS)
        .unwrap()
}

pub fn php_serializer() -> Arc<dyn SerializerInterface> {
    Arc::new(PhpSerializer::new())
}

/// `new TransportException($message)`.
pub fn transport_exception(message: &str) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message).into_throwable()
}

/// `['body' => $body, 'headers' => $headers]`; no `headers` for `None`.
pub fn encoded(body: &str, headers: Option<&[(&str, &str)]>) -> PhpArray {
    let headers = headers.map(|headers| {
        let headers = headers
            .iter()
            .map(|(name, value)| (*name, Value::from(*value)))
            .collect();
        (Key::from("headers"), Value::Array(headers))
    });
    std::iter::once((Key::from("body"), Value::from(body)))
        .chain(headers)
        .collect()
}

type Encode = Box<dyn Fn(&Envelope) -> Result<PhpArray> + Send + Sync>;
type Decode = Box<dyn Fn() -> Result<Envelope> + Send + Sync>;

/// `$this->createStub(SerializerInterface::class)`.
pub struct StubSerializer {
    encode: Encode,
    decode: Decode,
}

impl StubSerializer {
    /// A stub that `encode()`s to what `encode` gives.
    pub fn encoding(
        encode: impl Fn(&Envelope) -> PhpArray + Send + Sync + 'static,
    ) -> Arc<dyn SerializerInterface> {
        Arc::new(Self {
            encode: Box::new(move |envelope| Ok(encode(envelope))),
            decode: Box::new(|| panic!("decode() is not expected")),
        })
    }

    /// A stub that `decode()`s to what `decode` gives.
    pub fn decoding(
        decode: impl Fn() -> Result<Envelope> + Send + Sync + 'static,
    ) -> Arc<dyn SerializerInterface> {
        Arc::new(Self {
            encode: Box::new(|_| panic!("encode() is not expected")),
            decode: Box::new(decode),
        })
    }

    pub fn unused() -> Arc<dyn SerializerInterface> {
        Self::decoding(|| panic!("decode() is not expected"))
    }
}

impl SerializerInterface for StubSerializer {
    fn decode(&self, _encoded_envelope: &PhpArray) -> Result<Envelope> {
        (self.decode)()
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        (self.encode)(envelope)
    }
}

/// A call of a [`MockConnection`].
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Get(Option<Vec<String>>),
    Send(Sent),
    SendBatch(Vec<(Key, Sent)>),
    Ack(String),
    Reject(String),
    Keepalive(String, Option<i64>),
    GetMessageCount,
    Find(String),
    FindAll(Option<i64>),
    Setup,
}

/// The arguments of `Connection::send()`: the body, the headers, the delay,
/// whether there is a session, and the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub body: PhpString,
    pub headers: PhpArray,
    pub delay: i64,
    pub has_session: bool,
    pub queue_name: Option<String>,
}

impl Sent {
    pub fn new(body: &str, headers: &[(&str, &str)], delay: i64, queue_name: Option<&str>) -> Self {
        Self {
            body: PhpString::from(body),
            headers: headers
                .iter()
                .map(|(name, value)| (*name, Value::from(*value)))
                .collect(),
            delay,
            has_session: false,
            queue_name: queue_name.map(str::to_owned),
        }
    }

    fn of(message: &Message) -> Self {
        Self {
            body: message.body.clone(),
            headers: message.headers.clone(),
            delay: message.delay,
            has_session: message.session.is_some(),
            queue_name: message.queue_name.clone(),
        }
    }
}

/// `$this->createMock(Connection::class)`: it records its calls.
#[derive(Default)]
pub struct MockConnection {
    pub calls: Mutex<Vec<Call>>,
    /// What `get()` and `find_all()` give; `get()` takes the first one.
    pub documents: Mutex<VecDeque<Document>>,
    /// What `find()` gives.
    pub found: Option<Document>,
    /// What `send()` gives.
    pub id: ObjectId,
    /// What `send_batch()` gives.
    pub batch: Mutex<SentBatch>,
    pub message_count: i64,
}

impl MockConnection {
    pub fn with_documents(documents: impl IntoIterator<Item = Document>) -> Arc<Self> {
        Arc::new(Self {
            documents: Mutex::new(documents.into_iter().collect()),
            ..Self::default()
        })
    }

    fn call(&self, call: Call) {
        lock(&self.calls).push(call);
    }

    pub fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }
}

impl ConnectionInterface for MockConnection {
    fn get(&self, queue_names: Option<&[String]>) -> Result<Option<Document>> {
        self.call(Call::Get(queue_names.map(<[String]>::to_vec)));
        Ok(lock(&self.documents).pop_front())
    }

    fn send(&self, message: &Message) -> Result<ObjectId> {
        self.call(Call::Send(Sent::of(message)));
        Ok(self.id)
    }

    fn send_batch(&self, messages: &[(Key, Message)]) -> Result<SentBatch> {
        self.call(Call::SendBatch(
            messages
                .iter()
                .map(|(key, message)| (key.clone(), Sent::of(message)))
                .collect(),
        ));
        Ok(std::mem::take(&mut *lock(&self.batch)))
    }

    fn ack(&self, id: &str) -> Result<bool> {
        self.call(Call::Ack(id.to_owned()));
        Ok(true)
    }

    fn reject(&self, id: &str) -> Result<bool> {
        self.call(Call::Reject(id.to_owned()));
        Ok(true)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.call(Call::Keepalive(id.to_owned(), seconds));
        Ok(())
    }

    fn get_message_count(&self) -> Result<i64> {
        self.call(Call::GetMessageCount);
        Ok(self.message_count)
    }

    fn find(&self, id: &str) -> Result<Option<Document>> {
        self.call(Call::Find(id.to_owned()));
        Ok(self.found.clone())
    }

    fn find_all(&self, limit: Option<i64>) -> Result<FoundDocuments<'_>> {
        self.call(Call::FindAll(limit));
        let documents = lock(&self.documents).clone();
        Ok(Box::new(documents.into_iter().map(Ok)))
    }

    fn setup(&self) -> Result<()> {
        self.call(Call::Setup);
        Ok(())
    }
}

/// The URI of the server that the tests use: `MONGODB_URI`, or
/// `mongodb://localhost:27017`. `None` when no server answers.
pub fn server() -> Option<&'static str> {
    static URI: LazyLock<Option<String>> = LazyLock::new(|| {
        let (uri, probe) = env::var("MONGODB_URI").map_or_else(
            |_| {
                let uri = "mongodb://localhost:27017";
                let probe = format!("{uri}/?serverSelectionTimeoutMS=2000");
                (uri.to_owned(), probe)
            },
            |uri| (uri.clone(), uri),
        );
        let answers = Client::new(&probe)
            .get_manager()
            .execute_command("admin", Document::new().with("ping", 1))
            .is_ok();
        if !answers {
            eprintln!("Skipped: MongoDB server not found.");
        }
        answers.then_some(uri)
    });
    URI.as_deref()
}
