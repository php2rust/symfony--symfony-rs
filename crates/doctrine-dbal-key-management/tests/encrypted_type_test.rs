//! Port of `EncryptedTypeTest`.
//!
//! Upstream: symfony/doctrine-dbal-key-management Tests/EncryptedTypeTest.php Tests/Fixtures/ContextType.php Tests/Fixtures/ContextTypeExtra.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::stream::{
    Resource, fopen, fwrite, rewind, stream_get_contents,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_doctrine_dbal_key_management::EncryptedType;
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::{
    BlobType, ConversionError, FloatType, IntegerType, JsonType, StringType, TextType, Type,
};
use php2rust_doctrine_dbal::{Exception, ParameterType};
use rstest::rstest;
use symfony_key_management::exception::{DECRYPTION_FAILED, INVALID_ARGUMENT, Result, is_a};
use symfony_key_management::key_loader::InMemoryKeyLoader;
use symfony_key_management::local::SealedBoxKms;
use symfony_key_management::test::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
use symfony_key_management::{
    DataKeyStoreInterface as _, Envelope, EnvelopeCrypter, EnvelopeDecrypterInterface,
    EnvelopeEncrypter, EnvelopeEncrypterInterface, RewrappableDataKeyStoreInterface as _,
    StoredEnvelopeEncrypter,
};

use crate::support::{assert_throws, assert_throws_message, box_keypair, open_ssl_kms, random_key};

const VALUE_NOT_CONVERTIBLE: &str = "Doctrine\\DBAL\\Types\\Exception\\ValueNotConvertible";

type Crypter = Arc<dyn EnvelopeCrypter>;

/// A class that extends `StringType` and has its name only.
#[derive(Debug)]
struct NamedStringType(String);

impl Type for NamedStringType {
    fn class(&self) -> &str {
        &self.0
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        StringType.convert_to_php_value(value, platform)
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        StringType.get_sql_declaration(column, platform)
    }
}

/// `new ContextType()`.
fn context_type() -> NamedStringType {
    NamedStringType(
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\Tests\\Fixtures\\ContextType"
            .to_owned(),
    )
}

/// `new ContextTypeExtra()`.
fn context_type_extra() -> NamedStringType {
    NamedStringType(format!("{}Extra", context_type().0))
}

/// `$this->envelopes`.
fn envelopes() -> Crypter {
    Arc::new(EnvelopeEncrypter::new(Arc::new(open_ssl_kms([(
        "app",
        random_key(),
    )]))))
}

fn encrypted(parent: impl Type + 'static, envelopes: &Crypter, key: &str) -> EncryptedType {
    EncryptedType::new(Arc::new(parent), Arc::clone(envelopes), key, None).unwrap()
}

fn named(parent: impl Type + 'static, envelopes: &Crypter, key: &str, name: &str) -> EncryptedType {
    let envelopes = Arc::clone(envelopes);
    EncryptedType::new(Arc::new(parent), envelopes, key, Some(name.as_bytes())).unwrap()
}

/// `$this->makeType($parent)`.
fn make_type(parent: impl Type + 'static) -> EncryptedType {
    encrypted(parent, &envelopes(), "app")
}

fn memory_store() -> Arc<InMemoryDataKeyStore> {
    Arc::new(InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions::default()).unwrap())
}

/// `new StoredEnvelopeEncrypter(new InMemoryDataKeyStore())`.
fn stored() -> Crypter {
    Arc::new(StoredEnvelopeEncrypter::new(memory_store(), None))
}

/// What PHP throws in the conversion.
fn thrown<T>(result: Result<T, ConversionError>) -> Result<T> {
    result.map_err(|e| match e {
        ConversionError::Thrown(e) => e,
        e => panic!("{e}"),
    })
}

fn write(ty: &EncryptedType, value: impl Into<Value>) -> Value {
    let written = ty
        .convert_to_database_value(&value.into(), &SQLitePlatform::new())
        .unwrap();
    assert!(matches!(written, Value::String(_) | Value::Null));
    written
}

fn try_read(ty: &EncryptedType, value: &Value) -> Result<Value> {
    thrown(ty.convert_to_php_value(value, &SQLitePlatform::new()))
}

