//! `BlindIndex` and `StoredKeyBlindIndex`.
//!
//! Upstream: symfony/key-management Tests/BlindIndexTest.php Tests/StoredKeyBlindIndexTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_rustfony_key_management::blind_index::{
    AlgorithmInterface, Blake2b, BlindIndex, BlindIndexInterface as _, CoveringProjectionInterface,
    Email, EmailDomain, HmacSha256, Projection, ProjectionInterface, StoredKeyBlindIndex,
    TAG_BYTES, Verbatim,
};
use php2rs_rustfony_key_management::exception::{
    DATA_KEY_NOT_FOUND, DECRYPTION_FAILED, INVALID_ARGUMENT, LOGIC, Result,
};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::test::InMemoryDataKeyStore;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface, DataKeyHandle, DataKeyStoreInterface, Envelope,
    EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
};
use rstest::rstest;
use sha2::{Digest as _, Sha256, Sha512};

use crate::fixtures::{CountingKms, default_store, first_row, open_ssl, store};
use crate::support::{
    assert_throws, assert_throws_message, hex, hkdf_sha256, hmac_sha256, plaintext,
};

const ADA: &[u8] = b"ada@example.org";

/// A KMS with the wrapped key of the indexes.
struct Setup {
    kms: Arc<OpenSslKms>,
    wrapped: Ciphertext,
}

impl Setup {
    fn new() -> Self {
        let kms = open_ssl("app");
        let wrapped = wrapped_key(&kms);
        Self { kms, wrapped }
    }

    fn index(&self, name: &str, projection: impl Into<Projection>) -> BlindIndex {
        self.index_over(self.kms.clone(), name, projection)
    }

    fn index_over(
        &self,
        kms: Arc<dyn DataKeyGeneratorInterface>,
        name: &str,
        projection: impl Into<Projection>,
    ) -> BlindIndex {
        BlindIndex::new(kms, self.wrapped.clone(), name, projection, None).unwrap()
    }

    fn with_algorithm(&self, algorithm: impl AlgorithmInterface + 'static) -> BlindIndex {
        let algorithm: Arc<dyn AlgorithmInterface> = Arc::new(algorithm);
        let kms = self.kms.clone();
        BlindIndex::new(
            kms,
            self.wrapped.clone(),
            "email",
            Verbatim,
            Some(algorithm),
        )
        .unwrap()
    }

    fn counting(&self) -> Arc<CountingKms> {
        Arc::new(CountingKms::new(self.kms.clone()))
    }
}

fn wrapped_key(kms: &OpenSslKms) -> Ciphertext {
    kms.generate_data_key(b"app", 32, b"").unwrap().wrapped
}

fn hex_of(bytes: &[u8]) -> String {
    String::from_utf8(bin2hex(bytes)).unwrap()
}

#[track_caller]
fn assert_tag(tag: &str) {
    assert_eq!(64, tag.len());
    assert!(tag.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
}

#[track_caller]
fn assert_same(index: &BlindIndex, a: &str, b: &str) {
    let of = |value: &str| index.of(value.as_bytes()).unwrap();
    assert_eq!(of(a), of(b), "{a:?} and {b:?}");
}

#[track_caller]
fn assert_not_same(index: &BlindIndex, a: &str, b: &str) {
    let of = |value: &str| index.of(value.as_bytes()).unwrap();
    assert_ne!(of(a), of(b), "{a:?} and {b:?}");
}

/// Each prefix of a value, for a search with "starts with".
#[derive(Debug)]
struct Prefixes;

impl CoveringProjectionInterface for Prefixes {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\Tests\\Prefixes"
    }

    fn cover(&self, value: &[u8]) -> Vec<PhpString> {
        (1..=value.len())
            .map(|length| value[..length].into())
            .collect()
    }
}

fn prefixes() -> Arc<dyn CoveringProjectionInterface> {
    Arc::new(Prefixes)
}

#[test]
fn testEqualValuesGiveEqualTags() {
    let index = Setup::new().index("email", Verbatim);
    assert_same(&index, "ada@example.org", "ada@example.org");
    assert_not_same(&index, "ada@example.org", "bob@example.org");
}

#[test]
fn testTheTagIsAlwaysTheSameWidth() {
    let index = Setup::new().index("email", Verbatim);
    assert_tag(&index.of(b"").unwrap());
    assert_tag(&index.of(&[b'x'; 10_000]).unwrap());
}

