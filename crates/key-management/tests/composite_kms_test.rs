//! `CompositeKms`.
//!
//! Upstream: symfony/key-management Tests/CompositeKmsTest.php

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_key_management::command::RewrapDataKeysCommand;
use php2rs_rustfony_key_management::container::{KmsContainerInterface, KmsLocator};
use php2rs_rustfony_key_management::data_collector::KeyManagementDataCollector;
use php2rs_rustfony_key_management::debug::TraceableKms;
use php2rs_rustfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, LOGIC, Result, logic,
};
use php2rs_rustfony_key_management::test::{InMemoryKms, SwitchableKms};
use php2rs_rustfony_key_management::{
    Ciphertext, CompositeKms, DataKey, DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface,
    EncrypterInterface, Envelope, EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
    EnvelopeEncrypterInterface as _, KmsInterface, StoredEnvelopeEncrypter,
};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;

use crate::command::run;
use crate::fixtures::{
    EncryptOnlyKms, ReplaceableKms, TwoOperationsKms, composite, composite_with, in_memory,
    locator, member_map, open_ssl, store,
};
use crate::support::{assert_throws, assert_throws_message, foreign, plaintext};

fn named(name: &str) -> Arc<InMemoryKms> {
    Arc::new(InMemoryKms::named(name))
}

fn switchable(name: &str) -> Arc<SwitchableKms> {
    let failure = foreign("RuntimeException", &format!("{name} is down."));
    Arc::new(SwitchableKms::failing_with(named(name), failure))
}

/// Three members, and the calls that each one gets.
struct Clouds {
    aws: Arc<SwitchableKms>,
    azure: Arc<SwitchableKms>,
    gcp: Arc<SwitchableKms>,
}

impl Clouds {
    fn new() -> Self {
        Self {
            aws: switchable("aws"),
            azure: switchable("azure"),
            gcp: switchable("gcp"),
        }
    }

    fn members(&self) -> [(&'static str, Arc<dyn KmsInterface>); 3] {
        [
            ("aws", self.aws.clone()),
            ("azure", self.azure.clone()),
            ("gcp", self.gcp.clone()),
        ]
    }

    fn kms(&self) -> CompositeKms {
        composite(
            self.members(),
            &[
                ("aws", None),
                ("azure", Some("backup")),
                ("gcp", Some("projects/p/keys/backup")),
            ],
        )
    }
}

#[track_caller]
fn assert_calls(expected: &[(&'static str, u64)], kms: &SwitchableKms) {
    assert_eq!(BTreeMap::from_iter(expected.iter().copied()), kms.calls());
}

#[track_caller]
fn assert_decrypts(plaintext: &str, kms: &CompositeKms, ciphertext: &Ciphertext) {
    let decrypted = kms.decrypt(ciphertext, b"").unwrap();
    assert_eq!(plaintext.as_bytes(), &decrypted[..]);
}

fn encrypt(kms: &CompositeKms, plaintext: &str) -> Ciphertext {
    kms.encrypt(b"app", plaintext.as_bytes(), b"").unwrap()
}

/// `$kms->unwrapDataKey($wrapped, $aad)->use(…)`.
fn unwrapped(kms: &CompositeKms, wrapped: &Ciphertext, aad: &[u8]) -> Vec<u8> {
    plaintext(&kms.unwrap_data_key(wrapped, aad).unwrap()).unwrap()
}

#[test]
fn testACiphertextRoundTrips() {
    let kms = Clouds::new().kms();
    let ciphertext = kms.encrypt(b"app", b"secret", b"aad").unwrap();
    assert_eq!(b"app", ciphertext.key_id.as_bytes());
    assert_eq!(b"secret", &kms.decrypt(&ciphertext, b"aad").unwrap()[..]);
}

#[test]
fn testEveryMemberWrapsAndTheFirstOneIsAskedToRead() {
    let clouds = Clouds::new();
    let kms = clouds.kms();
    kms.decrypt(&encrypt(&kms, "secret"), b"").unwrap();
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &clouds.aws);
    assert_calls(&[("encrypt", 1)], &clouds.azure);
    assert_calls(&[("encrypt", 1)], &clouds.gcp);
}

#[test]
fn testACiphertextFallsBackPastUnavailableMembers() {
    let clouds = Clouds::new();
    let kms = clouds.kms();
    let ciphertext = encrypt(&kms, "secret");
    clouds.aws.set_down(true);
    clouds.azure.set_down(true);
    assert_decrypts("secret", &kms, &ciphertext);
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &clouds.azure);
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &clouds.gcp);
}