#[track_caller]
fn read(ty: &EncryptedType, value: &Value) -> Value {
    try_read(ty, value).unwrap()
}

#[track_caller]
fn assert_reads(expected: &str, ty: &EncryptedType, value: &Value) {
    assert_eq!(Value::from(expected), read(ty, value));
}

fn raw(value: &Value) -> &[u8] {
    value.as_string().unwrap().as_bytes()
}

fn envelope(value: &Value) -> Envelope {
    Envelope::from_bytes(raw(value)).unwrap()
}

fn as_stream(value: &[u8]) -> Resource {
    let stream = fopen(b"php://memory", b"r+").unwrap().unwrap();
    fwrite(&stream, value).unwrap();
    rewind(&stream).unwrap();
    stream
}

#[test]
fn testRoundTripWithStringParent() {
    let ty = make_type(StringType);
    let encrypted = write(&ty, "hello@example.com");

    assert_ne!(Value::from("hello@example.com"), encrypted);
    assert_reads("hello@example.com", &ty, &encrypted);
}

#[test]
fn testRoundTripWithIntegerParent() {
    let ty = make_type(IntegerType);
    let encrypted = write(&ty, 42_i64);

    assert_ne!(Value::from("42"), encrypted);
    assert_eq!(Value::Int(42), read(&ty, &encrypted));
}

#[rstest]
#[case::a_sum_that_does_not_round(0.1 + 0.2)]
#[case::pi(std::f64::consts::PI)]
#[case::an_integer(1.0)]
#[case::a_negative_zero(-0.0)]
#[case::a_small_exponent(1.0E-20)]
#[case::the_smallest_positive(f64::MIN_POSITIVE)]
fn testAFloatParentRoundTripsExactly(#[case] value: f64) {
    let ty = make_type(FloatType);

    let Value::Float(given) = read(&ty, &write(&ty, value)) else {
        panic!("a float expected");
    };
    assert_eq!(value.to_bits(), given.to_bits());
}

#[rstest]
#[case::infinity(f64::INFINITY)]
#[case::negative_infinity(f64::NEG_INFINITY)]
#[case::not_a_number(f64::NAN)]
fn testANonFiniteFloatIsRefused(#[case] value: f64) {
    let ty = make_type(FloatType);

    assert_throws_message(
        INVALID_ARGUMENT,
        "is not finite",
        thrown(ty.convert_to_database_value(&Value::Float(value), &SQLitePlatform::new())),
    );
}

#[test]
fn testNullPassesThrough() {
    let ty = make_type(StringType);

    assert_eq!(Value::Null, write(&ty, Value::Null));
    assert_eq!(Value::Null, read(&ty, &Value::Null));
}

#[test]
fn testCiphertextsAreNotDeterministic() {
    let ty = make_type(StringType);

    // each row carries its own envelope with a fresh DEK and IV
    assert_ne!(write(&ty, "hello"), write(&ty, "hello"));
}

#[test]
fn testAStoreBackedEncrypterMakesTheThirdArgumentAScope() {
    let store = memory_store();
    let encrypter: Crypter = Arc::new(StoredEnvelopeEncrypter::new(store.clone(), None));
    let ty = encrypted(StringType, &encrypter, "user.email");

    let stored = write(&ty, "jane@example.com");
    store.forget();

    assert_reads("jane@example.com", &ty, &stored);
    assert_eq!(
        Some(&store.current(b"user.email").unwrap().reference),
        envelope(&stored).reference.as_ref()
    );
    assert_eq!(None, envelope(&stored).wrapped_dek);
}

#[test]
fn testRowsOfAScopeShareOneDataKey() {
    let store = memory_store();
    let encrypter: Crypter = Arc::new(StoredEnvelopeEncrypter::new(store.clone(), None));
    let ty = encrypted(StringType, &encrypter, "user.email");

    let first = envelope(&write(&ty, "one"));
    let second = envelope(&write(&ty, "two"));

    assert_eq!(first.reference, second.reference);
    assert_eq!(1, store.all(None).unwrap().len());
}

