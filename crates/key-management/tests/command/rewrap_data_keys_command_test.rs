//! `key-management:rewrap-data-keys`.
//!
//! Upstream: symfony/key-management Tests/Command/RewrapDataKeysCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, php_array};
use php2rs_rustfony_key_management::command::RewrapDataKeysCommand;
use php2rs_rustfony_key_management::container::KmsLocator;
use php2rs_rustfony_key_management::exception::{Result, runtime};
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::test::{
    InMemoryDataKeyStore, InMemoryDataKeyStoreOptions, InMemoryKms,
};
use php2rs_rustfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DataKeyKms, DataKeyStoreInterface as _,
    DecrypterInterface, EncrypterInterface, EnvelopeDecrypterInterface as _,
    EnvelopeEncrypterInterface as _, KmsInterface, RewrappableDataKeyStoreInterface, StoredDataKey,
    StoredEnvelopeEncrypter,
};
use symfony_console::command::command::{Command, FAILURE, INVALID, SUCCESS};
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::ExecuteOptions;

use super::{Run, run, run_with};
use crate::fixtures::{
    EncryptOnlyKms, TwoOperationsKms, first_row, locator, open_ssl, row_of, store, store_options,
};
use crate::support::{key_of, random};

const EMAIL: &[u8] = b"user.email";

/// Two clients and the options of a store that writes with the first one.
struct Clients {
    aws: Arc<OpenSslKms>,
    azure: Arc<OpenSslKms>,
}

impl Clients {
    fn new() -> Self {
        Self {
            aws: open_ssl("app"),
            azure: open_ssl("app"),
        }
    }

    fn options(&self) -> InMemoryDataKeyStoreOptions {
        let clients = [
            (
                "aws",
                self.aws.clone() as Arc<dyn DataKeyGeneratorInterface>,
            ),
            ("azure", self.azure.clone()),
        ];
        store_options(clients, "aws")
    }

    fn store(&self) -> Arc<InMemoryDataKeyStore> {
        Arc::new(InMemoryDataKeyStore::new(self.options()).unwrap())
    }

    /// A store that binds a context to each wrapping.
    fn binding_store(&self) -> Arc<InMemoryDataKeyStore> {
        let store = InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions {
            bind_wrapping_context: true,
            ..self.options()
        });
        Arc::new(store.unwrap())
    }

    /// A store with the secret `secret`.
    fn signing_store(&self) -> Arc<InMemoryDataKeyStore> {
        let store = InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions {
            secrets: Some(vec!["secret".into()]),
            ..self.options()
        });
        Arc::new(store.unwrap())
    }

    fn locator(&self) -> Arc<KmsLocator> {
        locator([("aws", self.aws.clone()), ("azure", self.azure.clone())])
    }

    fn command(&self, store: &Arc<InMemoryDataKeyStore>) -> Command {
        command(store, self.locator())
    }
}

fn command(store: &Arc<InMemoryDataKeyStore>, clients: Arc<KmsLocator>) -> Command {
    RewrapDataKeysCommand::command(Some(store.clone()), Some(clients), None, None).unwrap()
}

/// `['--from' => 'aws', '--to' => 'azure', '--key-id' => 'app']`.
fn aws_to_azure() -> PhpArray {
    php_array!["--from" => "aws", "--to" => "azure", "--key-id" => "app"]
}

/// `['--to' => $client, '--key-id' => 'app']`.
fn to(client: &str) -> PhpArray {
    php_array!["--to" => client, "--key-id" => "app"]
}

/// `['--to' => $client, '--key-id' => 'app', $option => true]`.
fn to_with(client: &str, option: &str) -> PhpArray {
    let mut input = to(client);
    input.insert(option, true.into());
    input
}

#[track_caller]
fn assert_success(run: &Run) {
    assert_eq!(SUCCESS, run.status, "{}", run.display);
}

fn clients_of(store: &InMemoryDataKeyStore) -> Vec<PhpString> {
    let rows = store.all(None).unwrap();
    rows.into_iter().map(|row| row.client).collect()
}

#[track_caller]
fn assert_client(client: &str, store: &InMemoryDataKeyStore) {
    assert_eq!(client.as_bytes(), first_row(store).client.as_bytes());
}

/// The key that a store opens for a reference.
#[track_caller]
fn stored_key(store: &InMemoryDataKeyStore, reference: &PhpString) -> Vec<u8> {
    key_of(&store.get(reference.as_bytes()).unwrap()).unwrap()
}

/// The reference and the key of a scope.
fn current(store: &InMemoryDataKeyStore, scope: &[u8]) -> (PhpString, Vec<u8>) {
    let handle = store.current(scope).unwrap();
    (handle.reference.clone(), key_of(&handle).unwrap())
}