#[test]
fn testTheTagCannotBeReproducedWithoutTheKey() {
    let setup = Setup::new();
    let tag = setup.index("email", Verbatim).of(ADA).unwrap();
    assert_ne!(hex_of(&Sha256::digest(ADA)), tag);
    assert_ne!(hex_of(&hmac_sha256(ADA, b"app")), tag);
    let another = wrapped_key(&setup.kms);
    let another = BlindIndex::new(setup.kms, another, "email", Verbatim, None).unwrap();
    assert_ne!(tag, another.of(ADA).unwrap());
}

#[test]
fn testTheNameSeparatesTwoIndexesOverOneKey() {
    let setup = Setup::new();
    let user = setup.index("user-email", Verbatim);
    let contact = setup.index("contact-email", Verbatim);
    assert_ne!(user.of(ADA).unwrap(), contact.of(ADA).unwrap());
    assert_eq!(user.of(ADA).unwrap(), user.of(ADA).unwrap());
}

/// The tag is a part of the stored format, so its derivation is fixed.
#[test]
fn testTheTagsAreDerivedUnderASubkeyAndNotUnderTheDataKey() {
    let setup = Setup::new();
    let key = setup.kms.unwrap_data_key(&setup.wrapped, b"").unwrap();
    let key = plaintext(&key).unwrap();
    let tag = setup.index("user-email", Verbatim).of(ADA).unwrap();
    assert_ne!(hex_of(&hmac_sha256(ADA, &key)), tag);
    let info = b"symfony/key-management/blind-index/v1/user-email";
    let subkey = hkdf_sha256(&key, info, b"");
    assert_eq!(hex_of(&hmac_sha256(ADA, &subkey)), tag);
}

#[test]
fn testAnIndexWithoutANameIsRefused() {
    let setup = Setup::new();
    assert_throws_message(
        INVALID_ARGUMENT,
        "A blind index must be named",
        BlindIndex::new(setup.kms, setup.wrapped, "", Verbatim, None),
    );
}

#[test]
fn testTheVerbatimProjectionFoldsNothing() {
    let index = Setup::new().index("email", Verbatim);
    assert_not_same(&index, "Ada", "ada");
    assert_not_same(&index, " ada", "ada");
}

#[test]
fn testAnEmailIsFoldedTheWayTheStandardSaysAndNoFurther() {
    let index = Setup::new().index("email", Email);
    assert_same(&index, "ada@example.org", "  ada@Example.ORG ");
    assert_not_same(&index, "ada@example.org", "Ada@example.org");
    assert_not_same(&index, "ada@example.org", "bob@example.org");
}

#[test]
fn testSomethingThatIsNotAnAddressIsIndexedTrimmedAndWhole() {
    let index = Setup::new().index("email", Email);
    assert_same(&index, "not-an-address", "  not-an-address ");
    assert_not_same(&index, "not-an-address", "NOT-AN-ADDRESS");
}

#[test]
fn testTheDomainProjectionGroupsAddressesOfOneCompany() {
    let setup = Setup::new();
    let domain = setup.index("email-domain", EmailDomain);
    let address = setup.index("email", Email);
    assert_same(&domain, "ada@example.org", "BOB@Example.org");
    assert_not_same(&domain, "ada@example.org", "ada@other.org");
    assert_ne!(domain.of(ADA).unwrap(), address.of(ADA).unwrap());
}

#[test]
fn testTheDomainIsIndexedFromAnAddressOrFromItself() {
    let domain = Setup::new().index("email-domain", EmailDomain);
    assert_same(&domain, "ada@example.org", "example.org");
    assert_same(&domain, "ada@example.org", "  Example.ORG ");
    assert_not_same(&domain, "example.org", "other.org");
    // the last @ is the separator
    assert_same(&domain, "a@b@example.org", "example.org");
}