#[test]
fn testAColumnMayHoldBothFormatsDuringAMigration() {
    let envelopes = envelopes();
    let legacy = encrypted(StringType, &envelopes, "app");
    let before = write(&legacy, "written before");

    let both: Crypter = Arc::new(StoredEnvelopeEncrypter::new(
        memory_store(),
        Some(envelopes),
    ));
    let migrating = encrypted(StringType, &both, "app");
    let after = write(&migrating, "written after");

    assert_reads("written before", &migrating, &before);
    assert_reads("written after", &migrating, &after);
}

#[test]
fn testAValueWithoutTheContextIsRefused() {
    let envelopes = envelopes();
    let written = envelopes.encrypt(b"app", b"a note", b"").unwrap();
    let ty = encrypted(StringType, &envelopes, "app");

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&ty, &Value::String(written.to_bytes())),
    );
}

#[rstest]
fn testAStableTypeNameSurvivesAParentClassChange(
    #[values("message", "", "0", "message\0name")] name: &str,
) {
    let envelopes = envelopes();
    let before = named(StringType, &envelopes, "app", name);
    let after = named(context_type(), &envelopes, "app", name);

    assert_reads("a note", &after, &write(&before, "a note"));
}

#[rstest]
#[case("message", "other")]
#[case("0", "00")]
#[case("", "0")]
#[case("", "Doctrine\\DBAL\\Types\\StringType")]
fn testDifferentTypeNamesRefuseValuesOfTheSameParentClass(
    #[case] before: &str,
    #[case] after: &str,
) {
    let envelopes = envelopes();
    let first = named(StringType, &envelopes, "app", before);
    let second = named(StringType, &envelopes, "app", after);

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&second, &write(&first, "a note")),
    );
}

#[test]
fn testANullTypeNameKeepsTheParentClassFallback() {
    let envelopes = envelopes();
    let before = encrypted(StringType, &envelopes, "app");
    let after = encrypted(StringType, &envelopes, "app");
    let explicit = named(StringType, &envelopes, "app", StringType.class());

    let written = write(&before, "a note");

    assert_reads("a note", &after, &written);
    assert_reads("a note", &explicit, &written);
}

#[test]
fn testATypeNameTooLongForItsLengthPrefixIsRefused() {
    assert_throws(
        INVALID_ARGUMENT,
        EncryptedType::new(
            Arc::new(StringType),
            envelopes(),
            "app",
            Some(&b"a".repeat(65536)),
        ),
    );
}

#[rstest]
#[case("message", "messageExtra")]
#[case("message\0", "message\0Extra")]
fn testATypeNameCannotBeConfusedWithADecoratorContext(#[case] before: &str, #[case] after: &str) {
    let encrypter = stored();
    let extra = AppendingToTheAad::wrap(&encrypter, "Extra/row-42");
    let row = AppendingToTheAad::wrap(&encrypter, "/row-42");
    let first = named(StringType, &extra, "user.data", before);
    let second = named(StringType, &row, "user.data", after);

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&second, &write(&first, "a note")),
    );
}

#[test]
fn testAParentClassCannotBeConfusedWithADecoratorContext() {
    let encrypter = stored();
    let extra = AppendingToTheAad::wrap(&encrypter, "Extra/row-42");
    let row = AppendingToTheAad::wrap(&encrypter, "/row-42");
    let first = encrypted(context_type(), &extra, "user.data");
    let second = encrypted(context_type_extra(), &row, "user.data");

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&second, &write(&first, "a note")),
    );
}

#[test]
fn testAParentClassTooLongForItsLengthPrefixIsRefused() {
    let mut class = "EncryptedParent".to_owned();
    class.push_str(&"A".repeat(65536 - class.len()));

    assert_throws_message(
        INVALID_ARGUMENT,
        "The parent type name of an encrypted type is at most 65535 bytes long, 65536 given.",
        EncryptedType::new(Arc::new(NamedStringType(class)), envelopes(), "app", None),
    );
}

#[test]
fn testAValueOfAnotherTypeOfTheSameScopeIsRefused() {
    let encrypter = stored();
    let notes = encrypted(TextType, &encrypter, "user.data");
    let label = encrypted(StringType, &encrypter, "user.data");

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&label, &write(&notes, "a note")),
    );
}

#[test]
fn testAValueOfAnotherScopeOfTheSameTypeIsRefused() {
    let encrypter = stored();
    let notes = encrypted(TextType, &encrypter, "user.notes");
    let other = encrypted(TextType, &encrypter, "user.email");

    assert_throws(
        DECRYPTION_FAILED,
        try_read(&other, &write(&notes, "a note")),
    );
}

