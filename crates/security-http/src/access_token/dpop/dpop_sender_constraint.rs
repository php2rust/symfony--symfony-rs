//! Port of Symfony\Component\Security\Http\AccessToken\Dpop\DpopSenderConstraint.php:
//! checks the `DPoP` proof of a request against the key that its access token is
//! bound to (RFC 9449, Section 7.1).
//!
//! The signature is verified with a key that the request brings, at a cost that
//! key sets. It is therefore verified only once the token is known to be bound
//! to that key, and an RSA key is accepted only with a modulus of 2048 to 4096
//! bits and an odd public exponent of at most 33 bits.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Dpop/DpopSenderConstraint.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_cache::CacheItemPoolInterface;
use psr_log::{ContextValue, LoggerInterface};
use sha2::Digest as _;
use symfony_clock::PsrClockInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use super::exception::{INVALID_DPOP_PROOF_EXCEPTION, invalid_dpop_proof};
use crate::access_token::oidc::jose::{
    AlgorithmManager, Jwk, JwkSet, Jws, JwsVerifier, base64url_decode, base64url_encode,
};
use crate::access_token::{Challenge, SenderConstraintInterface};
use crate::authenticator::oidc::oidc_token_refresher::string;
use crate::oidc::oidc_ended_sessions::FlagCache;
use crate::oidc::{invalid_argument, logic, now, xxh128};
use crate::util::hash_equals;

/// The header that a proof travels in (RFC 9449, Section 4.1).
const HEADER: &str = "DPoP";

/// The `typ` that tells a proof from every other JWT that a client signs
/// (Section 4.2).
const TYPE: &str = "dpop+jwt";

/// The authentication scheme of a DPoP-bound access token (Section 7.1).
const SCHEME: &str = "DPoP";

/// What the private half of a key holds, and the single member of a
/// symmetric key (RFC 7518, Section 6).
const PRIVATE_MEMBERS: [&str; 9] = ["d", "p", "q", "dp", "dq", "qi", "oth", "k", "priv"];

const MIN_RSA_MODULUS_BITS: usize = 2048;
const MAX_RSA_MODULUS_BITS: usize = 4096;
const MAX_RSA_PUBLIC_EXPONENT_BITS: usize = 33;

const UNREADABLE_KEY: &str =
    "The key the DPoP proof carries cannot be read (RFC 9449, Section 4.2).";