#[test]
fn testAnInternationalizedDomainHasOneTagHoweverItIsSpelled() {
    let setup = Setup::new();
    let domain = setup.index("email-domain", EmailDomain);
    let address = setup.index("email", Email);
    // precomposed and decomposed
    assert_same(&domain, "caf\u{E9}.example", "cafe\u{301}.example");
    assert_same(&domain, "caf\u{E9}.example", "CAF\u{C9}.example");
    assert_same(&domain, "caf\u{E9}.example", "XN--CAF-DMA.example");
    assert_same(&address, "ada@caf\u{E9}.example", "ada@cafe\u{301}.example");
    assert_same(&address, "ada@caf\u{E9}.example", "ada@xn--caf-dma.example");
    assert_not_same(&address, "ada@caf\u{E9}.example", "Ada@caf\u{E9}.example");
    // non-transitional
    assert_not_same(&domain, "stra\u{DF}e.de", "strasse.de");
}

#[test]
fn testADomainThatIsNotAValidInternationalizedOneIsLowercased() {
    let setup = Setup::new();
    let domain = setup.index("email-domain", EmailDomain);
    let address = setup.index("email", Email);
    assert_same(&domain, "under_score.example", "Under_Score.EXAMPLE");
    assert_not_same(&domain, "under_score.example", "other_score.example");
    assert_same(&address, "ada@", " ada@ ");
    assert_same(&domain, "", "ada@");
}

/// The last four digits of a telephone number.
#[derive(Debug)]
struct LastDigits;

impl ProjectionInterface for LastDigits {
    fn class(&self) -> &'static str {
        "LastDigits"
    }

    fn project(&self, value: &[u8]) -> PhpString {
        let digits: Vec<u8> = value.iter().copied().filter(u8::is_ascii_digit).collect();
        digits[digits.len().saturating_sub(4)..].into()
    }
}

#[test]
fn testAnApplicationIndexesItsOwnProjection() {
    let index = Setup::new().index("email", LastDigits);
    assert_same(&index, "+33 6 12 34 56 78", "5678");
    assert_not_same(&index, "+33 6 12 34 56 78", "1234");
}

#[test]
fn testAValueCoveredBySeveralFormsIsTaggedOncePerForm() {
    let index = Setup::new().index("name-prefix", prefixes());
    let tags = index.all_of(b"ada").unwrap();
    assert_eq!(3, tags.len());
    let unique: std::collections::BTreeSet<_> = tags.iter().collect();
    assert_eq!(3, unique.len());
    for tag in &tags {
        assert_tag(tag);
    }
}

#[test]
fn testAFormIsTaggedAsTheWholeValueWouldBeUnderTheSameIndex() {
    let setup = Setup::new();
    let verbatim = setup.index("name", Verbatim);
    let expected = [&b"a"[..], b"ad", b"ada"].map(|form| verbatim.of(form).unwrap());
    let tags = setup.index("name", prefixes()).all_of(b"ada").unwrap();
    assert_eq!(expected[..], tags);
}

#[test]
fn testAValueCoveredByOneFormGivesThatOneTagEitherWay() {
    let index = Setup::new().index("email", Email);
    assert_eq!(
        vec![index.of(b"  Ada@Example.ORG ").unwrap()],
        index.all_of(b"Ada@example.org").unwrap()
    );
}

/// A covering projection is refused for each value, not only for a value
/// with more than one form.
#[rstest]
#[case::one_form("a")]
#[case::several_forms("ada")]
#[case::none_at_all("")]
fn testAnIndexCoveringSeveralFormsHasNoSingleTag(#[case] value: &str) {
    let index = Setup::new().index("name-prefix", prefixes());
    assert_throws_message(
        LOGIC,
        "The projection \"Symfony\\Component\\KeyManagement\\Tests\\Prefixes\" covers several forms of a value, which \"Symfony\\Component\\KeyManagement\\BlindIndex::of()\" cannot answer with one tag: read them with \"allOf()\"",
        index.of(value.as_bytes()),
    );
}

#[test]
fn testTheFormsOfAValueCostOneOpeningOfTheKey() {
    let setup = Setup::new();
    let counting = setup.counting();
    let index = setup.index_over(counting.clone(), "name-prefix", prefixes());
    index.all_of(b"ada").unwrap();
    assert_eq!(1, counting.unwrapped());
}

#[test]
fn testTheAlgorithmChangesTheTagAndIsThereforePartOfTheFormat() {
    let setup = Setup::new();
    let hmac = setup.with_algorithm(HmacSha256);
    let blake = setup.with_algorithm(Blake2b);
    assert_ne!(hmac.of(ADA).unwrap(), blake.of(ADA).unwrap());
    assert_eq!(blake.of(ADA).unwrap(), blake.of(ADA).unwrap());
    assert_tag(&blake.of(ADA).unwrap());
}

