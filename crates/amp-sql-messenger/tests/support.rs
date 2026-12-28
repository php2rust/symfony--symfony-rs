//! `Fixtures\DummyMessage` and the test doubles of the tests.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Fixtures/DummyMessage.php

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, url};
use php2rs_rustfony_amp_sql_messenger::sql::{
    SqlConnectionPool, SqliteConfig, SqliteTransactionMode,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface, classes};

const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Tests\\Fixtures\\DummyMessage";

/// `DummyMessage`: `private string $value`.
#[derive(Debug)]
struct DummyMessage(Value);

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        DUMMY_MESSAGE
    }

    fn properties(&self) -> PhpArray {
        std::iter::once((format!("\0{DUMMY_MESSAGE}\0value"), self.0.clone())).collect()
    }
}

/// `new Envelope(new DummyMessage($value), $stamps)`.
pub fn dummy(value: &str, stamps: Vec<Stamp>) -> Envelope {
    classes::register_class(DUMMY_MESSAGE, |properties| {
        let value = properties.iter().next().map(|(_, value)| value.clone());
        Ok(Arc::new(DummyMessage(value.unwrap_or_default())))
    });
    Envelope::new(Arc::new(DummyMessage(Value::from(value))), stamps)
}

/// `messageValue($envelope)`.
pub fn message_value(envelope: &Envelope) -> String {
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    match envelope.get_message().properties().iter().next() {
        Some((_, Value::String(value))) => value.to_string_lossy().into_owned(),
        value => panic!("{value:?}"),
    }
}

pub fn message_values(envelopes: &[Envelope]) -> Vec<String> {
    envelopes.iter().map(message_value).collect()
}

/// `$envelope->last(TransportMessageIdStamp::class)?->getId()`.
pub fn message_id(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|stamp| stamp.get_id().clone())
}

/// `array_map(strval(...), range($start, $end))`.
pub fn range(range: impl Iterator<Item = u32>) -> Vec<String> {
    range.map(|number| number.to_string()).collect()
}

pub fn php_serializer() -> Arc<dyn SerializerInterface> {
    Arc::new(PhpSerializer::new())
}

type Encode = Box<dyn Fn() -> Result<PhpArray> + Send + Sync>;
type Decode = Box<dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync>;

/// `$this->createStub(SerializerInterface::class)`.
pub struct StubSerializer {
    pub encode: Encode,
    pub decode: Decode,
}

impl SerializerInterface for StubSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, _envelope: &Envelope) -> Result<PhpArray> {
        (self.encode)()
    }
}

/// `['body' => $body]`.
pub fn encoded_body(body: &[u8]) -> PhpArray {
    std::iter::once((
        Key::from("body"),
        Value::String(php2rs_compatibility_tools::value::PhpString::from(
            body.to_vec(),
        )),
    ))
    .collect()
}

/// `delay($seconds)`.
pub fn delay(seconds: f64) {
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

/// `bin2hex(random_bytes($length))`.
pub fn random_hex(length: usize) -> String {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).unwrap();
    String::from_utf8(url::bin2hex(&bytes)).unwrap()
}

/// A database file, removed with its journal at the end of the test.
pub struct DatabaseFile(PathBuf);

impl DatabaseFile {
    pub fn new() -> Self {
        Self(std::env::temp_dir().join(format!("symfony-amp-sql-messenger-{}.db", random_hex(8))))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// `'amp-sqlite:///'.ltrim(str_replace('\\', '/', $path), '/')`.
    pub fn dsn(&self) -> String {
        let path = self.0.to_str().unwrap().replace('\\', "/");
        format!("amp-sqlite:///{}", path.trim_start_matches('/'))
    }

    /// `new SqliteConnectionPool($config, $maxConnections)`.
    pub fn pool(&self, max_connections: usize) -> SqlConnectionPool {
        let config = SqliteConfig::new(self.0.to_str().unwrap())
            .unwrap()
            .with_busy_timeout(1000)
            .with_transaction_mode(SqliteTransactionMode::Immediate);
        SqlConnectionPool::sqlite(
            &config,
            max_connections,
            SqlConnectionPool::DEFAULT_IDLE_TIMEOUT,
        )
    }
}

impl Drop for DatabaseFile {
    fn drop(&mut self) {
        for suffix in ["", "-shm", "-wal"] {
            let mut file = self.0.clone().into_os_string();
            file.push(suffix);
            let _ = std::fs::remove_file(file);
        }
    }
}