#[test]
fn testEveryKeyMovesToTheTargetClient() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    store.current(b"user.phone").unwrap();
    run(clients.command(&store), aws_to_azure())
        .assert(SUCCESS, "2 data key(s) now wrapped by \"azure\"");
    assert_eq!(
        ["azure", "azure"].map(PhpString::from)[..],
        clients_of(&store)
    );
}

#[test]
fn testThePayloadsKeepDecryptingAfterTheMove() {
    let clients = Clients::new();
    let store = clients.store();
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let payload = b"survives the migration";
    let envelope = encrypter.encrypt(EMAIL, payload, b"").unwrap();
    let frozen = envelope.to_bytes();
    run(clients.command(&store), aws_to_azure());
    store.forget();
    assert_eq!(payload, &encrypter.decrypt(&envelope, b"").unwrap()[..]);
    assert_eq!(frozen, envelope.to_bytes());
}

#[test]
fn testTheRowsOfAContextBindingStoreStayReadableAfterTheMove() {
    let clients = Clients::new();
    let store = clients.binding_store();
    let (reference, key) = current(&store, EMAIL);
    assert_success(&run(clients.command(&store), to("azure")));
    store.forget();
    assert_eq!(key, stored_key(&store, &reference));
}

#[test]
fn testTheKeysAreWrappedTheWayTheStoreUnwrapsThem() {
    let aws = open_ssl("app");
    let azure = Arc::new(TwoOperationsKms(Arc::new(InMemoryKms::named("azure"))));
    let store = Arc::new(store(
        [("aws", aws.clone()), ("azure", azure.clone())],
        "aws",
    ));
    let (reference, key) = current(&store, EMAIL);
    let command = command(&store, locator([("aws", aws), ("azure", azure)]));
    assert_success(&run(command, to("azure")));
    store.forget();
    assert_eq!(key, stored_key(&store, &reference));
}

/// Wraps the key of a row without a context, as the store did before it
/// had one.
fn unbind(clients: &Clients, store: &InMemoryDataKeyStore, reference: &PhpString, key: &[u8]) {
    let wrapped = clients.aws.encrypt(b"app", key, b"").unwrap();
    let row = row_of(store, reference);
    store
        .rewrap(&row, &DataKey::new(key, wrapped), b"aws", false)
        .unwrap();
}

#[test]
fn testAcceptUnboundMovesTheRowsWrittenBeforeTheStoreBoundAContext() {
    let clients = Clients::new();
    let store = clients.binding_store();
    let (reference, key) = current(&store, EMAIL);
    unbind(&clients, &store, &reference, &key);
    store.forget();
    let input = to_with("azure", "--accept-unbound");
    assert_success(&run(clients.command(&store), input));
    store.forget();
    assert_eq!(key, stored_key(&store, &reference));
}

/// A store with one row that a run with `--accept-unbound` moved and one
/// that it did not get to, and the keys of the rows.
fn halfway(clients: &Clients) -> (Arc<InMemoryDataKeyStore>, [(PhpString, Vec<u8>); 2]) {
    let store = clients.binding_store();
    let moved = current(&store, EMAIL);
    let old = current(&store, b"user.phone");
    unbind(clients, &store, &old.0, &old.1);
    store.forget();
    (store, [moved, old])
}

#[track_caller]
fn assert_keys(store: &InMemoryDataKeyStore, keys: &[(PhpString, Vec<u8>)]) {
    store.forget();
    for (reference, key) in keys {
        assert_eq!(*key, stored_key(store, reference));
    }
}

#[test]
fn testAcceptUnboundCanBeRunAgainOnRowsAlreadyMoved() {
    let clients = Clients::new();
    let (store, keys) = halfway(&clients);
    let input = to_with("aws", "--accept-unbound");
    assert_success(&run(clients.command(&store), input));
    assert_keys(&store, &keys);
}

type Unwrap = fn(&OpenSslKms, &Ciphertext, &[u8]) -> Result<DataKey>;

/// A client that opens data keys its own way.
#[derive(Debug)]
struct UnwrappingKms {
    kms: Arc<OpenSslKms>,
    unwrap: Unwrap,
}

impl EncrypterInterface for UnwrappingKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.kms.encrypt(key_id, plaintext, aad)
    }
}

impl DecrypterInterface for UnwrappingKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.kms.decrypt(ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for UnwrappingKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.kms.generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.kms.wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        (self.unwrap)(&self.kms, wrapped, aad)
    }
}

