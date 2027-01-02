//! `Tests\AccessToken\Dpop\DpopSenderConstraintTest`.
//!
//! `testItRefusesRsassaPssWithoutGmpOrBcMath` has no counterpart: RSASSA-PSS
//! needs no PHP extension here.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Dpop/DpopSenderConstraintTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::dpop::DpopSenderConstraint;
use php2rs_rustfony_security_http::access_token::dpop::exception::{
    INVALID_DPOP_PROOF_EXCEPTION, invalid_dpop_proof,
};
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Jwk, Ps256, Rs256, SignatureAlgorithm, base64url_encode,
};
use php2rs_rustfony_security_http::access_token::{Challenge, SenderConstraintInterface};
use psr_cache::{CacheItemPoolInterface, Throwable, Ttl};
use rstest::rstest;
use sha2::{Digest, Sha256};
use symfony_cache::ArrayAdapter;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::message_of;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::common::create_request;
use crate::oidc_support::{
    StubPool, ec_jwk, es256, filter_null, foreign_ec_jwk, instance_of, json, merge, mock_clock,
    public_key, sign, string_at, timestamp,
};

const ACCESS_TOKEN: &str = "an.access.token";
const NOW: &str = "2026-09-22 10:00:00";
const BAD_CREDENTIALS_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\BadCredentialsException";

/// `setUp()`: `Request::setTrustedHosts(['^api\\.example\\.com$'])`;
/// `tearDown()` (on drop): `Request::setTrustedHosts([])`.
struct TrustedHosts;

impl TrustedHosts {
    fn set_up() -> Self {
        Request::set_trusted_hosts(["^api\\.example\\.com$"]).unwrap();
        Self
    }
}

impl Drop for TrustedHosts {
    fn drop(&mut self) {
        Request::set_trusted_hosts(Vec::<&str>::new()).unwrap();
    }
}

fn rsa_jwk() -> Jwk {
    Jwk::new(php_array![
        "kty" => "RSA",
        "n" => "urwfndKKeSPAVRghWFQXfjtHdNm9CkCe7i8-52ct0VT8qqfIenKnblV_wUfUO2YA2PoBh6NUgCnd5GXJA0FY28F6HAH-T6OTJwdlo8D3aA4BCFa9B1Bl0Me4hGMAXTMYA3VPygPriTL8QHg6A8YwN2vtod-LwHKAOP9MVVLDTmbYKmeztZ7UKv0U5l1ZTFe4F0Z5D5copLylwA9HIj7qyUvSh0cEnw8MrkX5oMnYBgJ2i4l88wcQm8lyTWi7_Qtc51gX9jVuHpJPSJleuNPbU2B62HKnfjBjuXrHMujrqrjXe8izthojO3K0Q5-zQNdLtThmPDUZKZcby77VcBibpQ",
        "e" => "AQAB",
        "d" => "DZzQKzeha5JNH4bqS1-Z9NRKcby7uKccTt231rOhVey9nI0toquABB2MeiEL2ial8itLeEFSVCN5LwCyhh-55A83IRqOGO0iOYqjAKx8_KNktOBp2EImofElRNVYvfKPEhV3sxDVF0PVurdo90R32FpwUMgUjntqWH1X6bJmVW0u7twgiSBQcUxIYxf_W58S_l413cW7OFpEhJArDW3lneI-rmerjKw2SpUWdzBKWPW5l7DRv-YtxJI7lL8TIp5t_Q8M2szQioaGExriTvho8ZQ3kCtwSGKkaoGw-R08_hfQv5hiIv8j4Cq1vLIjH4TrAMK_44fzBwIqarjrsNRUUw",
        "p" => "6ApcDo3YS09omIIHSRUZtDVC7tMshguQHv8mIKpnRzoYr5zogBbTDeuBnhudOdeBHDX3pgZ-HI0WeljxuR6GZKHiP3L0XIc6kqAEATXgfCuqcyMI-yZ_dhy1_E6--fFxogBoRTtYjXw5l12AfnjSEoyLH_LnExiH6a5blCx6DBs",
        "q" => "zgQtpm2GGHVNSfm8aY_EerWpZfXQT-m2TJHhX9M7wlQhV8TCxtn2qKJ9JCA1FRKA5QP3FzazJGdvXRHtksKSVVkmi5mkt7Y0NH5Ot_8stjQpLPS5CM_inJWpu8OZlPOCDZ6ui5vv3K0pGKTc2flXvgMZv5YuMP12wHfR_fLW8z8",
        "dp" => "WE9JBcj6Hn9UQWaLO0cqhykWFiqMcV-JNCLK8feoYrU7m-pNmiIVpOCSbgf4aIEaBBCN9cPWzyrq-RlMtbVmVHo_zwIC-gwFQLRhkcxdaSR9NGCLFHpsXBlFMYcOq7U2F_-rr12MsBwtFuxg8MEuwhx2_mvFgcD-SPMwq03aDS0",
        "dq" => "bdWUcPJbV5bSSeo3JSBc4_8N_Sn8kV5Mrq3ntirr5ULtM9nW7iUud-GJTkVNh5qB1ZczmNC02We726a_Pks1sQMCpdKYGsmtM39TgI0uzUUp3qnqLGSIsGqqP0ydCOh6IcDD1fKhAsne6yCaDiv9N3R3ucjbf4riUOKQtg9Nwgk",
        "qi" => "IyXxQu7ddl4KYpCgZPNLJ6Vqde9JfwJELomIBD36stNUdPdGCn2vWZ_oHHPsk1cqHrPuMsMhg-PoMl15KvyYmUiSGWRejwQrZfVEV0qtC_wYi6ugctnUHNum5PuD2WBx__i1Efc3WZIcOXaDPlzt3MSUFCr184JjZy_5_FYgo9c",
    ])
    .unwrap()
}

