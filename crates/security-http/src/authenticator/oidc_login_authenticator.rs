//! Port of Symfony\Component\Security\Http\Authenticator\OidcLoginAuthenticator.php:
//! the authenticator of the `OpenID` Connect authorization code flow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/OidcLoginAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use sha2::Digest as _;
use symfony_clock::PsrClockInterface;
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_method::UNSPECIFIED;
use symfony_security_core::authentication::token::TokenRef;

use super::debug::UnsupportedReasons;
use super::form_login_authenticator::{UserProviderRef, loader_of, path_mismatch};
use super::oidc::oidc_id_token::is_numeric;
use super::oidc::oidc_token_refresher::{attribute, expires_at, string};
use super::oidc::{OidcClientInterface, OidcIdToken, OidcSignatureVerifier};
use super::passport::Passport;
use super::passport::badge::UserBadge;
use super::token::PostAuthenticationToken;
use crate::access_token::oidc::jose::base64url_encode;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::entry_point::{AuthenticationEntryPointInterface, ReAuthenticationEntryPointInterface};
use crate::event::OidcAuthorizationRequestEvent;
use crate::http_utils::HttpUtils;
use crate::oauth2::dpop::DpopProofFactory;
use crate::oidc::oidc_back_channel_logout::issuer_of;
use crate::oidc::{
    OidcDiscovery, authentication, bin2hex, invalid_argument, logic, now, random_bytes, with_query,
};
use crate::util::hash_equals;

/// `OidcLoginAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\OidcLoginAuthenticator";

const MAX_CONCURRENT_ATTEMPTS: usize = 5;

/// The parameters of the authorization request that the authenticator
/// computes itself, so that no configuration can weaken them.
const MANAGED_PARAMS: [&str; 10] = [
    "response_type",
    "client_id",
    "redirect_uri",
    "scope",
    "state",
    "nonce",
    "code_challenge",
    "code_challenge_method",
    "max_age",
    "dpop_jkt",
];

/// The arguments of `new OidcLoginAuthenticator(...)`.
pub struct OidcLoginAuthenticatorArguments {
    /// `$httpUtils`.
    pub http_utils: Arc<HttpUtils>,
    /// `$userProvider`.
    pub user_provider: UserProviderRef,
    /// `$oidcClient`.
    pub oidc_client: Arc<dyn OidcClientInterface>,
    /// `$discovery`.
    pub discovery: Arc<OidcDiscovery>,
    /// `$idToken`.
    pub id_token: Arc<OidcIdToken>,
    /// `$clientId`.
    pub client_id: String,
    /// `$successHandler`.
    pub success_handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
    /// `$failureHandler`.
    pub failure_handler: Arc<dyn AuthenticationFailureHandlerInterface>,
    /// `$options`.
    pub options: PhpArray,
    /// `$authorizationParams`: additional parameters of the authorization
    /// request, such as `prompt` or `ui_locales`.
    pub authorization_params: Vec<(String, String)>,
    /// `$signatureVerifier`: verifies the signature of the ID token, or
    /// `None` to decode the token without verifying it.
    pub signature_verifier: Option<Arc<OidcSignatureVerifier>>,
    /// `$clock`.
    pub clock: Option<Arc<dyn PsrClockInterface>>,
    /// `$eventDispatcher`: gets an `OidcAuthorizationRequestEvent` before
    /// the user is redirected to the provider.
    pub event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    /// `$dpopProofFactory`.
    pub dpop_proof_factory: Option<Arc<DpopProofFactory>>,
}

/// `final class OidcLoginAuthenticator`.
pub struct OidcLoginAuthenticator {
    arguments: OidcLoginAuthenticatorArguments,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

/// `array_keys(array_intersect_key($params, array_flip(self::MANAGED_PARAMS)))`.
fn managed(params: &[(String, String)]) -> Vec<&str> {
    params
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| MANAGED_PARAMS.contains(name))
        .collect()
}

/// What `authenticate()` reads from the callback request.
struct Callback {
    state: String,
    code: String,
    iss: String,
    error: String,
    error_description: String,
}

