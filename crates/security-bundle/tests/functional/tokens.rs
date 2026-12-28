//! The signed tokens and the mocked `OpenID` provider of the OIDC tests
//! (`AccessTokenTest::createJws()`, `OidcBackChannelLogoutTest`'s logout
//! token, `mockProvider()`), as the recorder's `Tokens` makes them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_framework_bundle::test::SharedClient as Client;
use symfony_http_client::contracts::ResponseInterface;
use symfony_http_client::dependency_injection::services::{MOCK_HTTP_CLIENT, SharedClient};
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory, Returned};
use symfony_http_client::response::JsonMockResponse;
use symfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Jwk, JwsBuilder, base64url_encode, json_encode,
};

use super::steps::set_service;

/// The public part of the provider's key.
fn public_key() -> PhpArray {
    php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4",
        "y" => "KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo",
    ]
}

/// The key that the client proves its possession of.
fn dpop_public_key() -> PhpArray {
    php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "WVnRsXoNEpNEzsNLkmDjaEtKkhpcP-KkihslW781L-I",
        "y" => "2KbDKglsg62x9FWBk740sp1etkmwoD_Dv416SQG3_mA",
    ]
}

/// `$array + [$key => $value]`.
fn with(mut array: PhpArray, key: &str, value: impl Into<Value>) -> PhpArray {
    array.insert(key, value.into());
    array
}

/// The compact JWS of the claims, signed with ES256.
fn sign(claims: PhpArray, header: PhpArray, key: PhpArray) -> String {
    let key = Jwk::new(key).expect("a key");
    JwsBuilder::new(AlgorithmManager::new(vec![Arc::new(Es256)]))
        .with_payload(json_encode(&Value::Array(claims)).expect("JSON"))
        .sign(&key, with(header, "alg", "ES256"))
        .expect("a signature")
        .serialize()
}

/// A JWS of the provider.
pub fn jws(claims: PhpArray, header: PhpArray) -> String {
    let key = with(
        public_key(),
        "d",
        "iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220",
    );
    sign(claims, header, key)
}

/// `time()`.
pub fn time() -> i64 {
    php2rs_compatibility_tools::value::clock::time()
}

/// The headers of a GET request to `http://localhost/foo` with a token
/// that is bound to the `DPoP` key, and its proof.
pub fn dpop_server(scheme: &str) -> PhpArray {
    let time = time();
    let thumbprint = Jwk::new(dpop_public_key())
        .and_then(|key| key.thumbprint())
        .expect("a thumbprint");
    let token = jws(
        php_array![
            "iat" => time - 1,
            "nbf" => time - 1,
            "exp" => time + 3600,
            "iss" => "https://www.example.com",
            "aud" => "Symfony OIDC",
            "sub" => "e21bf182-1538-406e-8ccb-e25a17aba39f",
            "username" => "dunglas",
            "cnf" => php_array!["jkt" => thumbprint],
        ],
        php_array!["typ" => "at+jwt"],
    );
    let proof = sign(
        php_array![
            "jti" => "a-unique-proof-identifier",
            "htm" => "GET",
            "htu" => "http://localhost/foo",
            "iat" => time,
            "ath" => base64url_encode(&sha256(token.as_bytes())),
        ],
        php_array!["typ" => "dpop+jwt", "jwk" => dpop_public_key()],
        with(
            dpop_public_key(),
            "d",
            "dYp0PmjMg_xzq-J3Srfzpghejc38uVOaoOOHQXgEhpw",
        ),
    );
    php_array!["HTTP_AUTHORIZATION" => format!("{scheme} {token}"), "HTTP_DPOP" => proof]
}

/// `hash('sha256', $data, true)`.
fn sha256(data: &[u8]) -> Vec<u8> {
    use sha2::{Digest as _, Sha256};
    Sha256::digest(data).to_vec()
}

/// The provider's logout token for the session `sid`.
pub fn logout_token(sid: &str) -> String {
    let time = time();
    jws(
        php_array![
            "iss" => "https://accounts.example.com",
            "aud" => "client_id",
            "iat" => time,
            "exp" => time + 120,
            "jti" => "a-unique-logout-identifier",
            "events" => php_array![
                "http://schemas.openid.net/event/backchannel-logout" => Value::new_object(
                    php2rs_compatibility_tools::value::object::StdClass::default()
                ),
            ],
            "sid" => sid,
        ],
        php_array!["kid" => "signing-key", "typ" => "logout+jwt"],
    )
}

/// `mockProvider($client, $tokenResponse, $status)`: the provider's
/// endpoints as the `HttpClientInterface` service.
pub fn mock_provider(client: &Client, token_response: PhpArray, status: i64) {
    let factory = ResponseFactory::callback(move |_, url, _| {
        let url = String::from_utf8_lossy(url);
        let (body, info) = if url.contains("/.well-known/openid-configuration") {
            let configuration = php_array![
                "issuer" => "https://accounts.example.com",
                "authorization_endpoint" => "https://accounts.example.com/authorize",
                "token_endpoint" => "https://accounts.example.com/token",
                "userinfo_endpoint" => "https://accounts.example.com/userinfo",
                "jwks_uri" => "https://accounts.example.com/jwks",
            ];
            (configuration, PhpArray::new())
        } else if url.ends_with("/jwks") {
            let mut key = public_key();
            for (name, value) in [("kid", "signing-key"), ("use", "sig"), ("alg", "ES256")] {
                key.insert(name, value.into());
            }
            (
                php_array!["keys" => php_array![Value::Array(key)]],
                PhpArray::new(),
            )
        } else {
            (token_response.clone(), php_array!["http_code" => status])
        };
        let response: Arc<dyn ResponseInterface> =
            JsonMockResponse::new(&Value::Array(body), info)?;
        Ok(Returned::Response(response))
    });
    set_service(
        client,
        "Symfony\\Contracts\\HttpClient\\HttpClientInterface",
        SharedClient::new(
            MOCK_HTTP_CLIENT,
            MockHttpClient::with_factory(factory),
            None,
        )
        .to_value(),
    );
}