#[test]
fn testACiphertextIsReadWithoutTheMemberThatWroteItFirst() {
    let clouds = Clouds::new();
    let ciphertext = encrypt(&clouds.kms(), "secret");
    let survivor = composite(
        [("azure", clouds.azure), ("vault", named("vault"))],
        &[("azure", None), ("vault", None)],
    );
    assert_decrypts("secret", &survivor, &ciphertext);
}

#[test]
fn testEachWrappingIsCompleteOnItsOwn() {
    let clouds = Clouds::new();
    let ciphertext = encrypt(&clouds.kms(), "secret");
    for (name, member) in clouds.members() {
        let alone = composite(
            [(name, member), ("vault", named("vault"))],
            &[(name, None), ("vault", None)],
        );
        assert_decrypts("secret", &alone, &ciphertext);
    }
}

/// Keeps what it is given.
#[derive(Default)]
struct Records(Mutex<Vec<(LogLevel, String, Context)>>);

impl LoggerInterface for Records {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let mut records = self.0.lock().unwrap();
        records.push((level, message.to_owned(), context));
    }
}

impl Records {
    /// The only record: the message and the context as text.
    fn warning(&self) -> (String, Vec<(String, String)>) {
        let mut records = self.0.lock().unwrap();
        assert_eq!(1, records.len());
        let (level, message, context) = records.remove(0);
        assert_eq!(LogLevel::Warning, level);
        let text = |value: ContextValue| match value {
            ContextValue::String(text) => text,
            ContextValue::Exception(e) => e.to_string(),
            ContextValue::Value(value) => value.to_php_string().unwrap().to_string_lossy().into(),
        };
        let context = context
            .into_iter()
            .map(|(key, value)| (key, text(value)))
            .collect();
        (message, context)
    }
}

#[test]
fn testAMemberPassedOverIsLogged() {
    let clouds = Clouds::new();
    let logger = Arc::new(Records::default());
    let kms = CompositeKms::new(
        locator([("aws", clouds.aws.clone()), ("azure", clouds.azure.clone())]),
        &member_map(&[("aws", None), ("azure", Some("backup"))]),
        &PhpArray::new(),
        Some(logger.clone()),
    )
    .unwrap();
    let ciphertext = encrypt(&kms, "secret");
    clouds.aws.set_down(true);
    kms.decrypt(&ciphertext, b"").unwrap();

    let (message, context) = logger.warning();
    assert_eq!(
        "The KMS client \"{client}\" failed to read a wrapping, the next member is asked.",
        message
    );
    assert_eq!(("client".to_owned(), "aws".to_owned()), context[0]);
    assert_eq!("exception", context[1].0);
    assert!(context[1].1.contains("aws is down."), "{context:?}");
}

#[test]
fn testTheFirstFailureIsReportedWhenNoMemberAnswers() {
    let clouds = Clouds::new();
    let kms = clouds.kms();
    let ciphertext = encrypt(&kms, "secret");
    for member in [&clouds.aws, &clouds.azure, &clouds.gcp] {
        member.set_down(true);
    }
    let error = kms.decrypt(&ciphertext, b"").unwrap_err();
    assert_eq!("RuntimeException", error.class);
    assert_eq!(b"aws is down.", error.message.as_bytes());
}

#[test]
fn testACiphertextWithoutAConfiguredMemberFailsDecryption() {
    let ciphertext = encrypt(&Clouds::new().kms(), "secret");
    let stranger = composite(
        [("vault", named("vault")), ("local", named("local"))],
        &[("vault", None), ("local", None)],
    );
    assert_throws_message(
        DECRYPTION_FAILED,
        "Decryption failed.",
        stranger.decrypt(&ciphertext, b""),
    );
}

const ROGUE: &str = "evil\n\x1B[31mINJECT";

/// A frame that only a member with the name [`ROGUE`] wrapped.
fn rogue_frame() -> Ciphertext {
    let writer = composite([(ROGUE, named("rogue"))], &[(ROGUE, None)]);
    encrypt(&writer, "secret")
}