impl KmsInterface for UnwrappingKms {
    fn class(&self) -> &'static str {
        "UnwrappingKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

/// Moves the rows of [`halfway`] with another way to open the data keys.
fn accept_unbound_through(
    clients: &Clients,
    store: &Arc<InMemoryDataKeyStore>,
    unwrap: Unwrap,
) -> Run {
    let kms = clients.aws.clone();
    let clients = locator([
        ("aws", Arc::new(UnwrappingKms { kms, unwrap })),
        ("azure", clients.azure.clone()),
    ]);
    let input = to_with("azure", "--accept-unbound");
    run(command(store, clients), input)
}

#[test]
fn testAcceptUnboundCanBeRunAgainOnABackendThatCannotTellAContextMismatchFromAnotherFailure() {
    let clients = Clients::new();
    let (store, keys) = halfway(&clients);
    let run = accept_unbound_through(&clients, &store, |kms, wrapped, aad| {
        kms.unwrap_data_key(wrapped, aad)
            .map_err(|_| runtime("KMIP operation failed (reason 0x4)."))
    });
    assert_success(&run);
    assert_keys(&store, &keys);
}

#[test]
fn testAcceptUnboundReportsTheFailureThatIsNotTheContextMismatch() {
    let clients = Clients::new();
    let (store, _) = halfway(&clients);
    let run = accept_unbound_through(&clients, &store, |kms, wrapped, aad| {
        kms.decrypt(wrapped, aad)?;
        Err(runtime("The KMS throttled the request."))
    });
    assert_eq!(FAILURE, run.status);
    let display = run.folded();
    assert_eq!(2, display.matches("The KMS throttled the request.").count());
    assert!(!display.contains("Decryption failed."), "{display}");
}

#[test]
fn testARowThatNoLongerMatchesItsKeyIsReportedAndLeftBehind() {
    let clients = Clients::new();
    let store = clients.store();
    let (reference, key) = current(&store, EMAIL);
    let other = clients.azure.encrypt(b"app", &random(32), b"").unwrap();
    let row = row_of(&store, &reference);
    store
        .rewrap(&row, &DataKey::new(key, other), b"azure", false)
        .unwrap();
    // The store still holds the opened key, the command reads the row.
    run(clients.command(&store), to("aws")).assert(FAILURE, "1 left behind");
    assert_client("azure", &store);
}

/// Gives a row the binding of 8.2.0, which no store writes any more.
fn bind_as_v1(store: &InMemoryDataKeyStore, reference: &PhpString, key: &[u8]) -> StoredDataKey {
    let mut row = row_of(store, reference);
    let scope = row.scope.as_bytes();
    row.binding = StoredDataKey::v1_binding_for(reference.as_bytes(), scope, key, b"secret");
    store.replace_row(row.clone());
    row
}

#[test]
fn testAKeyBoundBy820IsReportedAndLeftBehind() {
    let clients = Clients::new();
    let store = clients.signing_store();
    let (reference, key) = current(&store, EMAIL);
    let row = bind_as_v1(&store, &reference, &key);
    run(clients.command(&store), to("azure")).assert(FAILURE, "1 left behind");
    assert_eq!(row, row_of(&store, &reference));
}

#[test]
fn testAcceptV1BindingsMovesTheKeysBoundBy820() {
    let clients = Clients::new();
    let store = clients.signing_store();
    let (reference, key) = current(&store, EMAIL);
    bind_as_v1(&store, &reference, &key);
    store.forget();
    let input = to_with("azure", "--accept-v1-bindings");
    assert_success(&run(clients.command(&store), input));
    store.forget();
    assert_eq!(
        StoredDataKey::binding_for(reference.as_bytes(), EMAIL, &key, b"secret"),
        row_of(&store, &reference).binding
    );
    assert_eq!(key, stored_key(&store, &reference));
}

#[test]
fn testTheScopeAndTheReferenceAreLeftAlone() {
    let clients = Clients::new();
    let store = clients.store();
    let (reference, _) = current(&store, EMAIL);
    run(clients.command(&store), to("azure"));
    let row = first_row(&store);
    assert_eq!(reference, row.reference);
    assert_eq!(EMAIL, row.scope.as_bytes());
}

#[test]
fn testADryRunWritesNothing() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    let mut input = aws_to_azure();
    input.insert("--dry-run", true.into());
    let run = run(clients.command(&store), input);
    run.assert(SUCCESS, "would move");
    run.assert(SUCCESS, "Nothing was written");
    assert_client("aws", &store);
}

#[test]
fn testTheFromFilterLimitsTheRun() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    let input = php_array!["--from" => "azure", "--to" => "aws", "--key-id" => "app"];
    run(clients.command(&store), input).assert(SUCCESS, "0 data key(s)");
    assert_client("aws", &store);
}

#[test]
fn testARunIsResumable() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    run(clients.command(&store), aws_to_azure());
    run(clients.command(&store), aws_to_azure()).assert(SUCCESS, "0 data key(s)");
}