impl Callback {
    /// `form_post` has the provider post the response to the `check_path`,
    /// the default `query` mode puts it in the redirect.
    fn read(request: &mut Request) -> Result<Self, Throwable> {
        let is_post = request.is_method("POST").map_err(boxed)?;
        let bag = if is_post {
            request.request()
        } else {
            request.query()
        };
        let get = |name: &str| {
            bag.get_string(name, "")
                .map(|value| value.to_string_lossy().into_owned())
                .map_err(boxed)
        };

        Ok(Self {
            state: get("state")?,
            code: get("code")?,
            iss: get("iss")?,
            error: get("error")?,
            error_description: get("error_description")?,
        })
    }
}

/// A pending login, as the session holds it.
struct Attempt {
    nonce: String,
    code_verifier: Option<String>,
    redirect_uri: String,
}

impl OidcLoginAuthenticator {
    /// `new OidcLoginAuthenticator(...)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown PKCE method, or an
    /// authorization parameter that the authenticator manages itself.
    pub fn new(mut arguments: OidcLoginAuthenticatorArguments) -> Result<Self, Error> {
        let mut options = php_array![
            "check_path" => "/oidc/callback",
            "firewall_name" => "main",
            "scope" => php_array!["openid"],
            "pkce_enabled" => true,
            "pkce_method" => "S256",
            "user_data_source" => "userinfo",
            "user_identifier_claim" => "sub",
        ];
        for (key, value) in &arguments.options {
            options.insert(key.clone(), value.clone());
        }
        arguments.options = options;
        let authenticator = Self { arguments };

        let method = authenticator.string_option("pkce_method");
        if method != "S256" && method != "plain" {
            return Err(invalid_argument(format!(
                "Invalid PKCE method \"{method}\": RFC 7636 defines \"S256\" and \"plain\" only."
            )));
        }

        let managed = managed(&authenticator.arguments.authorization_params);
        if !managed.is_empty() {
            return Err(invalid_argument(format!(
                "The authorization request parameter(s) \"{}\" are managed by the authenticator and cannot be set through $authorizationParams.",
                managed.join("\", \"")
            )));
        }

        Ok(authenticator)
    }

    fn option(&self, name: &str) -> &Value {
        self.arguments
            .options
            .get(&Key::from(name))
            .unwrap_or(&Value::Null)
    }