/// `final class DpopSenderConstraint implements SenderConstraintInterface`.
pub struct DpopSenderConstraint {
    algorithms: AlgorithmManager,
    proof_replay_cache: Box<dyn FlagCache>,
    clock: Option<Arc<dyn PsrClockInterface>>,
    proof_lifetime: i64,
    allowed_time_drift: i64,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl DpopSenderConstraint {
    /// `new DpopSenderConstraint($algorithms, $proofReplayCache, $clock,
    /// $proofLifetime, $allowedTimeDrift, $logger)`; PHP's defaults are 60
    /// and 5 seconds.
    ///
    /// The cache remembers the `jti` of a proof for as long as the proof
    /// stands: resource servers that share a deployment share this pool.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a lifetime that is not positive, or a
    /// negative time drift.
    pub fn new(
        algorithms: AlgorithmManager,
        proof_replay_cache: impl CacheItemPoolInterface + 'static,
        clock: Option<Arc<dyn PsrClockInterface>>,
        proof_lifetime: i64,
        allowed_time_drift: i64,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self, Error> {
        const METHOD: &str = "Symfony\\Component\\Security\\Http\\AccessToken\\Dpop\\DpopSenderConstraint::__construct";
        if proof_lifetime < 1 {
            return Err(invalid_argument(format!(
                "The \"$proofLifetime\" argument of \"{METHOD}()\" must be a positive number of seconds."
            )));
        }
        if allowed_time_drift < 0 {
            return Err(invalid_argument(format!(
                "The \"$allowedTimeDrift\" argument of \"{METHOD}()\" cannot be negative."
            )));
        }

        Ok(Self {
            algorithms,
            proof_replay_cache: Box::new(proof_replay_cache),
            clock,
            proof_lifetime,
            allowed_time_drift,
            logger,
        })
    }

    /// `checkProof($request, $accessToken, $claims)`.
    fn check_proof(
        &self,
        request: &mut Request,
        access_token: &str,
        claims: &PhpArray,
    ) -> Result<(), Throwable> {
        let (jws, (key, jkt)) = self.read_proof(request).map_err(throwable)?;

        // the binding is checked before the signature, whose cost is set by a
        // key that the request brings
        check_binding(claims, &jkt).map_err(throwable)?;

        let verified = JwsVerifier::new(self.algorithms.clone())
            .verify(&jws, &JwkSet::new(vec![key]))
            .map_err(|e| throwable(invalid_dpop_proof(UNREADABLE_KEY, Some(e))))?;
        if !verified {
            return Err(refused(
                "The DPoP proof is not signed by the key it carries (RFC 9449, Section 4.3).",
            ));
        }

        let payload = jws.get_payload().and_then(|payload| {
            php2rs_compatibility_tools::value::json::decode_assoc(payload.as_bytes(), 512, false)
                .ok()
        });
        let Some(Value::Array(payload)) = payload else {
            return Err(refused(
                "The payload of the DPoP proof is not a JSON object (RFC 9449, Section 4.2).",
            ));
        };

        check_request(request, &payload)?;
        let lifetime = self.check_issued_at(&payload).map_err(throwable)?;
        check_access_token_hash(&payload, access_token).map_err(throwable)?;
        self.remember_proof(&jkt, &payload, lifetime)
            .map_err(throwable)
    }

    /// The proof of the request, the key that its header carries, and the
    /// thumbprint of that key.
    fn read_proof(&self, request: &Request) -> Result<(Jws, (Jwk, String)), Error> {
        // RFC 9449, Section 4.3: a request carries one proof
        let proofs = request.headers().all_of(HEADER);
        let proof = match proofs.as_slice() {
            [Some(proof)] if !proof.is_empty() => proof,
            _ => {
                return Err(invalid_dpop_proof(
                    "A request presenting a DPoP-bound access token carries exactly one DPoP proof (RFC 9449, Section 4.3).",
                    None,
                ));
            }
        };

        let jws = Jws::unserialize(proof.as_bytes()).map_err(|e| {
            invalid_dpop_proof(
                "The DPoP proof is not a compact JWS (RFC 9449, Section 4.2).",
                Some(e),
            )
        })?;

        let header = jws.protected_header();
        if string(header.get(&Key::from("typ"))).as_deref() != Some(TYPE) {
            return Err(invalid_dpop_proof(
                "A DPoP proof is a JWT of type \"dpop+jwt\" (RFC 9449, Section 4.2).",
                None,
            ));
        }
        if !string(header.get(&Key::from("alg")))
            .is_some_and(|algorithm| self.algorithms.list().contains(&algorithm.as_str()))
        {
            return Err(invalid_dpop_proof(
                "The DPoP proof is signed with an algorithm this resource server does not accept (RFC 9449, Section 4.2).",
                None,
            ));
        }

        // a key that is not one, or one whose members do not make the pair its
        // "kty" announces, is a refusal of the proof and not an error of this
        // resource server
        let values = public_key_of(header)?;
        let key = Jwk::new(values)
            .and_then(|key| key.thumbprint().map(|jkt| (key, jkt)))
            .map_err(|e| invalid_dpop_proof(UNREADABLE_KEY, Some(e)))?;

        Ok((jws, key))
    }

    /// `checkIssuedAt($payload)`: how long the proof still stands, in
    /// seconds. RFC 7519, Section 2 makes a `NumericDate` a number, which a
    /// client may well send with a fraction.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "PHP compares an integer and a float as floats, and casts once the window bounds the value"
    )]
    fn check_issued_at(&self, payload: &PhpArray) -> Result<i64, Error> {
        let now = now(self.clock.as_ref());
        let window = self.proof_lifetime.saturating_add(self.allowed_time_drift);
        let latest = now.saturating_add(self.allowed_time_drift);
        let (is_late, is_expired, issued_at) = match payload.get(&Key::from("iat")) {
            Some(Value::Int(issued_at)) => (
                *issued_at > latest,
                issued_at.saturating_add(window) <= now,
                *issued_at,
            ),
            Some(Value::Float(issued_at)) => (
                *issued_at > latest as f64,
                *issued_at + window as f64 <= now as f64,
                issued_at.ceil() as i64,
            ),
            _ => {
                return Err(invalid_dpop_proof(
                    "The DPoP proof carries no \"iat\" (RFC 9449, Section 4.2).",
                    None,
                ));
            }
        };

        if is_late {
            return Err(invalid_dpop_proof(
                "The DPoP proof was made later than the request that carries it (RFC 9449, Section 4.3).",
                None,
            ));
        }
        if is_expired {
            return Err(invalid_dpop_proof(
                "The DPoP proof is older than this resource server accepts (RFC 9449, Section 4.3).",
                None,
            ));
        }

        Ok(issued_at.saturating_add(window).saturating_sub(now))
    }