/// `new DpopSenderConstraint($algorithms, $cache, $this->clock)`.
fn constraint_over(
    algorithms: AlgorithmManager,
    cache: impl CacheItemPoolInterface + 'static,
) -> DpopSenderConstraint {
    DpopSenderConstraint::new(algorithms, cache, mock_clock(NOW), 60, 5, None).unwrap()
}

/// The pool reads the real time and not the clock, as the pools of the
/// framework do.
fn constraint_with(algorithms: Vec<Arc<dyn SignatureAlgorithm>>) -> DpopSenderConstraint {
    constraint_over(AlgorithmManager::new(algorithms), ArrayAdapter::default())
}

fn create_constraint() -> DpopSenderConstraint {
    constraint_over(es256(), ArrayAdapter::default())
}

fn create_rsa_constraint() -> DpopSenderConstraint {
    constraint_with(vec![Arc::new(Rs256)])
}

fn request_without_proof() -> RequestHandle {
    create_request("https://api.example.com/me", "GET", PhpArray::new())
}

fn request_with(proof: &str) -> RequestHandle {
    let request = request_without_proof();
    request
        .with_mut(|r| r.headers_mut().set(b"DPoP", proof, true))
        .unwrap();
    request
}

fn hash_of(access_token: &str) -> String {
    base64url_encode(&Sha256::digest(access_token))
}

/// `array_filter([...$values, ...$changes], fn ($value) => null !== $value)`.
fn replace(values: &PhpArray, changes: &PhpArray) -> PhpArray {
    filter_null(&merge(values, changes))
}

/// The claims of a proof made for [`request_with`], with `$claims` replacing
/// them.
fn create_claims(claims: &PhpArray) -> PhpArray {
    let jti = php2rs_compatibility_tools::value::url::bin2hex(
        &php2rs_compatibility_tools::value::random::random_bytes(16).unwrap(),
    );
    replace(
        &php_array![
            "jti" => Value::string(jti),
            "htm" => "GET",
            "htu" => "https://api.example.com/me",
            "iat" => timestamp(NOW),
            "ath" => hash_of(ACCESS_TOKEN),
        ],
        claims,
    )
}