    fn string_option(&self, name: &str) -> String {
        self.option(name)
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    fn max_age(&self) -> Option<i64> {
        Some(self.option("max_age"))
            .filter(|max_age| !max_age.is_null())
            .map(php2rs_compatibility_tools::value::ops::to_int)
    }

    /// `startAuthorizationRequest($request, $forcedParams)`: the forced
    /// parameters are applied after the configured ones and after the event,
    /// so that neither can drop them.
    fn start_authorization_request(
        &self,
        request: &RequestHandle,
        forced_params: Vec<(&str, Value)>,
    ) -> Result<Response, Throwable> {
        let arguments = &self.arguments;
        self.check_public_client().map_err(security)?;

        let session = get_session(request)?;
        let prefix = self.get_session_prefix();

        // both resolved before anything is stored in the session, so that a
        // provider announcing no usable authorization endpoint, or a
        // "check_path" given as a route name with no URL generator to resolve
        // it, does not leave any attempt behind
        let authorization_endpoint = arguments
            .discovery
            .get_secure_endpoint("authorization_endpoint")
            .map_err(security)?;
        let redirect_uri = request
            .with_mut(|r| {
                arguments
                    .http_utils
                    .generate_uri(r, self.string_option("check_path").as_bytes())
            })?
            .to_string_lossy()
            .into_owned();

        let state = bin2hex(&random_bytes(32).map_err(security)?);
        // 256 bits of entropy, base64url-encoded to 43 characters: longer
        // values are known not to be accepted by every provider
        let nonce = base64url_encode(&random_bytes(32).map_err(security)?);

        let mut params = php_array![
            "response_type" => "code",
            "client_id" => arguments.client_id.as_str(),
            "redirect_uri" => redirect_uri.as_str(),
            "scope" => self.get_scopes().join(" "),
            "state" => state.as_str(),
            "nonce" => nonce.as_str(),
        ];

        let code_verifier = if self.option("pkce_enabled").is_truthy() {
            // a 32-byte verifier, hex-encoded to 64 characters (RFC 7636,
            // Appendix B)
            let verifier = bin2hex(&random_bytes(32).map_err(security)?);
            params.insert(
                "code_challenge",
                Value::from(self.derive_code_challenge(&verifier)),
            );
            params.insert(
                "code_challenge_method",
                Value::from(self.string_option("pkce_method")),
            );
            Some(verifier)
        } else {
            None
        };

        if !self.option("max_age").is_null() {
            params.insert("max_age", Value::from(self.string_option("max_age")));
        }

        // RFC 9449, Section 10: the code is bound to the key before it exists,
        // so that a code stolen from the redirect cannot be exchanged by
        // whoever does not hold it
        if let Some(factory) = &arguments.dpop_proof_factory {
            params.insert(
                "dpop_jkt",
                Value::from(factory.get_key_thumbprint().map_err(security)?),
            );
        }

        for (name, value) in self.extra_params(request)? {
            let name = Key::from_bytes(name.as_bytes());
            if params.get(&name).is_none() {
                params.insert(name, Value::from(value));
            }
        }

        // applied after the event on purpose: a listener answering with
        // "prompt=none", or simply dropping the key, would otherwise turn a
        // re-authentication into a silent no-op
        for (name, value) in forced_params {
            params.insert(name, value);
        }

        // each pending attempt lives under its own session key, carrying the
        // state, so that concurrent logins started from several tabs write
        // distinct entries; the count is capped, oldest attempts dropped first,
        // so that an unauthenticated visitor cannot grow the session unbounded
        let attempt_keys = self.get_attempt_keys(&*session)?;
        let dropped = (attempt_keys.len() + 1).saturating_sub(MAX_CONCURRENT_ATTEMPTS);
        for key in attempt_keys.iter().take(dropped) {
            session.remove(key).map_err(boxed)?;
        }

        session
            .set(
                &format!("{prefix}attempt.{state}"),
                Value::Array(php_array![
                    "nonce" => nonce,
                    "code_verifier" => code_verifier.map_or(Value::Null, Value::from),
                    "redirect_uri" => redirect_uri,
                ]),
            )
            .map_err(boxed)?;

        RedirectResponse::new(
            with_query(&authorization_endpoint, &params),
            302,
            Vec::<(&str, &str)>::new(),
        )
        .map(Response::from)
        .map_err(boxed)
    }

    /// The configured parameters of the authorization request, after the
    /// listeners of `OidcAuthorizationRequestEvent`.
    fn extra_params(&self, request: &RequestHandle) -> Result<Vec<(String, String)>, Throwable> {
        let params = self.arguments.authorization_params.clone();
        let Some(dispatcher) = &self.arguments.event_dispatcher else {
            return Ok(params);
        };

        let mut event = OidcAuthorizationRequestEvent::new(
            request.clone(),
            self.string_option("firewall_name"),
            params,
        );
        dispatcher.dispatch(&mut event, None).map_err(Arc::from)?;
        let params = event.get_params().to_vec();

        let managed = managed(&params);
        if !managed.is_empty() {
            return Err(security(logic(format!(
                "A listener of \"{}\" set the authorization request parameter(s) \"{}\", which the authenticator manages and does not take from a listener.",
                OidcAuthorizationRequestEvent::CLASS,
                managed.join("\", \"")
            ))));
        }

        Ok(params)
    }

    /// Finds the pending attempt that the `state` names, and consumes it.
    fn take_attempt(
        &self,
        session: &dyn SessionInterface,
        state: &str,
    ) -> Result<Value, Throwable> {
        let invalid = || security(authentication("Invalid OIDC state parameter."));

        // the "state" is validated first: an unauthenticated request would
        // otherwise get an attacker-supplied "error_description" stored in the
        // session, through the exception that the failure handler keeps there
        if state.is_empty() {
            return Err(invalid());
        }

        // the attempt is looked up with hash_equals() over the stored keys, so
        // the attacker-supplied value is never used as a session key, and an
        // unknown state fails with the same message as an empty session
        let expected_key = format!("{}attempt.{state}", self.get_session_prefix());
        let matched_key = self
            .get_attempt_keys(session)?
            .into_iter()
            .find(|key| hash_equals(key.as_bytes(), expected_key.as_bytes()))
            .ok_or_else(invalid)?;

        // consumed right away, whatever the outcome: a replayed callback fails
        // on the state check, and the other pending attempts survive
        let attempt = session.get(&matched_key, Value::Null).map_err(boxed)?;
        session.remove(&matched_key).map_err(boxed)?;

        Ok(attempt)
    }

    /// The checks of what the pending attempt holds.
    fn check_attempt(&self, attempt: &Value) -> Result<Attempt, Error> {
        let get = |name: &str| match attempt {
            Value::Array(attempt) => string(attempt.get(&Key::from(name))),
            _ => None,
        };

        // the nonce is mandatory in this flow: requiring it here means the
        // check of the "nonce" claim in the ID token can never be skipped
        let nonce = get("nonce").ok_or_else(|| authentication("Missing OIDC nonce in session."))?;

        // same for the PKCE verifier when PKCE is enabled: exchanging the code
        // without it would downgrade PKCE
        let code_verifier = get("code_verifier");
        if self.option("pkce_enabled").is_truthy() && code_verifier.is_none() {
            return Err(authentication("Missing PKCE code verifier in session."));
        }

        // and the redirect URI resolved when the flow started: RFC 6749,
        // Section 4.1.3 requires the token request to carry the very value
        // that the authorization request used
        let redirect_uri = get("redirect_uri")
            .ok_or_else(|| authentication("Missing OIDC redirect URI in session."))?;

        Ok(Attempt {
            nonce,
            code_verifier,
            redirect_uri,
        })
    }

    /// `checkIssuerParameter($iss)`: checks the `iss` authorization response
    /// parameter of RFC 9207, which ties the callback to the provider that
    /// issued it (the mix-up attack).
    fn check_issuer_parameter(&self, iss: &str) -> Result<(), Error> {
        let configuration = self.arguments.discovery.get_configuration()?;

        if iss.is_empty() {
            // a provider announcing support for the parameter sends it on
            // every authorization response, so a callback without it did not
            // come from it
            if configuration.get(&Key::from("authorization_response_iss_parameter_supported"))
                == Some(&Value::Bool(true))
            {
                return Err(authentication(
                    "The OIDC provider announces support for the \"iss\" authorization response parameter, but the callback does not carry it.",
                ));
            }

            return Ok(());
        }

        match configuration.get(&Key::from("issuer")) {
            Some(Value::String(issuer)) if hash_equals(issuer.as_bytes(), iss.as_bytes()) => Ok(()),
            _ => Err(authentication(
                "The OIDC callback \"iss\" parameter does not match the expected issuer.",
            )),
        }
    }

    /// `exchangeAuthorizationCode($redirectUri, $code, $codeVerifier)`: the
    /// token response with its ID token and its access token, both of which
    /// the endpoint must return.
    fn exchange_authorization_code(
        &self,
        attempt: &Attempt,
        code: &str,
    ) -> Result<(PhpArray, String, String), Error> {
        let token_data = self.arguments.oidc_client.exchange_code(
            code,
            &attempt.redirect_uri,
            attempt.code_verifier.as_deref(),
        )?;
        let id_token = string(token_data.get(&Key::from("id_token"))).ok_or_else(|| {
            authentication("The token endpoint response does not contain a valid \"id_token\".")
        })?;
        let access_token = string(token_data.get(&Key::from("access_token"))).ok_or_else(|| {
            authentication("The token endpoint response does not contain a valid \"access_token\".")
        })?;

        Ok((token_data, id_token, access_token))
    }

    /// `fetchUserClaims($accessToken, $idTokenClaims)`: the user claims from
    /// the configured source, the `UserInfo` endpoint or the validated ID
    /// token, and the user identifier.
    fn fetch_user_claims(
        &self,
        access_token: &str,
        id_token_claims: &PhpArray,
    ) -> Result<(PhpArray, String), Error> {
        let from_user_info = self.string_option("user_data_source") == "userinfo";
        let claims = if from_user_info {
            self.arguments.oidc_client.fetch_user_info(access_token)?
        } else {
            id_token_claims.clone()
        };

        let claim = self.string_option("user_identifier_claim");
        let identifier = string(claims.get(&Key::from(claim.as_str()))).ok_or_else(|| {
            authentication(format!(
                "The \"{claim}\" claim is missing or invalid in the OIDC response."
            ))
        })?;

        // the ID token "sub" is validated by OidcIdToken::validateClaims(),
        // before the UserInfo request that this compares its answer to
        if from_user_info {
            let subject = |claims: &PhpArray| match claims.get(&Key::from("sub")) {
                Some(Value::String(sub)) => Some(sub.as_bytes().to_vec()),
                _ => None,
            };
            if !subject(&claims)
                .zip(subject(id_token_claims))
                .is_some_and(|(given, known)| hash_equals(&known, &given))
            {
                return Err(authentication(
                    "The \"sub\" claim from the UserInfo endpoint does not match the ID token.",
                ));
            }
        }

        Ok((claims, identifier))
    }

    /// `getScopes()`: the scopes of the authorization request, always
    /// including `openid`. Each configured value may hold several scopes
    /// separated by spaces.
    fn get_scopes(&self) -> Vec<String> {
        let mut scopes = vec!["openid".to_owned()];
        let mut add = |scope: &Value| {
            let scope = scope.to_php_string().unwrap_or_default();
            for value in scope
                .to_string_lossy()
                .split(|c: char| c.is_ascii_whitespace() || c == '\x0B')
                .filter(|value| !value.is_empty())
            {
                if !scopes.iter().any(|known| known == value) {
                    scopes.push(value.to_owned());
                }
            }
        };
        match self.option("scope") {
            Value::Array(values) => values.values().for_each(&mut add),
            value => add(value),
        }

        scopes
    }

    /// `deriveCodeChallenge($codeVerifier)` (RFC 7636, Section 4.2).
    fn derive_code_challenge(&self, code_verifier: &str) -> String {
        if self.string_option("pkce_method") == "plain" {
            return code_verifier.to_owned();
        }

        base64url_encode(&sha2::Sha256::digest(code_verifier.as_bytes()))
    }

    /// `getAttemptKeys($session)`: the session keys of the pending attempts,
    /// oldest first.
    fn get_attempt_keys(&self, session: &dyn SessionInterface) -> Result<Vec<String>, Throwable> {
        let attempt_prefix = format!("{}attempt.", self.get_session_prefix());

        Ok(session
            .all()
            .map_err(boxed)?
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .filter(|key| key.starts_with(&attempt_prefix))
            .collect())
    }

    fn get_session_prefix(&self) -> String {
        format!(
            "_security.oidc_login.{}.",
            self.string_option("firewall_name")
        )
    }

    /// `checkPublicClient()`: refuses a public client that turns PKCE or the
    /// check of the ID token's signature off. This is checked when the
    /// authenticator is used rather than when it is created, so that the
    /// client can be a lazy service.
    fn check_public_client(&self) -> Result<(), Error> {
        if self
            .arguments
            .oidc_client
            .get_client_authentication_method()
            != "none"
        {
            return Ok(());
        }

        if !self.option("pkce_enabled").is_truthy() {
            return Err(logic(
                "PKCE cannot be disabled for a public OIDC client, which authenticates with \"none\": it is the only thing binding the authorization code to this client.",
            ));
        }

        if self.arguments.signature_verifier.is_none() {
            return Err(logic(
                "The ID token signature must be verified for a public OIDC client, which authenticates with \"none\": without the check, only the TLS verification of the token request ties the ID token to the provider, which is too little for a client that has nothing but PKCE protecting its code exchange.",
            ));
        }

        Ok(())
    }

    /// The part of `authenticate()` after the pending attempt was consumed.
    fn passport(&self, callback: &Callback, attempt: &Value) -> Result<Passport, Error> {
        self.check_issuer_parameter(&callback.iss)?;

        // checkForProviderError(): only the matched attempt was consumed, as a
        // provider error for one tab must not cancel the logins pending in the
        // others
        if !callback.error.is_empty() {
            let description = if callback.error_description.is_empty() {
                &callback.error
            } else {
                &callback.error_description
            };
            return Err(authentication(format!(
                "OIDC provider returned an error: \"{description}\""
            )));
        }

        if callback.code.is_empty() {
            return Err(authentication(
                "Missing authorization code in OIDC callback.",
            ));
        }

        let attempt = self.check_attempt(attempt)?;
        let (token_data, id_token, access_token) =
            self.exchange_authorization_code(&attempt, &callback.code)?;

        // the signature is verified before the claims are read, so that a
        // token that the provider did not issue never reaches the validation
        let id_token_claims = match &self.arguments.signature_verifier {
            Some(verifier) => verifier.verify(&id_token)?,
            None => self.arguments.id_token.decode(&id_token)?,
        };
        self.arguments.id_token.validate_claims(
            &id_token_claims,
            &issuer_of(&self.arguments.discovery.get_configuration()?),
            &self.arguments.client_id,
            Some(&attempt.nonce),
            self.max_age(),
        )?;

        let (claims, identifier) = self.fetch_user_claims(&access_token, &id_token_claims)?;

        // the user is loaded by the firewall's user provider, from the
        // configured identifier claim and with every claim passed as badge
        // attributes, which is where mapping claims onto roles belongs
        let mut passport = Passport::self_validating(
            UserBadge::new(
                &identifier,
                Some(loader_of(&self.arguments.user_provider)),
                Some(claims),
                None,
            )?,
            Vec::new(),
        );
        passport.set_attribute("oidc_token_data", Value::Array(token_data));

        let claim = |name: &str| id_token_claims.get(&Key::from(name));
        // "auth_time" tells when the user actually authenticated at the
        // provider; it is only validated when "max_age" is requested, so
        // anything non-numeric is discarded rather than trusted
        passport.set_attribute(
            "oidc_auth_time",
            claim("auth_time")
                .filter(|time| is_numeric(time))
                .map_or(Value::Null, |time| {
                    Value::Int(php2rs_compatibility_tools::value::ops::to_int(time))
                }),
        );
        // "amr" names the methods that the provider actually used (RFC 8176)
        passport.set_attribute(
            "oidc_amr",
            Value::Array(match claim("amr") {
                Some(Value::Array(methods)) => PhpArray::list(
                    methods
                        .values()
                        .filter(|method| matches!(method, Value::String(_)))
                        .cloned(),
                ),
                _ => PhpArray::new(),
            }),
        );
        // "acr" names the authentication context class that the provider
        // asserts, and "sid" the provider session of this login, which is what
        // a logout token names
        for (name, attribute) in [("acr", "oidc_acr"), ("sid", "oidc_sid")] {
            passport.set_attribute(
                attribute,
                string(claim(name)).map_or(Value::Null, Value::from),
            );
        }

        Ok(passport)
    }

    /// `createToken($passport, $firewallName)`.
    fn token(&self, passport: &mut Passport, firewall_name: &str) -> Result<TokenRef, Error> {
        let clock = self.arguments.clock.as_ref();
        let user = passport.get_user()?;
        let roles = user.get_roles();
        let token = PostAuthenticationToken::new(user, firewall_name, roles)?.into_ref();

        if let Value::Array(token_data) = passport.get_attribute("oidc_token_data", Value::Null) {
            let get = |name: &str| {
                token_data
                    .get(&Key::from(name))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            token.set_attribute("oidc_id_token", get("id_token"))?;
            token.set_attribute("oauth2_access_token", get("access_token"))?;
            // the refresh token of RFC 6749, Section 6 and the expiry of the
            // access token that it renews; both are null unless the provider
            // issued them
            token.set_attribute("oauth2_refresh_token", get("refresh_token"))?;
            token.set_attribute(
                "oauth2_access_token_expires_at",
                expires_at(&token_data, clock),
            )?;
        }

        token.set_attribute("oidc_acr", passport.get_attribute("oidc_acr", Value::Null))?;
        token.set_attribute("oidc_sid", passport.get_attribute("oidc_sid", Value::Null))?;

        let methods = match passport.get_attribute("oidc_amr", Value::Null) {
            Value::Array(methods) if !methods.is_empty() => methods,
            _ => PhpArray::list([Value::from(UNSPECIFIED)]),
        };
        let proofs = |time: i64| -> PhpArray {
            let mut proofs = PhpArray::new();
            for method in methods.values() {
                let method = method.to_php_string().unwrap_or_default();
                proofs.insert(Key::from_bytes(method.as_bytes()), Value::Int(time));
            }
            proofs
        };

        let now = now(clock);
        // a provider whose clock runs ahead would otherwise extend the window
        // that IS_AUTHENTICATED_RECENTLY grants, so the claim never dates from
        // the future
        let proofs = match passport.get_attribute("oidc_auth_time", Value::Null) {
            Value::Int(auth_time) => Some(proofs(auth_time.min(now))),
            // without "auth_time" the login instant is all that is known about
            // when; the methods are still worth keeping
            _ if methods != PhpArray::list([Value::from(UNSPECIFIED)]) => Some(proofs(now)),
            _ => None,
        };
        if let Some(proofs) = proofs {
            token.set_authentication_proofs(proofs).transpose()?;
        }

        Ok(token)
    }
}

/// `getSession($request)`: the session, used after the request is released.
fn get_session(request: &RequestHandle) -> Result<Arc<dyn SessionInterface>, Throwable> {
    request.with_mut(|r| {
        if !r.has_session(false) {
            return Err(security(logic(
                "The \"oidc_login\" authenticator stores the OIDC \"state\", \"nonce\" and PKCE code verifier in the session, which this request has none of: it cannot be used with the session disabled, nor on a stateless firewall.",
            )));
        }

        r.get_session().map_err(boxed)
    })
}

impl AuthenticatorInterface for OidcLoginAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn is_interactive(&self) -> bool {
        true
    }

    /// Every request on the callback path is handled here: the route declared
    /// for it carries no controller, so one passing through would end up
    /// reported as a routing error instead of the authentication failure that
    /// it is.
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r| {
            let check_path = self.string_option("check_path");
            if self
                .arguments
                .http_utils
                .check_request_path(r, check_path.as_bytes())?
            {
                return Ok(Some(true));
            }

            let path = r.get_path_info().map_err(boxed)?;
            UnsupportedReasons::add_to(r, || path_mismatch(&path, "check_path", &check_path));

            Ok(Some(false))
        })
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        self.check_public_client().map_err(security)?;

