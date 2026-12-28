//! Tests of the certificate checks of the Scaleway request parser, with
//! chains that the tests make: what ext/openssl refuses.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_scaleway_mailer::remote_event::ScalewayPayloadConverter;
use php2rs_rustfony_scaleway_mailer::webhook::ScalewayRequestParser;
use rcgen::{
    BasicConstraints, CertificateParams, CustomExtension, DnType, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, date_time_ymd,
};
use rstest::rstest;
use symfony_webhook::client::RequestParserInterface as _;

use super::support::{
    CERT_URL, NOW, TIMESTAMP, TOPIC_ARN, client, fixture, request, sign_envelope,
};

/// The key that signs the requests: the one of the leaf certificate.
const LEAF_KEY: &str = "signing.key";
const INTERMEDIATE_KEY: &str = "signing2.key";
const ROOT_KEY: &str = "rogue.key";

fn key(name: &str) -> KeyPair {
    KeyPair::from_pem(&fixture(name)).expect("a key")
}

/// The parameters of a certificate that is valid now.
fn params(name: &str) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = date_time_ymd(2000, 1, 1);
    params.not_after = date_time_ymd(2999, 1, 1);
    params
}

/// The parameters of an authority.
fn authority(name: &str) -> CertificateParams {
    let mut params = params(name);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    params
}

/// A chain: the PEM texts of the root, the intermediate authority and the
/// leaf.
struct Chain {
    root: String,
    intermediate: String,
    leaf: String,
}

fn chain(
    root: CertificateParams,
    intermediate: CertificateParams,
    leaf: &CertificateParams,
) -> Chain {
    let root_pem = root.self_signed(&key(ROOT_KEY)).expect("a root").pem();
    let root = Issuer::new(root, key(ROOT_KEY));
    let intermediate_pem = intermediate
        .signed_by(&key(INTERMEDIATE_KEY), &root)
        .expect("an authority")
        .pem();
    let intermediate = Issuer::new(intermediate, key(INTERMEDIATE_KEY));
    Chain {
        root: root_pem,
        intermediate: intermediate_pem,
        leaf: leaf
            .signed_by(&key(LEAF_KEY), &intermediate)
            .expect("a leaf")
            .pem(),
    }
}

/// A trust chain file that is removed with the value.
struct TrustFile(PathBuf);

impl TrustFile {
    fn new(content: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "symfony-scaleway-trust-{}-{}.pem",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, content).expect("written");
        Self(path)
    }
}

impl Drop for TrustFile {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.0));
    }
}

/// Whether a request signed with [`LEAF_KEY`] is accepted when `leaf` is
/// served and `trusted` is the trust chain file.
fn is_accepted(leaf: &str, trusted: &str) -> bool {
    let mut envelope = PhpArray::new();
    for (key, value) in [
        ("Type", "UnsubscribeConfirmation"),
        ("MessageId", "id"),
        ("TopicArn", TOPIC_ARN),
        ("Timestamp", TIMESTAMP),
        ("SignatureVersion", "2"),
        ("SigningCertURL", CERT_URL),
    ] {
        envelope.insert(key, Value::from(value));
    }
    sign_envelope(
        &mut envelope,
        &["MessageId", "Timestamp", "TopicArn", "Type"],
        LEAF_KEY,
    );

    let file = TrustFile::new(trusted);
    let leaf = leaf.to_owned();
    let parser = ScalewayRequestParser::new(
        ScalewayPayloadConverter,
        Some(client(move |_, _| leaf.clone())),
    )
    .with_trust_chain(&file.0);
    let _clock = clock::mock(NOW);
    match parser.parse(&mut request(&envelope), TOPIC_ARN) {
        Ok(parsed) => {
            assert!(parsed.is_none());
            true
        }
        Err(error) => {
            assert_eq!("Signature is invalid.", error.message());
            false
        }
    }
}