#[test]
fn testAKeyWhoseClientIsGoneIsReportedAndLeftBehind() {
    let clients = Clients::new();
    let mut options = clients.options();
    options
        .clients
        .push(("vanished".into(), clients.aws.clone()));
    let store = Arc::new(InMemoryDataKeyStore::new(options).unwrap());
    let (reference, key) = current(&store, EMAIL);
    let row = row_of(&store, &reference);
    let rewrapped = DataKey::new(key, row.wrapped.clone());
    store.rewrap(&row, &rewrapped, b"vanished", false).unwrap();
    let run = run(clients.command(&store), to("azure"));
    run.assert(
        FAILURE,
        "the client \"vanished\" that wrapped it is not registered",
    );
    run.assert(FAILURE, "1 left behind");
    assert_client("vanished", &store);
}

#[test]
fn testTheVerboseOutputNamesEachKey() {
    let clients = Clients::new();
    let store = clients.store();
    let (reference, _) = current(&store, EMAIL);
    let options = ExecuteOptions {
        verbosity: Some(VERBOSITY_VERBOSE),
        ..ExecuteOptions::default()
    };
    let reference = String::from_utf8(bin2hex(reference.as_bytes())).unwrap();
    run_with(clients.command(&store), to("azure"), options, false).assert(SUCCESS, &reference);
}

#[track_caller]
fn assert_invalid(input: PhpArray, message: &str) {
    let clients = Clients::new();
    run(clients.command(&clients.store()), input).assert(INVALID, message);
}

#[test]
fn testTheTargetClientIsRequired() {
    assert_invalid(php_array!["--key-id" => "app"], "--to option is required");
}

#[test]
fn testTheMasterKeyIsRequired() {
    assert_invalid(php_array!["--to" => "azure"], "--key-id option is required");
}

/// The command with the client and the master key of the store.
fn configured(clients: &Clients, store: &Arc<InMemoryDataKeyStore>, client: &str) -> Command {
    RewrapDataKeysCommand::command(
        Some(store.clone()),
        Some(clients.locator()),
        Some(client.into()),
        Some("app".into()),
    )
    .unwrap()
}

#[test]
fn testWithoutOptionsTheKeysMoveToTheClientAndTheMasterKeyOfTheStore() {
    let clients = Clients::new();
    let store = clients.store();
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let payload = b"survives the move";
    let envelope = encrypter.encrypt(EMAIL, payload, b"").unwrap();
    let command = configured(&clients, &store, "azure");
    assert_success(&run(command, PhpArray::new()));
    store.forget();
    assert_client("azure", &store);
    assert_eq!(payload, &encrypter.decrypt(&envelope, b"").unwrap()[..]);
}

#[test]
fn testTheMasterKeyOfTheStoreIsNotTheDefaultForAnotherClient() {
    let clients = Clients::new();
    let command = configured(&clients, &clients.store(), "aws");
    run(command, php_array!["--to" => "azure"]).assert(INVALID, "--key-id option is required");
}

#[test]
fn testAnUnknownTargetClientIsRejected() {
    assert_invalid(to("gcp"), "Unknown KMS client \"gcp\"");
}

#[test]
fn testAnUnknownSourceClientIsRejected() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    let input = php_array!["--from" => "asw", "--to" => "azure", "--key-id" => "app"];
    run(clients.command(&store), input).assert(
        INVALID,
        "Unknown KMS client \"asw\". Available: aws, azure.",
    );
    assert_client("aws", &store);
}

#[test]
fn testATargetThatCannotUnwrapDataKeysIsRejected() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    let locator = locator([("aws", clients.aws), ("azure", Arc::new(EncryptOnlyKms))]);
    run(command(&store, locator), to("azure"))
        .assert(FAILURE, "does not support data-key generation");
    assert_client("aws", &store);
}

#[test]
fn testCompletionSuggestsTheRegisteredClients() {
    let clients = Clients::new();
    let tester = CommandCompletionTester::new(clients.command(&clients.store()));
    for option in ["--to", "--from"] {
        assert_eq!(
            vec!["aws", "azure"],
            tester.complete(&[option, ""]).unwrap()
        );
    }
}

/// `all()` gives a list here, so no write can come while it is open.
#[test]
fn testNothingIsWrittenWhileTheListingIsStillOpen() {
    let clients = Clients::new();
    let store = clients.store();
    store.current(EMAIL).unwrap();
    store.current(b"user.phone").unwrap();
    run(clients.command(&store), to("azure"))
        .assert(SUCCESS, "2 data key(s) now wrapped by \"azure\"");
}

#[test]
fn testAMissingStoreIsReported() {
    let clients = Clients::new().locator();
    let none = None::<Arc<dyn RewrappableDataKeyStoreInterface>>;
    let command = RewrapDataKeysCommand::command(none, Some(clients), None, None).unwrap();
    run(command, to("azure")).assert(FAILURE, "No data key store is registered");
}