        let session = get_session(request)?;
        let callback = request.with_mut(Callback::read)?;
        let attempt = self.take_attempt(&*session, &callback.state)?;

        self.passport(&callback, &attempt).map_err(security)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        self.token(passport, firewall_name).map_err(security)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        // each pending attempt carries a nonce and a PKCE verifier, which have
        // no place in an authenticated session
        let session = get_session(request)?;
        for key in self.get_attempt_keys(&*session)? {
            session.remove(&key).map_err(boxed)?;
        }

        self.arguments
            .success_handler
            .on_authentication_success(request, token)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.arguments
            .failure_handler
            .on_authentication_failure(request, exception)
            .map(Some)
    }
}

impl AuthenticationEntryPointInterface for OidcLoginAuthenticator {
    fn as_re_authentication_entry_point(&self) -> Option<&dyn ReAuthenticationEntryPointInterface> {
        Some(self)
    }

    fn start(
        &self,
        request: &RequestHandle,
        _auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        self.start_authorization_request(request, Vec::new())
    }
}

impl ReAuthenticationEntryPointInterface for OidcLoginAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    /// Sends an authorization request that asks the provider to authenticate
    /// the End-User again: `prompt=login` (OIDC Core 1.0, Section 3.1.2.1),
    /// with the previous ID token as `id_token_hint`.
    fn start_re_authentication(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Response, Throwable> {
        let mut forced_params = vec![("prompt", Value::from("login"))];

        // a token created by another firewall of the context holds the ID
        // token of another provider
        let id_token = attribute(token, "oidc_id_token").map_err(security)?;
        if matches!(id_token, Value::String(_))
            && token.firewall_name() == Some(self.string_option("firewall_name"))
        {
            forced_params.push(("id_token_hint", id_token));
        }

        self.start_authorization_request(request, forced_params)
    }
}