#[test]
fn test_a_chain_up_to_a_root_is_accepted() {
    let chain = chain(
        authority("Root"),
        authority("Intermediate"),
        &params("Leaf"),
    );

    // in any order, with text around the certificates
    let trusted = format!("{}\nRoot:\n{}", chain.intermediate, chain.root);
    assert!(is_accepted(&chain.leaf, &trusted));
    let trusted = format!("{}{}", chain.root, chain.intermediate);
    assert!(is_accepted(&format!("Leaf:\n{}", chain.leaf), &trusted));
}

#[test]
fn test_an_incomplete_chain_is_refused() {
    let chain = chain(
        authority("Root"),
        authority("Intermediate"),
        &params("Leaf"),
    );

    assert!(!is_accepted(&chain.leaf, &chain.intermediate));
    assert!(!is_accepted(&chain.leaf, &chain.root));
    assert!(!is_accepted(&chain.leaf, ""));
    // the intermediate authorities of the answer are not read
    let served = format!("{}{}", chain.leaf, chain.intermediate);
    assert!(!is_accepted(&served, &chain.root));
}

#[rstest]
#[case::empty("")]
#[case::no_certificate("Not found")]
#[case::cut_off("-----BEGIN CERTIFICATE-----\nMIIB")]
#[case::not_a_certificate("-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n")]
fn test_an_answer_without_a_certificate_is_refused(#[case] served: &str) {
    let trusted = fixture("trust-chain.pem");

    assert!(!is_accepted(served, &trusted));
}

#[test]
fn test_an_expired_certificate_is_refused() {
    let expired = |mut params: CertificateParams| {
        params.not_after = date_time_ymd(2020, 1, 1);
        params
    };
    let future = |mut params: CertificateParams| {
        params.not_before = date_time_ymd(2998, 1, 1);
        params
    };
    for chain in [
        chain(authority("R"), authority("I"), &expired(params("L"))),
        chain(authority("R"), authority("I"), &future(params("L"))),
        chain(authority("R"), expired(authority("I")), &params("L")),
        chain(expired(authority("R")), authority("I"), &params("L")),
    ] {
        let trusted = format!("{}{}", chain.root, chain.intermediate);
        assert!(!is_accepted(&chain.leaf, &trusted));
    }
}

#[test]
fn test_an_issuer_that_may_not_sign_is_refused() {
    // no authority
    let mut no_authority = params("I");
    no_authority.is_ca = IsCa::ExplicitNoCa;
    // an authority without keyCertSign
    let mut no_signer = authority("I");
    no_signer.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    for intermediate in [params("I"), no_authority, no_signer] {
        let chain = chain(authority("R"), intermediate, &params("L"));
        let trusted = format!("{}{}", chain.root, chain.intermediate);
        assert!(!is_accepted(&chain.leaf, &trusted));
    }
}

#[rstest]
#[case(0, false)]
#[case(1, true)]
fn test_the_path_length_is_checked(#[case] length: u8, #[case] accepted: bool) {
    let mut root = authority("R");
    root.is_ca = IsCa::Ca(BasicConstraints::Constrained(length));
    let chain = chain(root, authority("I"), &params("L"));
    let trusted = format!("{}{}", chain.root, chain.intermediate);

    assert_eq!(accepted, is_accepted(&chain.leaf, &trusted));
}

#[rstest]
#[case(true, false)]
#[case(false, true)]
fn test_an_unknown_critical_extension_is_refused(#[case] critical: bool, #[case] accepted: bool) {
    let mut leaf = params("L");
    let mut extension = CustomExtension::from_oid_content(&[1, 3, 9999, 1], vec![5, 0]);
    extension.set_criticality(critical);
    leaf.custom_extensions.push(extension);
    let chain = chain(authority("R"), authority("I"), &leaf);
    let trusted = format!("{}{}", chain.root, chain.intermediate);

    assert_eq!(accepted, is_accepted(&chain.leaf, &trusted));
}

#[test]
fn test_an_issuer_of_the_same_name_with_another_key_is_refused() {
    let first = chain(authority("R"), authority("I"), &params("L"));
    let other = authority("I")
        .self_signed(&key(ROOT_KEY))
        .expect("an authority")
        .pem();

    assert!(!is_accepted(&first.leaf, &other));
}