/// The public part of an EC or RSA key.
fn public_part(key: &Jwk) -> PhpArray {
    let mut public = public_key(key, &PhpArray::new());
    for name in ["p", "q", "dp", "dq", "qi"] {
        public.remove(&Key::from(name));
    }
    public
}

/// A proof of `$key`, with other claims and header members.
fn create_proof_of(key: &Jwk, claims: &PhpArray, header: &PhpArray) -> String {
    let header = replace(
        &php_array![
            "typ" => "dpop+jwt",
            "alg" => "ES256",
            "jwk" => public_part(key),
        ],
        header,
    );

    sign(
        &json(&create_claims(claims)),
        header,
        key,
        AlgorithmManager::new(vec![Arc::new(Es256), Arc::new(Rs256)]),
    )
}

fn create_proof(claims: &PhpArray) -> String {
    create_proof_of(&ec_jwk(), claims, &PhpArray::new())
}

fn create_proof_with_header(header: &PhpArray) -> String {
    create_proof_of(&ec_jwk(), &PhpArray::new(), header)
}

/// A proof carrying the given public key, under an RS256 signature no private
/// key made.
fn create_unsigned_proof(key: &PhpArray) -> String {
    let header = php_array!["typ" => "dpop+jwt", "alg" => "RS256", "jwk" => key.clone()];

    format!(
        "{}.{}.{}",
        base64url_encode(json(&header).as_bytes()),
        base64url_encode(json(&create_claims(&PhpArray::new())).as_bytes()),
        base64url_encode(&php2rs_compatibility_tools::value::random::random_bytes(256).unwrap()),
    )
}

/// The "cnf" of an access token bound to the given key (RFC 7800, Section
/// 3.1).
fn claims_bound_to(key: &PhpArray) -> PhpArray {
    let thumbprint = Jwk::new(key.clone()).unwrap().thumbprint().unwrap();

    php_array!["sub" => "user-42", "cnf" => php_array!["jkt" => thumbprint]]
}

/// The claims of a token bound to the key that [`create_proof`] uses.
fn bound() -> PhpArray {
    claims_bound_to(ec_jwk().all())
}

fn check(
    constraint: &DpopSenderConstraint,
    request: &RequestHandle,
    claims: &PhpArray,
) -> Result<(), Throwable> {
    let _tear_down = TrustedHosts::set_up();
    constraint.check(request, ACCESS_TOKEN, claims)
}

/// `$constraint` throws an `InvalidDpopProofException`.
fn assert_refused_by(
    constraint: &DpopSenderConstraint,
    request: &RequestHandle,
    claims: &PhpArray,
    message: &str,
) {
    let e = check(constraint, request, claims).unwrap_err();

    assert!(instance_of(&*e, INVALID_DPOP_PROOF_EXCEPTION), "{e:?}");
    assert!(message_of(&*e).to_string_lossy().contains(message), "{e:?}");
}

/// The constraint refuses `$proof` for the key it is bound to.
fn assert_refused(proof: &str, message: &str) {
    assert_refused_by(
        &create_constraint(),
        &request_with(proof),
        &bound(),
        message,
    );
}

/// The constraint refuses the token.
fn assert_bad_credentials(constraint: &DpopSenderConstraint, claims: &PhpArray, message: &str) {
    let request = request_with(&create_proof(&PhpArray::new()));
    let e = check(constraint, &request, claims).unwrap_err();

    assert!(instance_of(&*e, BAD_CREDENTIALS_EXCEPTION), "{e:?}");
    assert!(message_of(&*e).to_string_lossy().contains(message), "{e:?}");
}

#[rstest]
fn testItAcceptsAProofMadeForTheRequestThatCarriesIt() {
    let request = request_with(&create_proof(&PhpArray::new()));

    check(&create_constraint(), &request, &bound()).unwrap();
}