#[test]
fn testAFrameWithoutAConfiguredMemberIsLoggedWithoutItsNames() {
    let logger = Arc::new(Records::default());
    let reader = CompositeKms::new(
        locator([("new", named("new")), ("old", named("old"))]),
        &member_map(&[("new", None)]),
        &php_array!["old"],
        Some(logger.clone()),
    )
    .unwrap();
    assert_throws(DECRYPTION_FAILED, reader.decrypt(&rogue_frame(), b""));
    assert_eq!(
        (
            "A ciphertext carries no wrapping from a member of the composite client, which reads through \"{members}\".".to_owned(),
            vec![("members".to_owned(), "new\", \"old".to_owned())]
        ),
        logger.warning()
    );
}

#[test]
fn testAnUnregisteredConfiguredMemberIsReportedWhenAskedToRead() {
    let writer = composite(
        [("aws", switchable("aws")), ("rogue", named("rogue"))],
        &[("aws", None), ("rogue", None)],
    );
    let reader = composite([], &[("aws", None)]);
    assert_throws_message(
        LOGIC,
        "None of the KMS clients that wrapped the ciphertext (\"aws\") is registered on the composite client.",
        reader.decrypt(&encrypt(&writer, "secret"), b""),
    );
}

#[track_caller]
fn assert_decryption_failed<T>(result: Result<T>) {
    let error = assert_throws(DECRYPTION_FAILED, result);
    assert_eq!(b"Decryption failed.", error.message.as_bytes());
}

#[test]
fn testAFrameNameDoesNotAppearInTheDecryptionError() {
    let reader = composite([("good", named("good"))], &[("good", None)]);
    assert_decryption_failed(reader.decrypt(&rogue_frame(), b""));
}

/// A client that is registered but not a member, its composite client and
/// one of which it is not a member.
fn rogue_clients() -> (Arc<SwitchableKms>, CompositeKms, CompositeKms) {
    let rogue = switchable("rogue");
    let writer = composite([("rogue", rogue.clone())], &[("rogue", None)]);
    let reader = composite(
        [("good", named("good")), ("rogue", rogue.clone())],
        &[("good", None)],
    );
    (rogue, writer, reader)
}

#[test]
fn testAFrameCannotSelectARegisteredClientOutsideTheMembers() {
    let (rogue, writer, reader) = rogue_clients();
    let ciphertext = encrypt(&writer, "chosen plaintext");
    assert_decryption_failed(reader.decrypt(&ciphertext, b""));
    assert_calls(&[("encrypt", 1)], &rogue);
}

#[test]
fn testARetiredMemberReadsOldFramesWithoutWrappingNewOnes() {
    let (old, new) = (switchable("old"), switchable("new"));
    let original = composite([("old", old.clone())], &[("old", None)]);
    let ciphertext = encrypt(&original, "before the rename");
    let data_key = original.generate_data_key(b"app", 32, b"").unwrap();
    let key = plaintext(&data_key).unwrap();
    let renamed = composite_with(
        [("old", old.clone()), ("new", new.clone())],
        &[("new", None)],
        &["old"],
    );
    assert_decrypts("before the rename", &renamed, &ciphertext);
    assert_eq!(key, unwrapped(&renamed, &data_key.wrapped, b""));
    let alone = old.encrypt(b"app", b"before the composite", b"").unwrap();
    assert_decrypts("before the composite", &renamed, &alone);
    let after = encrypt(&renamed, "after the rename");
    assert_decrypts("after the rename", &renamed, &after);
    assert_calls(
        &[
            ("encrypt", 2),
            ("generateDataKey", 1),
            ("decrypt", 2),
            ("unwrapDataKey", 1),
        ],
        &old,
    );
    assert_calls(&[("decrypt", 2), ("encrypt", 1)], &new);
}

/// `new CompositeKms()` without clients.
fn configured(members: &[(&str, Option<&str>)], retired: &PhpArray) -> Result<CompositeKms> {
    CompositeKms::new(locator([]), &member_map(members), retired, None)
}

#[test]
fn testARetiredMemberCannotAlsoBeActive() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The KMS client \"old\" cannot be both an active and a retired member.",
        configured(&[("old", None)], &php_array!["old"]),
    );
}