    /// `rememberProof($jkt, $payload, $lifetime)`: a proof is used once (RFC
    /// 9449, Section 11.1). A proof that could not be written down is
    /// refused.
    fn remember_proof(&self, jkt: &str, payload: &PhpArray, lifetime: i64) -> Result<(), Error> {
        let Some(Value::String(identifier)) = payload
            .get(&Key::from("jti"))
            .filter(|jti| string(Some(jti)).is_some())
        else {
            return Err(invalid_dpop_proof(
                "The DPoP proof carries no \"jti\" (RFC 9449, Section 4.2).",
                None,
            ));
        };

        let key = format!(
            "dpop.{}",
            xxh128(&[jkt.as_bytes(), b".", identifier.as_bytes()].concat())
        );
        if self.proof_replay_cache.is_set(&key)? {
            return Err(invalid_dpop_proof(
                "The DPoP proof was presented before (RFC 9449, Section 11.1).",
                None,
            ));
        }
        if !self.proof_replay_cache.set_flag(&key, lifetime)? {
            return Err(invalid_dpop_proof(
                "The DPoP proof could not be remembered, so a second presentation of it could not be told from this one (RFC 9449, Section 11.1).",
                None,
            ));
        }

        Ok(())
    }
}

fn throwable(e: Error) -> Throwable {
    Arc::new(e)
}

fn refused(message: &str) -> Throwable {
    throwable(invalid_dpop_proof(message, None))
}

/// `$exception instanceof InvalidDpopProofException`.
fn is_invalid_proof(exception: &Error) -> bool {
    exception.class.name() == INVALID_DPOP_PROOF_EXCEPTION
}

impl SenderConstraintInterface for DpopSenderConstraint {
    fn check(
        &self,
        request: &RequestHandle,
        access_token: &str,
        claims: &PhpArray,
    ) -> Result<(), Throwable> {
        if Request::get_trusted_hosts().is_empty() {
            return Err(Arc::new(logic(
                "DPoP authentication requires trusted hosts to be configured to prevent host header injection; configure the \"framework.trusted_hosts\" option or call \"Request::setTrustedHosts()\".",
            )));
        }

        request
            .with_mut(|request| self.check_proof(request, access_token, claims))
            .inspect_err(|e| {
                if let Some(e) = e.downcast_ref::<Error>().filter(|e| is_invalid_proof(e))
                    && let Some(logger) = &self.logger
                {
                    logger.debug(
                        "The DPoP proof of the request was refused.",
                        vec![("error".to_owned(), ContextValue::from(e.message.as_str()))],
                    );
                }
            })
    }