#[test]
fn testTheDefaultAlgorithmIsTheKeyedHmac() {
    let setup = Setup::new();
    assert_eq!(
        setup.with_algorithm(HmacSha256).of(ADA).unwrap(),
        setup.index("email", Verbatim).of(ADA).unwrap()
    );
}

#[test]
fn testTheShippedAlgorithmsAgreeOnTheTagWidth() {
    assert_eq!(TAG_BYTES, HmacSha256.tag(ADA, &[b'k'; 32]).len());
    assert_eq!(TAG_BYTES, Blake2b.tag(ADA, &[b'k'; 32]).len());
}

/// An algorithm with tags of 64 bytes.
#[derive(Debug)]
struct WideTags;

impl AlgorithmInterface for WideTags {
    fn class(&self) -> &'static str {
        "WideTags"
    }

    fn tag(&self, value: &[u8], key: &[u8]) -> Vec<u8> {
        Sha512::digest([key, value].concat()).to_vec()
    }
}

#[test]
fn testAnAlgorithmReturningAnotherWidthIsRefused() {
    assert_throws_message(
        LOGIC,
        "returned a 64-byte tag instead of 32.",
        Setup::new().with_algorithm(WideTags).of(ADA),
    );
}

#[test]
fn testTheKeyIsUnwrappedOnceWhateverTheNumberOfValues() {
    let setup = Setup::new();
    let counting = setup.counting();
    let index = setup.index_over(counting.clone(), "email", Verbatim);
    for i in 0..50 {
        index.of(format!("value-{i}").as_bytes()).unwrap();
    }
    assert_eq!(1, counting.unwrapped());
}

#[test]
fn testTwoIndexesOverOneWrappedKeyEachOpenItOnTheirOwn() {
    let setup = Setup::new();
    let counting = setup.counting();
    let email = setup.index_over(counting.clone(), "email", Verbatim);
    let address = setup.index_over(counting.clone(), "email-address", Email);
    email.of(ADA).unwrap();
    address.of(ADA).unwrap();
    assert_eq!(2, counting.unwrapped());
}

#[test]
fn testAnIndexKeyThatCannotBeUnwrappedIsReported() {
    let wrapped = Ciphertext::new("not a wrapped key", "app");
    let index = BlindIndex::new(open_ssl("app"), wrapped, "email", Verbatim, None).unwrap();
    assert_throws(DECRYPTION_FAILED, index.of(ADA));
}

fn stored(
    store: &Arc<InMemoryDataKeyStore>,
    reference: &PhpString,
    name: &str,
    projection: impl Into<Projection>,
) -> StoredKeyBlindIndex {
    StoredKeyBlindIndex::new(store.clone(), reference.clone(), name, projection, None).unwrap()
}

/// A store with the key of the indexes, and the reference of the key.
fn store_with_key(
    kms: Arc<dyn DataKeyGeneratorInterface>,
) -> (Arc<InMemoryDataKeyStore>, PhpString) {
    let store = Arc::new(store([("default", kms)], "default"));
    let reference = store.current(b"blind-index").unwrap().reference.clone();
    (store, reference)
}

#[test]
fn testTwoIndexesOverOneStoredKeyShareItsOpening() {
    let counting = Setup::new().counting();
    let (store, reference) = store_with_key(counting.clone());
    store.forget();
    let number = stored(&store, &reference, "account-number", Verbatim);
    let email = stored(&store, &reference, "email", Email);
    number.of(ADA).unwrap();
    email.of(ADA).unwrap();
    assert_eq!(1, counting.unwrapped());
}

#[test]
fn testAStoredKeyGivesTheSameTagAsItsWrappedForm() {
    let kms = open_ssl("app");
    let (store, reference) = store_with_key(kms.clone());
    let wrapped = first_row(&store).wrapped;
    let index = BlindIndex::new(kms, wrapped, "email", Email, None).unwrap();
    assert_eq!(
        index.of(b"  Ada@Example.ORG ").unwrap(),
        stored(&store, &reference, "email", Email)
            .of(b"Ada@example.org")
            .unwrap()
    );
}