#[test]
fn testARetiredMemberCannotBeListedTwice() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The retired KMS client \"old\" is listed more than once.",
        configured(&[("new", None)], &php_array!["old", "old"]),
    );
}

#[rstest]
#[case::map(php_array!["old" => "old"])]
#[case::non_string(php_array![1])]
#[case::empty(php_array![""])]
#[case::too_long(php_array!["x".repeat(256)])]
fn testRetiredMembersMustBeAListOfValidNames(#[case] retired: PhpArray) {
    assert_throws(INVALID_ARGUMENT, configured(&[("new", None)], &retired));
}

#[test]
fn testAnUnconfiguredClientIsNotAskedWhenAConfiguredMemberFails() {
    let good = Arc::new(SwitchableKms::new(named("good")));
    let rogue = switchable("rogue");
    let writer = composite(
        [("good", good.clone()), ("rogue", rogue.clone())],
        &[("good", None), ("rogue", None)],
    );
    let ciphertext = encrypt(&writer, "chosen plaintext");
    let reader = composite(
        [("good", good.clone()), ("rogue", rogue.clone())],
        &[("good", None)],
    );
    good.set_down(true);
    let error = reader.decrypt(&ciphertext, b"").unwrap_err();
    assert_eq!(b"The backend is down.", error.message.as_bytes());
    assert_calls(&[("encrypt", 1)], &rogue);
}

#[test]
fn testADataKeyCannotBeUnwrappedThroughAnUnconfiguredClient() {
    let (rogue, writer, reader) = rogue_clients();
    let wrapped = writer.generate_data_key(b"app", 32, b"").unwrap().wrapped;
    assert_decryption_failed(reader.unwrap_data_key(&wrapped, b""));
    assert_calls(&[("generateDataKey", 1)], &rogue);
}

const NESTED: &str = "A composite KMS client cannot be a member of another composite client.";

#[test]
fn testADirectCompositeMemberIsRejectedOnRead() {
    let nested = Arc::new(composite([("good", named("good"))], &[("good", None)]));
    let writer = composite([("nested", named("nested"))], &[("nested", None)]);
    let reader = composite([("nested", nested)], &[("nested", None)]);
    assert_throws_message(
        LOGIC,
        NESTED,
        reader.decrypt(&encrypt(&writer, "secret"), b""),
    );
}

/// What `self` is in the container of a composite client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decorator {
    Direct,
    Traceable,
    Real,
}

/// A container that gives a composite client itself.
#[derive(Debug)]
struct SelfContainer {
    this: OnceLock<Arc<CompositeKms>>,
    decorator: Mutex<Decorator>,
    reads: AtomicU32,
}

impl KmsContainerInterface for SelfContainer {
    fn has(&self, id: &[u8]) -> bool {
        id == b"self"
    }

    fn get(&self, _id: &[u8]) -> Result<Arc<dyn KmsInterface>> {
        if self.reads.fetch_add(1, Ordering::Relaxed) > 0 {
            return Err(foreign("RuntimeException", "Recursive read."));
        }
        let this = self.this.get().unwrap().clone();
        let decorator = *self.decorator.lock().unwrap();
        Ok(match decorator {
            Decorator::Direct => this,
            Decorator::Traceable => {
                let collector = KeyManagementDataCollector::new(Vec::new());
                Arc::new(TraceableKms::wrap(this, &collector, "self"))
            }
            Decorator::Real => named("self"),
        })
    }
}

#[rstest]
#[case::direct(Decorator::Direct)]
#[case::traceable(Decorator::Traceable)]
fn testASelfMemberIsRejectedOnReadWhenDirectOrTraceable(#[case] decorator: Decorator) {
    let clients = Arc::new(SelfContainer {
        this: OnceLock::new(),
        decorator: Mutex::new(decorator),
        reads: AtomicU32::new(0),
    });
    let members = member_map(&[("self", None)]);
    let kms = CompositeKms::new(clients.clone(), &members, &PhpArray::new(), None).unwrap();
    let kms = clients.this.get_or_init(|| Arc::new(kms));
    let writer = composite([("self", named("self"))], &[("self", None)]);
    let ciphertext = encrypt(&writer, "secret");
    assert_throws_message(LOGIC, NESTED, kms.decrypt(&ciphertext, b""));
    assert_eq!(1, clients.reads.load(Ordering::Relaxed));
    // a refused member does not block a later read
    *clients.decorator.lock().unwrap() = Decorator::Real;
    clients.reads.store(0, Ordering::Relaxed);
    assert_decrypts("secret", kms, &ciphertext);
}