    /// `invalid_dpop_proof` describes the proof, and `invalid_token` the
    /// token: a client that can tell the two apart knows whether to sign
    /// another proof or to get another token (Section 7.1).
    fn get_challenge(&self, exception: Option<&Error>) -> Challenge {
        let mut parameters = PhpArray::new();
        parameters.insert("algs", Value::from(self.algorithms.list().join(" ")));
        if exception.is_some_and(is_invalid_proof) {
            parameters.insert("error", Value::from("invalid_dpop_proof"));
        }

        Challenge {
            scheme: SCHEME.to_owned(),
            parameters,
        }
    }
}

/// `checkBinding($claims, $jkt)` (RFC 9449, Section 7.1).
fn check_binding(claims: &PhpArray, jkt: &str) -> Result<(), Error> {
    let bound = match claims.get(&Key::from("cnf")) {
        Some(Value::Array(confirmation)) => string(confirmation.get(&Key::from("jkt"))),
        _ => None,
    };
    let Some(bound) = bound else {
        return Err(Error::new(
            Class::BadCredentials,
            "The access token is not bound to a key (RFC 9449, Section 7.1).",
        ));
    };
    if !hash_equals(bound.as_bytes(), jkt.as_bytes()) {
        return Err(Error::new(
            Class::BadCredentials,
            "The access token is bound to another key than the one the DPoP proof was signed with (RFC 9449, Section 7.1).",
        ));
    }

    Ok(())
}

/// `checkRequest($request, $payload)`: the method and the URL that the proof
/// was made for (RFC 9449, Section 4.3).
fn check_request(request: &mut Request, payload: &PhpArray) -> Result<(), Throwable> {
    let boxed = |e: symfony_http_foundation::exception::Error| -> Throwable { Arc::new(e) };
    let is_same = |value: Option<&Value>, expected: &[u8]| matches!(value, Some(Value::String(value)) if value.as_bytes() == expected);

    let method = request.get_method().map_err(boxed)?;
    if !is_same(payload.get(&Key::from("htm")), method.as_bytes()) {
        return Err(refused(
            "The \"htm\" of the DPoP proof is not the method of this request (RFC 9449, Section 4.3).",
        ));
    }

    let mut url = request
        .get_scheme_and_http_host()
        .map_err(boxed)?
        .as_bytes()
        .to_vec();
    url.extend_from_slice(request.get_base_url().map_err(boxed)?.as_bytes());
    url.extend_from_slice(request.get_path_info().map_err(boxed)?.as_bytes());
    if !matches!(
        payload.get(&Key::from("htu")),
        Some(Value::String(htu)) if normalize_url(htu.as_bytes()) == normalize_url(&url)
    ) {
        return Err(refused(
            "The \"htu\" of the DPoP proof is not the URL of this request (RFC 9449, Section 4.3).",
        ));
    }

    Ok(())
}

/// `checkAccessTokenHash($payload, $accessToken)` (RFC 9449, Section 7.1).
fn check_access_token_hash(payload: &PhpArray, access_token: &str) -> Result<(), Error> {
    let Some(hash) = string(payload.get(&Key::from("ath"))) else {
        return Err(invalid_dpop_proof(
            "A DPoP proof presented with an access token names it in its \"ath\" (RFC 9449, Section 7.1).",
            None,
        ));
    };
    let expected = base64url_encode(&sha2::Sha256::digest(access_token.as_bytes()));
    if !hash_equals(expected.as_bytes(), hash.as_bytes()) {
        return Err(invalid_dpop_proof(
            "The \"ath\" of the DPoP proof is not the access token this request presents (RFC 9449, Section 7.1).",
            None,
        ));
    }

    Ok(())
}