#[test]
fn testTwoTypesOfTheSameScopeAndTypeReadEachOther() {
    let encrypter = stored();
    let notes = encrypted(TextType, &encrypter, "user.data");
    let elsewhere = encrypted(TextType, &encrypter, "user.data");

    assert_reads("a note", &elsewhere, &write(&notes, "a note"));
}

#[test]
fn testTheContextIsAuthenticatedOnABackendThatRefusesAuthenticatedData() {
    let keys = InMemoryKeyLoader::new([("app", box_keypair())]);
    let kms = SealedBoxKms::new(Arc::new(keys));
    let envelopes: Crypter = Arc::new(EnvelopeEncrypter::new(Arc::new(kms)));
    let notes = encrypted(TextType, &envelopes, "app");
    let roles = encrypted(JsonType, &envelopes, "app");

    let written = write(&notes, r#"{"role":"admin"}"#);

    assert_reads(r#"{"role":"admin"}"#, &notes, &written);
    assert_throws(DECRYPTION_FAILED, try_read(&roles, &written));
}

#[test]
fn testAKeyTooLongForItsLengthPrefixIsRefused() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The key of an encrypted type is at most 65535 bytes long, 65536 given.",
        EncryptedType::new(Arc::new(StringType), envelopes(), "a".repeat(65536), None),
    );
}

#[test]
fn testADecoratingEncrypterAddsItsOwnContextToTheTypes() {
    let decorated = Arc::new(AppendingToTheAad::new(&stored(), "/row-42"));
    let crypter: Crypter = decorated.clone();
    let ty = encrypted(StringType, &crypter, "user.data");

    let written = write(&ty, "a note");
    assert_reads("a note", &ty, &written);

    let seen = decorated.seen.lock().unwrap();
    assert_eq!(2, seen.len());
    // the write and the read must hand the same bytes down
    assert_eq!(seen[0], seen[1]);
    assert!(seen[0].ends_with(b"/row-42"));
    assert!(seen[0].starts_with(b"symfony/key-management/doctrine-dbal/encrypted-type/v1"));
}

#[test]
fn testAColumnIsMovedToAnotherKms() {
    let envelopes = envelopes();
    let kms = open_ssl_kms([("next", random_key())]);
    let target: Crypter = Arc::new(EnvelopeEncrypter::new(Arc::new(kms)));
    let legacy = encrypted(StringType, &envelopes, "app");
    let written = write(&legacy, "jane@example.com");

    let routing: Crypter = Arc::new(RoutingOnKeyId {
        target: Arc::clone(&target),
        legacy: envelopes,
    });
    let rewriting = encrypted(StringType, &routing, "next");
    let rewritten = write(&rewriting, read(&legacy, &written));

    assert_eq!(Some(PhpString::from("next")), envelope(&rewritten).key_id);
    assert_reads(
        "jane@example.com",
        &encrypted(StringType, &target, "next"),
        &rewritten,
    );
}

#[test]
fn testAColumnHandedBackAsAStreamIsRead() {
    let ty = make_type(StringType);
    let encrypted = write(&ty, "jane@example.com");

    assert_reads(
        "jane@example.com",
        &ty,
        &Value::Resource(as_stream(raw(&encrypted))),
    );
}

#[rstest]
#[case::an_empty_string(false)]
#[case::an_empty_stream_as_pdo_pgsql_hands_a_blob_over(true)]
fn testAnEmptyColumnIsRejectedInsteadOfGoingToTheParentType(#[case] stream: bool) {
    let value = if stream {
        Value::Resource(as_stream(b""))
    } else {
        Value::from("")
    };

    assert_not_convertible(&make_type(StringType), &value);
}

#[track_caller]
fn assert_not_convertible(ty: &EncryptedType, value: &Value) {
    let e = try_read(ty, value).unwrap_err();
    assert_eq!(VALUE_NOT_CONVERTIBLE, e.class);
    assert_eq!(
        "Stored value is not a valid KeyManagement envelope.",
        e.message.to_string_lossy()
    );
    assert!(is_a(e.previous.as_deref().unwrap(), INVALID_ARGUMENT));
}