type Hook = Box<dyn FnOnce() + Send>;

/// Calls a hook before the next `decrypt()`.
struct HookedKms {
    inner: Arc<InMemoryKms>,
    on_decrypt: Mutex<Option<Hook>>,
}

impl std::fmt::Debug for HookedKms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HookedKms")
    }
}

impl EncrypterInterface for HookedKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.inner.encrypt(key_id, plaintext, aad)
    }
}

impl DecrypterInterface for HookedKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let hook = self.on_decrypt.lock().unwrap().take();
        if let Some(hook) = hook {
            hook();
        }
        self.inner.decrypt(ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for HookedKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.inner.generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.inner.wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.inner.unwrap_data_key(wrapped, aad)
    }
}

impl KmsInterface for HookedKms {
    fn class(&self) -> &'static str {
        "HookedKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

#[test]
fn testAnIndependentReadCanRunDuringAMemberCall() {
    let member = Arc::new(HookedKms {
        inner: named("member"),
        on_decrypt: Mutex::default(),
    });
    let kms = Arc::new(composite([("member", member.clone())], &[("member", None)]));
    let first = encrypt(&kms, "first");
    let second = encrypt(&kms, "second");
    let independent = Arc::new(OnceLock::new());
    let (reader, result) = (kms.clone(), independent.clone());
    *member.on_decrypt.lock().unwrap() = Some(Box::new(move || {
        result.get_or_init(|| reader.decrypt(&second, b"").unwrap());
    }));
    assert_decrypts("first", &kms, &first);
    assert_eq!(Some(&b"second".to_vec()), independent.get());
}

#[test]
fn testAMemberThatCannotWrapFailsTheWrite() {
    let clouds = Clouds::new();
    clouds.gcp.set_down(true);
    let error = clouds.kms().encrypt(b"app", b"secret", b"").unwrap_err();
    assert_eq!("RuntimeException", error.class);
    assert_eq!(b"gcp is down.", error.message.as_bytes());
}

#[test]
fn testTheAadBindsEveryWrapping() {
    let kms = Clouds::new().kms();
    let ciphertext = kms.encrypt(b"app", b"secret", b"aad").unwrap();
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b"other"));
}

#[test]
fn testADataKeyIsWrappedByEveryMemberAndUnwrappedByAny() {
    let clouds = Clouds::new();
    let data_key = clouds.kms().generate_data_key(b"app", 32, b"aad").unwrap();
    let key = plaintext(&data_key).unwrap();
    assert_eq!(32, key.len());
    assert_eq!(b"app", data_key.wrapped.key_id.as_bytes());
    assert_calls(&[("generateDataKey", 1)], &clouds.aws);
    assert_calls(&[("encrypt", 1)], &clouds.azure);
    for (name, member) in clouds.members() {
        let alone = composite(
            [(name, member), ("vault", named("vault"))],
            &[(name, None), ("vault", None)],
        );
        assert_eq!(key, unwrapped(&alone, &data_key.wrapped, b"aad"), "{name}");
    }
}

#[test]
fn testADataKeyIsUnwrappedThroughTheNextMemberWhenTheFirstIsDown() {
    let clouds = Clouds::new();
    let kms = clouds.kms();
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    let key = plaintext(&data_key).unwrap();
    clouds.aws.set_down(true);
    assert_eq!(key, unwrapped(&kms, &data_key.wrapped, b""));
    assert_calls(&[("generateDataKey", 1), ("unwrapDataKey", 1)], &clouds.aws);
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &clouds.azure);
    assert_calls(&[("encrypt", 1)], &clouds.gcp);
}

/// PHP also looks at the data key that the first member made: here the
/// composite client owns it, so nobody else can.
#[test]
fn testTheMintedDataKeyIsConsumed() {
    let clouds = Clouds::new();
    let data_key = clouds.kms().generate_data_key(b"app", 32, b"").unwrap();
    assert!(!data_key.is_consumed());
    assert_eq!(32, plaintext(&data_key).unwrap().len());
}