/// `publicKeyOf($header)`: a key that carries private material is refused
/// rather than stripped of it (RFC 9449, Section 4.2).
fn public_key_of(header: &PhpArray) -> Result<PhpArray, Error> {
    let key = match header.get(&Key::from("jwk")) {
        Some(Value::Array(key)) if !key.is_empty() => key,
        _ => {
            return Err(invalid_dpop_proof(
                "The DPoP proof carries no public key in its header (RFC 9449, Section 4.2).",
                None,
            ));
        }
    };
    if PRIVATE_MEMBERS
        .iter()
        .any(|member| key.get(&Key::from(*member)).is_some())
    {
        return Err(invalid_dpop_proof(
            "The key the DPoP proof carries is not a public key (RFC 9449, Section 4.3).",
            None,
        ));
    }

    if string(key.get(&Key::from("kty"))).as_deref() == Some("RSA") {
        check_rsa_key_size(key)?;
    }

    Ok(key.clone())
}

/// `checkRsaKeySize($key)`: refuses an RSA key of another size than the ones
/// that clients generate, before anything is computed with it.
fn check_rsa_key_size(key: &PhpArray) -> Result<(), Error> {
    let number = |name: &str| -> Vec<u8> {
        match key.get(&Key::from(name)) {
            Some(Value::String(value)) => base64url_decode(value.as_bytes())
                .unwrap_or_default()
                .into_iter()
                .skip_while(|byte| *byte == 0)
                .collect(),
            _ => Vec::new(),
        }
    };
    let modulus = number("n");
    let exponent = number("e");
    let (Some(first), Some(first_of_exponent), Some(last)) =
        (modulus.first(), exponent.first(), exponent.last())
    else {
        return Err(invalid_dpop_proof(UNREADABLE_KEY, None));
    };

    let bits = bit_length(modulus.len(), *first);
    if !(MIN_RSA_MODULUS_BITS..=MAX_RSA_MODULUS_BITS).contains(&bits) {
        return Err(invalid_dpop_proof(
            &format!(
                "The RSA key the DPoP proof carries has a modulus of {bits} bits, and this resource server accepts {MIN_RSA_MODULUS_BITS} to {MAX_RSA_MODULUS_BITS} (RFC 7518, Section 3.3)."
            ),
            None,
        ));
    }

    // an even exponent or 1 makes no RSA key
    if bit_length(exponent.len(), *first_of_exponent) > MAX_RSA_PUBLIC_EXPONENT_BITS
        || last & 1 == 0
        || exponent == [1]
    {
        return Err(invalid_dpop_proof(
            &format!(
                "The public exponent of the RSA key the DPoP proof carries must be odd, greater than 1 and at most {MAX_RSA_PUBLIC_EXPONENT_BITS} bits long."
            ),
            None,
        ));
    }

    Ok(())
}

/// `bitLength($number)` of a big-endian number without leading zero bytes.
const fn bit_length(length: usize, first: u8) -> usize {
    8 * length - first.leading_zeros() as usize
}

/// `normalizeUrl($url)`: the URL without its query and its fragment, its
/// scheme and host in small letters, without the port that the scheme
/// implies.
fn normalize_url(url: &[u8]) -> Vec<u8> {
    // `strstr($url, $end, true) ?: $url`
    let before = |url: &[u8], end: u8| -> Vec<u8> {
        url.iter()
            .position(|byte| *byte == end)
            .map(|at| &url[..at])
            .filter(|url| !url.is_empty() && *url != b"0")
            .unwrap_or(url)
            .to_vec()
    };
    let url = before(&before(url, b'#'), b'?');
    let Some(parts) = php2rs_compatibility_tools::value::url::parse_url(&url) else {
        return url;
    };

    let scheme = parts
        .scheme
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let port = parts
        .port
        .filter(|port| !matches!((scheme.as_slice(), *port), (b"https", 443) | (b"http", 80)));

    let mut normalized = scheme;
    normalized.extend_from_slice(b"://");
    normalized.extend(
        parts
            .host
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase(),
    );
    if let Some(port) = port {
        normalized.extend_from_slice(format!(":{port}").as_bytes());
    }
    normalized.extend_from_slice(parts.path.as_deref().unwrap_or_default());

    normalized
}