#[rstest]
fn testItRefusesARequestCarryingNoProof() {
    assert_refused_by(
        &create_constraint(),
        &request_without_proof(),
        &bound(),
        "A request presenting a DPoP-bound access token carries exactly one DPoP proof",
    );
}

#[rstest]
fn testItRefusesARequestCarryingTwoProofs() {
    let request = request_without_proof();
    let proof = create_proof(&PhpArray::new());
    let another = create_proof(&php_array!["jti" => "another"]);
    request
        .with_mut(|r| {
            r.headers_mut()
                .set(b"DPoP", vec![proof.as_str(), another.as_str()], true)
        })
        .unwrap();

    assert_refused_by(
        &create_constraint(),
        &request,
        &bound(),
        "carries exactly one DPoP proof",
    );
}

#[rstest]
fn testItRefusesAProofThatIsNotACompactJws() {
    assert_refused("not-a-jws", "not a compact JWS");
}

#[rstest]
fn testItRefusesAJwtThatIsNotTypedAsAProof() {
    let proof = create_proof_with_header(&php_array!["typ" => "JWT"]);

    assert_refused(&proof, "is a JWT of type \"dpop+jwt\"");
}

#[rstest]
fn testItRefusesAProofSignedWithAnAlgorithmItIsNotWiredWith() {
    assert_refused_by(
        &create_rsa_constraint(),
        &request_with(&create_proof(&PhpArray::new())),
        &bound(),
        "algorithm this resource server does not accept",
    );
}

#[rstest]
fn testItRefusesAProofCarryingNoKey() {
    let proof = create_proof_with_header(&php_array!["jwk" => Value::Null]);

    assert_refused(&proof, "carries no public key in its header");
}

#[rstest]
#[case::the_d_of_an_ec_key(ec_jwk().all().clone())]
#[case::the_oth_of_a_multi_prime_rsa_key(php_array![
    "kty" => "RSA",
    "n" => "AQAB",
    "e" => "AQAB",
    "oth" => php_array![php_array!["r" => "AQAB", "d" => "AQAB", "t" => "AQAB"]],
])]
#[case::the_priv_of_an_akp_key(php_array![
    "kty" => "AKP",
    "alg" => "ML-DSA-44",
    "pub" => "AQAB",
    "priv" => "AQAB",
])]
fn testItRefusesAProofCarryingAPrivateKey(#[case] key: PhpArray) {
    let proof = create_proof_with_header(&php_array!["jwk" => key]);

    assert_refused(&proof, "is not a public key");
}

/// A key with no "kty" is not a key the library can make anything of, and it
/// comes from the request.
#[rstest]
fn testItRefusesAProofCarryingAKeyThatIsNotOne() {
    let key = php_array!["use" => "sig", "alg" => "ES256"];
    let proof = create_proof_with_header(&php_array!["jwk" => key]);

    assert_refused(&proof, "cannot be read");
}

/// The key of the header is the one the token is bound to, the signature
/// comes from another pair.
#[rstest]
fn testItRefusesAProofSignedByAnotherKeyThanTheOneItCarries() {
    let proof = create_proof_of(
        &foreign_ec_jwk(),
        &PhpArray::new(),
        &php_array!["jwk" => public_part(&ec_jwk())],
    );

    assert_refused(&proof, "not signed by the key it carries");
}

#[rstest]
fn testItRefusesAProofMadeForAnotherMethod() {
    assert_refused(
        &create_proof(&php_array!["htm" => "POST"]),
        "\"htm\" of the DPoP proof is not the method of this request",
    );
}

#[rstest]
fn testItRefusesAProofMadeForAnotherUrl() {
    assert_refused(
        &create_proof(&php_array!["htu" => "https://api.example.com/admin"]),
        "\"htu\" of the DPoP proof is not the URL of this request",
    );
}