#[test]
fn testAMemberThatCannotReadBackIsRefused() {
    let kms = composite(
        [
            ("aws", switchable("aws")),
            ("azure", Arc::new(EncryptOnlyKms)),
        ],
        &[("aws", None), ("azure", Some("backup"))],
    );
    assert_throws_message(
        LOGIC,
        "The KMS client \"azure\" cannot be a member of a composite client",
        kms.encrypt(b"app", b"secret", b""),
    );
}

#[test]
fn testAnUnregisteredMemberIsReportedWhenAskedToWrap() {
    let kms = composite(
        [("aws", switchable("aws"))],
        &[("aws", None), ("azure", Some("backup"))],
    );
    assert_throws_message(
        LOGIC,
        "No KMS client named \"azure\" is registered on the composite client.",
        kms.encrypt(b"app", b"secret", b""),
    );
}

#[test]
fn testAtLeastOneMemberIsRequired() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "A composite KMS client needs at least one member.",
        configured(&[], &PhpArray::new()),
    );
}

#[test]
fn testAProviderLostForGoodLeavesTheSurvivorWorkingAlone() {
    let clouds = Clouds::new();
    let [aws, azure, gcp] = clouds.members();
    let pair = composite([aws, azure.clone()], &[("aws", None), ("azure", None)]);
    let written = encrypt(&pair, "written while both were alive");
    let degraded = composite([azure.clone()], &[("azure", None)]);
    let meanwhile = encrypt(&degraded, "written while degraded");
    let restored = composite([azure, gcp], &[("azure", None), ("gcp", None)]);
    for kms in [degraded, restored] {
        assert_decrypts("written while both were alive", &kms, &written);
        assert_decrypts("written while degraded", &kms, &meanwhile);
    }
}

#[test]
fn testAPlainMemberDoesNotReadAFrame() {
    let clouds = Clouds::new();
    let ciphertext = encrypt(&clouds.kms(), "secret");
    assert_throws(DECRYPTION_FAILED, clouds.aws.decrypt(&ciphertext, b""));
}

#[test]
fn testAMemberWithoutAMasterKeyUsesTheOneEachCallNames() {
    let clouds = Clouds::new();
    let [aws, azure, gcp] = clouds.members();
    let kms = composite([aws, azure.clone()], &[("aws", None), ("azure", None)]);
    let first = encrypt(&kms, "secret");
    let second = kms.encrypt(b"other", b"another secret", b"").unwrap();
    let survivor = composite([azure, gcp], &[("azure", None), ("gcp", None)]);
    assert_decrypts("secret", &survivor, &first);
    assert_decrypts("another secret", &survivor, &second);
    assert_eq!(
        ["app", "other"].map(PhpString::from)[..],
        clouds.azure.key_ids()
    );
}

#[test]
fn testAMemberNameHasToFitInTheCiphertext() {
    let long = "a".repeat(256);
    assert_throws_message(
        INVALID_ARGUMENT,
        "is 256 bytes long",
        configured(&[("aws", None), (&long, Some("backup"))], &PhpArray::new()),
    );
}

#[test]
fn testAMasterKeyIdHasToFitInTheCiphertext() {
    let clouds = Clouds::new();
    let long = "k".repeat(0x10000);
    let kms = composite(clouds.members(), &[("aws", None), ("azure", Some(&long))]);
    assert_throws_message(
        INVALID_ARGUMENT,
        "The master key id of the KMS client \"azure\" is too long",
        kms.encrypt(b"app", b"secret", b""),
    );
}

#[rstest]
#[case::empty(b"")]
#[case::unknown_version(b"\x02\x01")]
#[case::no_wrapping(b"\x01\x00")]
#[case::truncated_name(b"\x01\x01\x03aw")]
#[case::empty_name(b"\x01\x01\x00\x00\x03app\x00\x00\x00\x01x")]
#[case::truncated_blob(b"\x01\x01\x03aws\x00\x03app\x00\x00\x00\x10x")]
#[case::trailing_bytes(b"\x01\x01\x03aws\x00\x03app\x00\x00\x00\x01x!")]
fn testMalformedBlobsAreUnreadable(#[case] blob: &[u8]) {
    let ciphertext = Ciphertext::new(blob, "app");
    assert_throws(
        DECRYPTION_FAILED,
        Clouds::new().kms().decrypt(&ciphertext, b""),
    );
}