#[test]
fn testAColumnInAnUnknownFormatIsRejectedLikeAMalformedOne() {
    let ty = make_type(StringType);
    let written = write(&ty, "hello@example.com");

    let unknown = [b"\x2A", &raw(&written)[1..]].concat();
    assert_not_convertible(&ty, &Value::string(unknown));
}

#[test]
fn testAnEmptyPlaintextRoundTripsThroughAnEnvelope() {
    let ty = make_type(StringType);
    let encrypted = write(&ty, "");

    // an empty plaintext is framed and authenticated like any other
    assert_ne!(Value::from(""), encrypted);
    assert_reads("", &ty, &encrypted);
}

#[test]
fn testABlobParentHandsItsValueOverAsAStream() {
    let ty = make_type(BlobType);
    let encrypted = write(&ty, Value::Resource(as_stream(b"the file bytes")));

    let Value::Resource(stream) = read(&ty, &encrypted) else {
        panic!("a stream expected");
    };
    assert_eq!(
        Some(PhpString::from("the file bytes")),
        stream_get_contents(&stream, None, -1).unwrap()
    );
}

#[test]
fn testMalformedColumnIsRejected() {
    assert_not_convertible(&make_type(StringType), &Value::string(&b"\x01\xff\xff"[..]));
}

#[test]
fn testGetBindingTypeIsBinary() {
    assert_eq!(
        ParameterType::Binary,
        make_type(StringType).get_binding_type()
    );
}

fn declaration(column: &PhpArray, platform: &dyn AbstractPlatform) -> String {
    make_type(StringType)
        .get_sql_declaration(column, platform)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testGetSqlDeclarationIsBinary() {
    let sql = declaration(&PhpArray::new(), &SQLitePlatform::new());

    assert!(sql.to_lowercase().contains("blob"), "{sql}");
}

#[test]
fn testTheColumnIsUnboundedWhateverLengthTheMappingDeclares() {
    let column = php_array!["length" => 180_i64];

    assert_eq!("LONGBLOB", declaration(&column, &MySQLPlatform::new()));
    assert_eq!("BYTEA", declaration(&column, &PostgreSQLPlatform::new()));
    assert_eq!("BLOB", declaration(&column, &SQLitePlatform::new()));
}

/// The class of `routingOnKeyId()`.
#[derive(Debug)]
struct RoutingOnKeyId {
    target: Crypter,
    legacy: Crypter,
}

impl EnvelopeEncrypterInterface for RoutingOnKeyId {
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        self.target.encrypt(key, plaintext, aad)
    }
}

impl EnvelopeDecrypterInterface for RoutingOnKeyId {
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        if envelope.key_id == Some(PhpString::from("app")) {
            self.legacy.decrypt(envelope, aad)
        } else {
            self.target.decrypt(envelope, aad)
        }
    }
}

impl EnvelopeCrypter for RoutingOnKeyId {
    fn class(&self) -> &'static str {
        "RoutingOnKeyId"
    }
}

/// The class of `appendingToTheAad()`.
#[derive(Debug)]
struct AppendingToTheAad {
    inner: Crypter,
    own: &'static [u8],
    seen: Mutex<Vec<Vec<u8>>>,
}

impl AppendingToTheAad {
    fn new(inner: &Crypter, own: &'static str) -> Self {
        Self {
            inner: Arc::clone(inner),
            own: own.as_bytes(),
            seen: Mutex::default(),
        }
    }

    fn wrap(inner: &Crypter, own: &'static str) -> Crypter {
        Arc::new(Self::new(inner, own))
    }

    fn append(&self, aad: &[u8]) -> Vec<u8> {
        let aad = [aad, self.own].concat();
        self.seen.lock().unwrap().push(aad.clone());
        aad
    }
}

impl EnvelopeEncrypterInterface for AppendingToTheAad {
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        self.inner.encrypt(key, plaintext, &self.append(aad))
    }
}

impl EnvelopeDecrypterInterface for AppendingToTheAad {
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        self.inner.decrypt(envelope, &self.append(aad))
    }
}

impl EnvelopeCrypter for AppendingToTheAad {
    fn class(&self) -> &'static str {
        "AppendingToTheAad"
    }
}
