//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseTransport.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, base64, clock, json};
use rsa::PrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::signature::{RandomizedSigner as _, SignatureEncoding as _};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, get, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::firebase_options::is_firebase_options;

const HOST: &str = "fcm.googleapis.com";

/// `final class FirebaseTransport extends AbstractTransport`.
pub struct FirebaseTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    project_id: String,
    client_email: String,
    private_key_id: String,
    private_key: String,
    jwt: Mutex<Jwt>,
}

/// The signed assertion (`$jwt`) and the time until which it is used
/// (`$jwtExpiresAt`).
#[derive(Default)]
struct Jwt {
    token: String,
    expires_at: i64,
}

impl std::fmt::Debug for FirebaseTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FirebaseTransport")
            .field("project_id", &self.project_id)
            .finish_non_exhaustive()
    }
}

impl FirebaseTransport {
    /// `FirebaseTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Firebase\\FirebaseTransport";

    /// `new FirebaseTransport('', $projectId, $clientEmail, $privateKeyId,
    /// $privateKey, $client, $dispatcher)`: the credentials of a service
    /// account. (The deprecated `$token` of the legacy API is
    /// [`Self::with_token()`].)
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        project_id: &str,
        client_email: &str,
        private_key_id: &str,
        private_key: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            project_id: project_id.to_owned(),
            client_email: client_email.to_owned(),
            private_key_id: private_key_id.to_owned(),
            private_key: private_key.to_owned(),
            jwt: Mutex::default(),
        })
    }

    /// The deprecated `$token` argument of the constructor: nothing reads
    /// it.
    #[must_use]
    pub fn with_token(self, token: &str) -> Self {
        if !token.is_empty() {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/firebase-notifier",
                b"8.2",
                format!(
                    "The $token parameter in \"{}\" is deprecated, use $projectId, $clientEmail, $privateKeyId and $privateKey instead.",
                    Self::CLASS
                )
                .as_bytes(),
            );
        }

        self
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("firebase://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
            && message
                .options()
                .is_none_or(|options| is_firebase_options(&*options))
    }

    /// See <https://firebase.google.com/docs/reference/fcm/rest/v1/projects.messages/send>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        if [&self.project_id, &self.private_key_id, &self.private_key]
            .iter()
            .any(|value| value.is_empty() || *value == "0")
        {
            return Err(Error::incomplete_dsn(
                &format!(
                    "The \"{}\" transport requires project_id, private_key_id and private_key options to be specified in DSN.",
                    Self::CLASS
                ),
                None,
            ));
        }

        let endpoint = format!(
            "{}://{}/v1/projects/{}/messages:send",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.project_id
        );

        let options = message_options(message)?;

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([(
                        "Authorization",
                        Value::from(format!("Bearer {}", self.get_jwt()?)),
                    )])),
                ),
                (
                    "json",
                    Value::Array(array([("message", Value::Array(options))])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Sending message to Firebase failed.")?;

        let headers = response
            .get_headers(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let content_type = text(get(at(&headers, "content-type"), 0));
        let json_contents = if content_type.starts_with("application/json") {
            Some(to_array(&response)?)
        } else {
            None
        };

        let error = json_contents
            .as_ref()
            .map(|contents| get(at(contents, "error"), "message"))
            .filter(|error| !error.is_null());
        let error_message = if let Some(error) = error {
            Some(text(error))
        } else if 200 != status_code {
            Some(content(&response)?)
        } else {
            None
        };

        if let Some(error_message) = error_message {
            return Err(Error::http_transport(
                format!("Firebase server responded with error \"{error_message}\""),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&match at(&success, "name") {
            Value::Null => String::new(),
            name => text(name),
        });

        Ok(sent_message)
    }

    /// `getJwt()`: the assertion is valid for an hour, so it is used again
    /// until shortly before it expires.
    fn get_jwt(&self) -> Result<String> {
        let mut jwt = self.jwt.lock().unwrap_or_else(PoisonError::into_inner);
        let time = clock::time();
        if jwt.expires_at > time {
            return Ok(jwt.token.clone());
        }

        // "kid" is a JOSE header parameter: Google selects the signing key
        // from it.
        let header = encoded(array([
            ("alg", Value::from("RS256")),
            ("typ", Value::from("JWT")),
            ("kid", Value::from(self.private_key_id.as_str())),
        ]))?;
        let payload = encoded(array([
            ("iss", Value::from(self.client_email.as_str())),
            ("sub", Value::from(self.client_email.as_str())),
            ("aud", Value::from("https://fcm.googleapis.com/")),
            ("iat", Value::Int(time)),
            ("exp", Value::Int(time + 3600)),
        ]))?;
        let signed = format!("{header}.{payload}");
        let signature = self.sign(signed.as_bytes())?;

        *jwt = Jwt {
            token: format!("{signed}.{}", base64_url_encode(&signature)),
            expires_at: time + 3540,
        };

        Ok(jwt.token.clone())
    }

    /// `openssl_sign($data, $signature, $key, \OPENSSL_ALGO_SHA256)` with
    /// the RSA private key.
    fn sign(&self, data: &[u8]) -> Result<Vec<u8>> {
        let invalid_key = || {
            Error::invalid_argument(format!(
                "The \"{}\" transport could not load private key from DSN. Is the key valid?",
                Self::CLASS
            ))
        };
        let key = PrivateKey::from_pkcs8_pem(&self.private_key)
            .ok()
            .or_else(|| PrivateKey::from_pkcs1_pem(&self.private_key).ok())
            .ok_or_else(invalid_key)?;

        // the random numbers only blind the private key operation
        rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key)
            .try_sign_with_rng(&mut getrandom::SysRng, data)
            .map(|signature| signature.to_vec())
            .map_err(|_| invalid_key())
    }
}

/// The `message` of the request: the options with the subject as the
/// default body.
fn message_options(message: &SharedMessage) -> Result<PhpArray> {
    let mut options = message
        .options()
        .map_or_else(PhpArray::new, |options| options.to_array());

    let mut notification = match at(&options, "notification") {
        Value::Array(notification) => notification.clone(),
        _ => PhpArray::new(),
    };
    if at(&notification, "body").is_null() {
        notification.insert("body", Value::from(message.subject()));
    }
    options.insert("notification", Value::Array(notification));

    // data is a map: an empty array or keys 0, 1, 2... would be encoded as
    // a JSON list, which Firebase rejects
    match at(&options, "data").clone() {
        Value::Array(data) if !data.is_empty() => {
            options.insert("data", StdClass::object(data));
        }
        _ => {
            options.remove(&"data".into());
        }
    }

    if ["token", "topic", "condition"]
        .iter()
        .all(|target| at(&options, target).is_null())
    {
        return Err(Error::invalid_argument(format!(
            "The \"{}\" transport requires the \"token\", \"topic\" or \"condition\" option to be set.",
            FirebaseTransport::CLASS
        )));
    }

    Ok(options)
}

/// `base64UrlEncode($data)` of an array.
fn encoded(data: PhpArray) -> Result<String> {
    let encoded = json::encode(&Value::Array(data), json::JSON_UNESCAPED_SLASHES, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .ok_or_else(|| Error::invalid_argument("The JWT cannot be encoded."))?;

    Ok(base64_url_encode(encoded.as_bytes()))
}

/// `base64UrlEncode($data)` of a string.
fn base64_url_encode(data: &[u8]) -> String {
    base64::encode(data)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

symfony_notifier::abstract_transport!(FirebaseTransport);