#[test]
fn testAnEnvelopeWrittenThroughTheCompositeClientIsReadWithoutItsFirstMember() {
    let azure = open_ssl("backup");
    let encrypter = EnvelopeEncrypter::new(Arc::new(composite(
        [("aws", open_ssl("app")), ("azure", azure.clone())],
        &[("aws", None), ("azure", Some("backup"))],
    )));
    let survivor = EnvelopeEncrypter::new(Arc::new(composite(
        [("azure", azure), ("vault", open_ssl("backup"))],
        &[("azure", None), ("vault", None)],
    )));
    let bytes = encrypter
        .encrypt(b"app", b"a payload of any size", b"aad")
        .unwrap()
        .to_bytes();
    let envelope = Envelope::from_bytes(bytes.as_bytes()).unwrap();
    let decrypted = survivor.decrypt(&envelope, b"aad").unwrap();
    assert_eq!(b"a payload of any size", &decrypted[..]);
}

#[test]
fn testNoEnvelopeIsWrittenWhileAMemberIsDown() {
    let clouds = Clouds::new();
    let encrypter = EnvelopeEncrypter::new(Arc::new(clouds.kms()));
    clouds.azure.set_down(true);
    let error = encrypter.encrypt(b"app", b"a payload", b"").unwrap_err();
    assert_eq!(b"azure is down.", error.message.as_bytes());
    assert_calls(&[("generateDataKey", 1)], &clouds.aws);
    assert_calls(&[], &clouds.gcp);
}

/// Rewraps all rows of a store under the same client.
#[track_caller]
fn rewrap(
    store: &Arc<php2rs_rustfony_key_management::test::InMemoryDataKeyStore>,
    clients: Arc<KmsLocator>,
    client: &str,
    key_id: &str,
) {
    let command = RewrapDataKeysCommand::command(Some(store.clone()), Some(clients), None, None);
    let input = php_array!["--from" => client, "--to" => client, "--key-id" => key_id];
    let result = run(command.unwrap(), input);
    assert_eq!(0, result.status, "{}", result.display);
    store.forget();
}

#[test]
fn testAStoreIsRewrappedUnderAReplacementMemberThroughTheCommand() {
    let [aws, azure, gcp] = ["app", "backup", "backup"].map(open_ssl);
    let redundant = ReplaceableKms::new(composite(
        [("aws", aws), ("azure", azure.clone())],
        &[("aws", None), ("azure", Some("backup"))],
    ));
    let store = Arc::new(store([("redundant", redundant.clone())], "redundant"));
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let envelope = encrypter
        .encrypt(b"user.email", b"survives the loss of aws", b"")
        .unwrap();
    store.forget();

    redundant.replace(composite(
        [("azure", azure), ("gcp", gcp.clone())],
        &[("azure", None), ("gcp", Some("backup"))],
    ));
    let clients = locator([("redundant", redundant.clone())]);
    rewrap(&store, clients, "redundant", "backup");

    redundant.replace(composite(
        [("gcp", gcp), ("vault", named("vault"))],
        &[("gcp", None), ("vault", None)],
    ));
    let decrypted = encrypter.decrypt(&envelope, b"").unwrap();
    assert_eq!(b"survives the loss of aws", &decrypted[..]);
}

#[test]
fn testAStoredKeyCanBeMigratedAwayFromARetiredMember() {
    let (old, new) = (named("old"), named("new"));
    let main = ReplaceableKms::new(composite([("old", old.clone())], &[("old", None)]));
    let store = Arc::new(store([("main", main.clone())], "main"));
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let envelope = encrypter
        .encrypt(b"user.email", b"before the rename", b"")
        .unwrap();
    store.forget();

    main.replace(composite_with(
        [("old", old), ("new", new.clone())],
        &[("new", None)],
        &["old"],
    ));
    rewrap(&store, locator([("main", main.clone())]), "main", "app");

    main.replace(composite([("new", new)], &[("new", None)]));
    let decrypted = encrypter.decrypt(&envelope, b"").unwrap();
    assert_eq!(b"before the rename", &decrypted[..]);
}