/// RFC 9449, Section 4.3: the query and the fragment are no part of the URL a
/// proof names, and the port the scheme implies is no part of it either.
#[rstest]
#[case::a_query_the_client_appended("https://api.example.com/me?fields=sub")]
#[case::a_fragment("https://api.example.com/me#here")]
#[case::the_port_the_scheme_implies("https://api.example.com:443/me")]
#[case::an_upper_case_host("https://API.example.com/me")]
fn testItAcceptsAProofNamingTheEndpointAnotherWay(#[case] url: &str) {
    let request = request_with(&create_proof(&php_array!["htu" => url]));

    check(&create_constraint(), &request, &bound()).unwrap();
}

#[rstest]
fn testItReadsTheTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(timestamp(NOW));
    let constraint =
        DpopSenderConstraint::new(es256(), ArrayAdapter::default(), None, 60, 5, None).unwrap();

    let request = request_with(&create_proof(&PhpArray::new()));
    check(&constraint, &request, &bound()).unwrap();
}

#[rstest]
fn testItRefusesAProofMadeLaterThanTheRequest() {
    assert_refused(
        &create_proof(&php_array!["iat" => timestamp(NOW) + 30]),
        "made later than the request that carries it",
    );
}

#[rstest]
fn testItRefusesAProofOlderThanItAccepts() {
    assert_refused(
        &create_proof(&php_array!["iat" => timestamp(NOW) - 66]),
        "older than this resource server accepts",
    );
}

#[rstest]
#[case::far_in_the_future(1e30, "made later than the request that carries it")]
#[case::far_in_the_past(-1e30, "older than this resource server accepts")]
fn testItRefusesAProofIssuedAtAMomentNoTimestampHolds(
    #[case] issued_at: f64,
    #[case] message: &str,
) {
    assert_refused(
        &create_proof(&php_array!["iat" => Value::Float(issued_at)]),
        message,
    );
}

#[rstest]
fn testItRefusesAProofCarryingNoIssuedAt() {
    assert_refused(
        &create_proof(&php_array!["iat" => "2026-09-22T10:00:00Z"]),
        "carries no \"iat\"",
    );
}

#[rstest]
fn testItRefusesAProofNamingNoAccessToken() {
    assert_refused(
        &create_proof(&php_array!["ath" => Value::Null]),
        "names it in its \"ath\"",
    );
}

#[rstest]
fn testItRefusesAProofNamingAnotherAccessToken() {
    assert_refused(
        &create_proof(&php_array!["ath" => hash_of("another.access.token")]),
        "\"ath\" of the DPoP proof is not the access token this request presents",
    );
}

#[rstest]
fn testItRefusesAProofCarryingNoIdentifier() {
    assert_refused(
        &create_proof(&php_array!["jti" => Value::Null]),
        "carries no \"jti\"",
    );
}

#[rstest]
fn testItRefusesAProofItAlreadySaw() {
    let proof = create_proof(&PhpArray::new());
    let constraint = create_constraint();
    check(&constraint, &request_with(&proof), &bound()).unwrap();

    assert_refused_by(
        &constraint,
        &request_with(&proof),
        &bound(),
        "was presented before",
    );
}

/// A pool that cannot write is a pool that no longer tells a replay from a
/// first use.
#[rstest]
fn testItRefusesAProofThatCouldNotBeWrittenDown() {
    let pool = StubPool::new(false);

    assert_refused_by(
        &constraint_over(es256(), pool.clone()),
        &request_with(&create_proof(&PhpArray::new())),
        &bound(),
        "could not be remembered",
    );
    assert_eq!(1, pool.expirations().len());
}

#[rstest]
fn testItRemembersAProofForAsLongAsItStands() {
    let pool = StubPool::new(true);
    let constraint = constraint_over(es256(), pool.clone());
    let proof = create_proof(&php_array!["iat" => timestamp(NOW) - 30]);

    check(&constraint, &request_with(&proof), &bound()).unwrap();

    assert_eq!(vec![Some(Ttl::Seconds(35))], pool.expirations());
}

#[rstest]
fn testItRefusesATokenBoundToNothing() {
    assert_bad_credentials(
        &create_constraint(),
        &php_array!["sub" => "user-42"],
        "The access token is not bound to a key",
    );
}