#[test]
fn testTwoIndexesSharingAStoredKeyStillTagAValueApart() {
    let (store, reference) = store_with_key(open_ssl("app"));
    let user = stored(&store, &reference, "user-email", Verbatim);
    let contact = stored(&store, &reference, "contact-email", Verbatim);
    assert_ne!(user.of(ADA).unwrap(), contact.of(ADA).unwrap());
}

/// Counts the reads of a store.
#[derive(Debug)]
struct CountingStore {
    inner: InMemoryDataKeyStore,
    gets: AtomicU32,
}

impl DataKeyStoreInterface for CountingStore {
    fn class(&self) -> &'static str {
        "CountingStore"
    }

    fn current(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.inner.current(scope)
    }

    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.gets.fetch_add(1, Ordering::Relaxed);
        self.inner.get(reference)
    }
}

#[test]
fn testTheStoreIsAskedOnceAndNotOncePerValue() {
    let counting = Arc::new(CountingStore {
        inner: default_store(),
        gets: AtomicU32::new(0),
    });
    let reference = counting.current(b"blind-index").unwrap().reference.clone();
    let index =
        StoredKeyBlindIndex::new(counting.clone(), reference, "email", Verbatim, None).unwrap();
    for i in 0..50 {
        index.of(format!("value-{i}").as_bytes()).unwrap();
    }
    assert_eq!(1, counting.gets.load(Ordering::Relaxed));
}

#[test]
fn testAnIndexOutlivesTheKeyTheStoreReleased() {
    let counting = Setup::new().counting();
    let (store, reference) = store_with_key(counting.clone());
    let index = stored(&store, &reference, "email", Verbatim);
    let tag = index.of(ADA).unwrap();
    store.forget();
    assert_eq!(tag, index.of(ADA).unwrap());
    assert_eq!(1, counting.unwrapped());
}

#[test]
fn testAnIndexKeyTheStoreDoesNotHoldIsReported() {
    let store = Arc::new(default_store());
    let index = stored(&store, &"no-such-reference".into(), "email", Verbatim);
    assert_throws(DATA_KEY_NOT_FOUND, index.of(ADA));
}

/// What PHP 8.4.27 made with the same key: the tags of an index, and an
/// envelope. Not a test of upstream.
#[test]
fn the_tags_and_the_envelopes_are_those_of_php() {
    let keys = InMemoryKeyLoader::new([("app", [1u8; 32])]);
    let kms = Arc::new(OpenSslKms::new(Arc::new(keys)));
    let wrapped = Ciphertext::new(
        hex(
            "01cca1647ed974dc2388a4d6eda30b1ae16c6f0a44675a3803170772f36ebdc31c290186b9de263707c6333736ce696619345bb5df15d343dbf306953c",
        ),
        "app",
    );
    let tag = |name: &str, projection: Projection, algorithm, value: &str| {
        let index = BlindIndex::new(kms.clone(), wrapped.clone(), name, projection, algorithm);
        index.unwrap().of(value.as_bytes()).unwrap()
    };
    let hmac: Arc<dyn AlgorithmInterface> = Arc::new(HmacSha256);

    assert_eq!(
        tag("email", Email.into(), None, "Ada@Exämple.ORG"),
        "fc37d69f3d27a37b2260f75147abf68663de7257913c637f16c44bb5c72c022c"
    );
    assert_eq!(
        tag("raw", Verbatim.into(), None, "a\0b"),
        "8361aae8e5ef3852bcbeb22d3fd2e8ca3047e54cbd34bd7a42fb035bf7567066"
    );
    assert_eq!(
        tag("mac", Verbatim.into(), Some(hmac), "a\0b"),
        "e3aa492e7d20e906f90b2ce4f02c1eb304635d18319a32c3047579ffe6f59315"
    );

    let envelope = Envelope::from_bytes(&hex(
        "010003617070003d01afc44dd88faece22a264643ddb6d441119bd367bfcdef6d012099365d12a164b243e4f095a56727a3e8c1c016982ba75156ef2d09f9f7c613c5049b3a4f06399524b083bfd746e9ae95fb3a5635840209592b71f11f87e7323f2e67503",
    ));
    let decrypted = EnvelopeEncrypter::new(kms.clone()).decrypt(&envelope.unwrap(), b"aad");
    assert_eq!(decrypted.unwrap(), b"hello");
}