#[test]
fn testACiphertextAMemberWroteOnItsOwnIsRead() {
    let clouds = Clouds::new();
    let ciphertext = clouds
        .azure
        .encrypt(b"backup", b"written before the switch", b"aad")
        .unwrap();
    let data_key = clouds
        .azure
        .generate_data_key(b"backup", 32, b"aad")
        .unwrap();
    let key = plaintext(&data_key).unwrap();
    let kms = clouds.kms();
    assert_eq!(
        b"written before the switch",
        &kms.decrypt(&ciphertext, b"aad").unwrap()[..]
    );
    assert_eq!(key, unwrapped(&kms, &data_key.wrapped, b"aad"));
    assert_calls(
        &[
            ("encrypt", 1),
            ("generateDataKey", 1),
            ("decrypt", 1),
            ("unwrapDataKey", 1),
        ],
        &clouds.azure,
    );
    assert_calls(&[("decrypt", 1), ("unwrapDataKey", 1)], &clouds.aws);
    assert_calls(&[], &clouds.gcp);
}

/// Two members that wrap and encrypt with different operations.
fn two_operations() -> ([Arc<SwitchableKms>; 2], CompositeKms) {
    let members = ["aws", "azure"]
        .map(|name| Arc::new(SwitchableKms::new(Arc::new(TwoOperationsKms(named(name))))));
    let [aws, azure] = members.clone();
    let kms = composite(
        [("aws", aws), ("azure", azure)],
        &[("aws", None), ("azure", Some("backup"))],
    );
    (members, kms)
}

#[test]
fn testAWrappingIsReadBackByTheOperationThatWroteIt() {
    let ([aws, azure], kms) = two_operations();
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    let key = plaintext(&data_key).unwrap();
    assert_eq!(key, unwrapped(&kms, &data_key.wrapped, b""));
    assert_calls(&[("generateDataKey", 1), ("unwrapDataKey", 1)], &aws);
    aws.set_down(true);
    assert_eq!(key, unwrapped(&kms, &data_key.wrapped, b""));
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &azure);
}

#[test]
fn testAWrappedDataKeyIsReadBackByTheOperationThatWroteIt() {
    let ([aws, azure], kms) = two_operations();
    let wrapped = kms.wrap_data_key(b"app", b"a data key", b"aad").unwrap();
    assert_eq!(b"app", wrapped.key_id.as_bytes());
    assert_eq!(b"a data key", &unwrapped(&kms, &wrapped, b"aad")[..]);
    assert_calls(&[("wrapDataKey", 1), ("unwrapDataKey", 1)], &aws);
    aws.set_down(true);
    assert_eq!(b"a data key", &unwrapped(&kms, &wrapped, b"aad")[..]);
    assert_calls(&[("encrypt", 1), ("decrypt", 1)], &azure);
    assert_eq!(vec![PhpString::from("app")], aws.key_ids());
    assert_eq!(vec![PhpString::from("backup")], azure.key_ids());
}

#[test]
fn testTheDataKeyReadThroughAnyMemberRefersToTheCompositeCiphertext() {
    let clouds = Clouds::new();
    let kms = clouds.kms();
    let wrapped = kms.generate_data_key(b"app", 32, b"").unwrap().wrapped;
    assert_eq!(wrapped, kms.unwrap_data_key(&wrapped, b"").unwrap().wrapped);
    clouds.aws.set_down(true);
    assert_eq!(wrapped, kms.unwrap_data_key(&wrapped, b"").unwrap().wrapped);
}

#[test]
fn testMemberExceptionsArePassedOver() {
    for failure in [
        foreign("DomainException", "down."),
        foreign("Exception", "down."),
        foreign("InvalidArgumentException", "down."),
        logic("down."),
    ] {
        let first = Arc::new(SwitchableKms::failing_with(in_memory(), failure));
        let kms = composite(
            [("aws", first.clone()), ("azure", in_memory())],
            &[("aws", None), ("azure", None)],
        );
        let ciphertext = encrypt(&kms, "secret");
        first.set_down(true);
        assert_decrypts("secret", &kms, &ciphertext);
    }
}

#[test]
fn testTheNumberOfMembersHasToFitInTheCiphertext() {
    let members = PhpArray::from_iter((0..=0xff).map(|i| (format!("m{i}"), Value::Null)));
    assert_throws_message(
        INVALID_ARGUMENT,
        "A composite KMS client has at most 255 members, 256 given.",
        CompositeKms::new(locator([]), &members, &PhpArray::new(), None),
    );
}