#[rstest]
fn testItRefusesATokenBoundToAnotherKey() {
    assert_bad_credentials(
        &create_constraint(),
        &claims_bound_to(foreign_ec_jwk().all()),
        "bound to another key than the one the DPoP proof was signed with",
    );
}

/// ES256, which counts its verifications.
#[derive(Clone, Default)]
struct CountingAlgorithm(Arc<AtomicUsize>);

impl SignatureAlgorithm for CountingAlgorithm {
    fn name(&self) -> &'static str {
        "ES256"
    }

    fn allowed_key_types(&self) -> &'static [&'static str] {
        &["EC"]
    }

    fn sign(&self, key: &Jwk, input: &[u8]) -> Result<Vec<u8>, Error> {
        Es256.sign(key, input)
    }

    fn verify(&self, key: &Jwk, input: &[u8], signature: &[u8]) -> Result<bool, Error> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Es256.verify(key, input, signature)
    }
}

#[rstest]
#[case::a_token_bound_to_nothing(php_array!["sub" => "user-42"], "not bound to a key")]
#[case::a_token_bound_to_another_key(
    claims_bound_to(foreign_ec_jwk().all()),
    "bound to another key"
)]
fn testItVerifiesNoSignatureWithAKeyTheTokenIsNotBoundTo(
    #[case] claims: PhpArray,
    #[case] message: &str,
) {
    let algorithm = CountingAlgorithm::default();

    assert_bad_credentials(
        &constraint_with(vec![Arc::new(algorithm.clone())]),
        &claims,
        message,
    );
    assert_eq!(0, algorithm.0.load(Ordering::SeqCst));
}

#[rstest]
fn testItAcceptsAProofSignedWithAnRsaKeyOfTheSizeClientsGenerate() {
    let proof = create_proof_of(&rsa_jwk(), &PhpArray::new(), &php_array!["alg" => "RS256"]);

    check(
        &create_rsa_constraint(),
        &request_with(&proof),
        &claims_bound_to(rsa_jwk().all()),
    )
    .unwrap();
}

/// `$first.str_repeat("\xa5", $times)."\x01"`, in base64url.
fn modulus(first: &[u8], times: usize) -> String {
    let mut modulus = first.to_vec();
    modulus.extend(std::iter::repeat_n(0xa5, times));
    modulus.push(1);
    base64url_encode(&modulus)
}

fn rsa_key(n: &str, e: &str) -> PhpArray {
    php_array!["kty" => "RSA", "n" => n, "e" => e]
}

fn assert_rsa_key_refused(key: &PhpArray, message: &str) {
    assert_refused_by(
        &create_rsa_constraint(),
        &request_with(&create_unsigned_proof(key)),
        &claims_bound_to(key),
        message,
    );
}

/// The proof carries no valid signature: an RSA key of an accepted size gets
/// as far as having it checked.
#[rstest]
#[case::modulus_of_2048_bits_the_smallest(&modulus(b"\x80", 254), b"\x01\x00\x01")]
#[case::modulus_of_4096_bits_the_largest(&modulus(b"\xff", 510), b"\x01\x00\x01")]
#[case::a_leading_zero_byte(&modulus(b"\x00\x80", 254), b"\x00\x01\x00\x01")]
#[case::an_exponent_of_3(&modulus(b"\x80", 254), b"\x03")]
#[case::an_exponent_of_65535(&modulus(b"\x80", 254), b"\xff\xff")]
#[case::an_exponent_of_33_bits_the_largest(&modulus(b"\x80", 254), b"\x01\xff\xff\xff\xff")]
fn testItVerifiesTheSignatureWithAnRsaKeyOfAnAcceptedSize(
    #[case] modulus: &str,
    #[case] exponent: &[u8],
) {
    assert_rsa_key_refused(
        &rsa_key(modulus, &base64url_encode(exponent)),
        "not signed by the key it carries",
    );
}

const WRONG_EXPONENT: &str = "must be odd, greater than 1 and at most 33 bits long";

/// The key is checked whatever the algorithm, RSASSA-PSS verifying in PHP at a
/// cost the size of the key sets.
#[rstest]
#[case::a_modulus_of_2047_bits(rsa_key(&modulus(b"\x7f", 254), "AQAB"), "has a modulus of 2047 bits")]
#[case::a_modulus_of_4097_bits(rsa_key(&modulus(b"\x01", 511), "AQAB"), "has a modulus of 4097 bits")]
#[case::a_modulus_of_16384_bits(rsa_key(&modulus(b"\xff", 2046), "AQAB"), "has a modulus of 16384 bits")]
#[case::an_exponent_of_34_bits(
    rsa_key(&modulus(b"\x80", 254), &base64url_encode(b"\x02\x00\x00\x00\x01")),
    WRONG_EXPONENT
)]
#[case::an_exponent_of_64_bits(
    rsa_key(&modulus(b"\x80", 254), &base64url_encode(&[0xff; 8])),
    WRONG_EXPONENT
)]
#[case::an_even_exponent(
    rsa_key(&modulus(b"\x80", 254), &base64url_encode(b"\x01\x00\x00")),
    WRONG_EXPONENT
)]
#[case::an_exponent_of_1(
    rsa_key(&modulus(b"\x80", 254), &base64url_encode(b"\x01")),
    WRONG_EXPONENT
)]
#[case::no_modulus(php_array!["kty" => "RSA", "e" => "AQAB"], "cannot be read")]
#[case::a_modulus_that_is_not_base64url(
    rsa_key(&format!("!{}", modulus(b"\x80", 254)), "AQAB"),
    "cannot be read"
)]
#[case::a_modulus_of_zeros(rsa_key("AAAA", "AQAB"), "cannot be read")]
#[case::no_exponent(
    php_array!["kty" => "RSA", "n" => modulus(b"\x80", 254)],
    "cannot be read"
)]
fn testItRefusesAProofCarryingAnRsaKeyClientsDoNotGenerate(
    #[case] key: PhpArray,
    #[case] message: &str,
) {
    assert_rsa_key_refused(&key, message);
}

fn dpop_challenge(algorithms: &str) -> Challenge {
    Challenge {
        scheme: "DPoP".to_owned(),
        parameters: php_array!["algs" => algorithms],
    }
}

#[rstest]
fn testItAcceptsRsassaPssWithGmpOrBcMath() {
    let constraint = constraint_with(vec![Arc::new(Es256), Arc::new(Ps256)]);

    assert_eq!(
        dpop_challenge("ES256 PS256"),
        constraint.get_challenge(None)
    );
}

#[rstest]
fn testTheChallengeNamesTheSchemeAndTheAlgorithmsAProofMayBeSignedWith() {
    let constraint = constraint_with(vec![Arc::new(Es256), Arc::new(Rs256)]);

    assert_eq!(
        dpop_challenge("ES256 RS256"),
        constraint.get_challenge(None)
    );
}

#[rstest]
fn testTheChallengeTellsAnInvalidProofFromAnInvalidToken() {
    let constraint = create_constraint();

    let invalid_proof = constraint.get_challenge(Some(&invalid_dpop_proof("", None)));
    assert_eq!(
        "invalid_dpop_proof",
        string_at(&invalid_proof.parameters, "error")
    );
    let invalid_token = constraint.get_challenge(Some(&Error::new(Class::BadCredentials, "")));
    assert!(!invalid_token.parameters.contains_key(&Key::from("error")));
}

#[rstest]
fn testItRequiresTrustedHosts() {
    let request = request_with(&create_proof(&PhpArray::new()));

    let e = create_constraint()
        .check(&request, ACCESS_TOKEN, &bound())
        .unwrap_err();

    assert!(instance_of(&*e, "LogicException"), "{e:?}");
    assert!(
        message_of(&*e)
            .to_string_lossy()
            .contains("DPoP authentication requires trusted hosts to be configured")
    );
}
