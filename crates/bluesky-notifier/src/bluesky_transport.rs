//! Port of Symfony\Component\Notifier\Bridge\Bluesky\BlueskyTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bluesky-notifier BlueskyTransport.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_clock::{Clock, SharedClock};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};
use symfony_string::unicode_string::pcre_graphemes;

use crate::BlueskyOptions;
use crate::bluesky_options::Media;

/// `AbstractTransport::HOST`: the transport has no host of its own.
const HOST: &str = "localhost";

/// `TAG_MAX_BYTES`.
const TAG_MAX_BYTES: usize = 640;

/// `TAG_MAX_GRAPHEMES`.
const TAG_MAX_GRAPHEMES: usize = 64;

/// Based on <https://github.com/bluesky-social/atproto/blob/main/packages/api/src/rich-text/detection.ts>:
/// a tag needs at least one character that is neither a digit nor
/// punctuation, and trailing punctuation is left out.
const TAG_REGEX: &str = r"/(?:^|\s)([#＃][^\s]*[^\s\d\p{P}][^\s\p{P}]*)/u";

/// `preg_match_all('/\X/u', $tag)`.
fn graphemes(tag: &str) -> usize {
    pcre_graphemes(tag).len()
}

const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// The handle regexp, based on
/// <https://bluesky.com/specs/handle#handle-identifier-syntax>.
const HANDLE_REGEX: &str = r"#(?:^|\W)(@([a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?\.)+[a-zA-Z]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)#";

/// The partial/naive URL regexp, based on
/// <https://stackoverflow.com/a/3809435>, tweaked to disallow some
/// trailing punctuation.
const URL_REGEX: &str = r";(?:^|\W)(https?:\/\/(www\.)?[-a-zA-Z0-9@:%._\+~#=]{1,256}\.[a-zA-Z0-9()]{1,63}\b([-a-zA-Z0-9()@:%_\+.~#?&//=]*[-a-zA-Z0-9@%_\+~#//=])?);";

/// One `getMatchAndPosition()` entry.
struct MatchAndPosition {
    start: usize,
    end: usize,
    text: Vec<u8>,
}

/// `final class BlueskyTransport extends AbstractTransport`.
pub struct BlueskyTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    user: String,
    password: String,
    logger: Arc<dyn LoggerInterface>,
    clock: SharedClock,
    auth_session: Mutex<PhpArray>,
}

impl std::fmt::Debug for BlueskyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlueskyTransport").finish_non_exhaustive()
    }
}

/// A caught HTTP client exception, thrown on as it is.
fn thrown(error: symfony_http_client::Exception) -> Error {
    Error::from_throwable(Box::new(error))
}

impl BlueskyTransport {
    /// `BlueskyTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyTransport";

    /// `new BlueskyTransport($user, $password, $logger, $client,
    /// $dispatcher, $clock)`; the clock is `Clock::get()` when none is
    /// given.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        user: &str,
        password: &str,
        logger: Arc<dyn LoggerInterface>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        clock: Option<SharedClock>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            user: user.to_owned(),
            password: password.to_owned(),
            logger,
            clock: clock.unwrap_or_else(Clock::get),
            auth_session: Mutex::new(PhpArray::new()),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("bluesky://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, BlueskyOptions>(message)
    }

    /// `$this->authSession[$key] ?? null`.
    fn session(&self, key: &str) -> Value {
        at(
            &self
                .auth_session
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            key,
        )
        .clone()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        if self
            .auth_session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
        {
            self.authenticate()?;

            return self.create_post(message);
        }

        match self.create_post(message) {
            Err(error) if error.get_response().is_some_and(Self::is_session_expired) => {}
            sent => return sent,
        }

        self.authenticate()?;

        self.create_post(message)
    }

    /// `createPost($message)`.
    fn create_post(&self, message: &SharedMessage) -> Result<SentMessage> {
        let subject = message.subject();
        let mut post = array([
            ("$type", Value::from("app.bsky.feed.post")),
            ("text", Value::from(subject.as_str())),
            (
                "createdAt",
                Value::from(
                    self.clock
                        .now()
                        .set_timezone(&DateTimeZone::utc())
                        .format("Y-m-d\\TH:i:s.u\\Z"),
                ),
            ),
        ]);
        let facets = self.parse_facets(&subject)?;
        if !facets.is_empty() {
            post.insert("facets", Value::Array(facets));
        }

        let message_options = message.options();
        let bluesky_options = message_options
            .as_deref()
            .and_then(|options| (options as &dyn Any).downcast_ref::<BlueskyOptions>());
        let mut options = message_options
            .as_ref()
            .map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("repo", self.session("did"));
        options.insert("collection", Value::from("app.bsky.feed.post"));

        if let Some(embed) = self.embed(bluesky_options)? {
            post.insert("embed", embed);
        }
        options.insert("record", Value::Array(post));

        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/xrpc/com.atproto.repo.createRecord",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([
                ("auth_bearer", self.session("accessJwt")),
                ("json", Value::Array(options)),
            ]),
        )?;

        let status_code = Self::status_code(&response)?;

        if 200 == status_code {
            let content = response.to_array(true).map_err(thrown)?;

            let sent_message = SentMessage::new(
                message.clone(),
                self.dsn_string(),
                array([("cid", at(&content, "cid").clone())]),
            );
            sent_message.set_message_id(&text(at(&content, "uri")));

            return Ok(sent_message);
        }

        let content = Self::to_array(&response)?;

        let title = text(at(&content, "error"));
        let error_description = text(at(&content, "message"));

        Err(Error::http_transport(
            format!(
                "Unable to send message to Bluesky: Status code {status_code} ({title}) with message \"{error_description}\"."
            ),
            &response,
        ))
    }

    /// The `$options['record']['embed']` of the `attach` and `external`
    /// options: the uploaded images, then (replacing them) the card.
    fn embed(&self, options: Option<&BlueskyOptions>) -> Result<Option<Value>> {
        let images = match options
            .map(BlueskyOptions::attachments)
            .filter(|attachments| !attachments.is_empty())
        {
            Some(attachments) => Some(Value::Array(array([
                ("$type", Value::from("app.bsky.embed.images")),
                (
                    "images",
                    Value::Array(PhpArray::list(self.upload_media(attachments)?)),
                ),
            ]))),
            None => None,
        };

        if let Some(card) = options.and_then(BlueskyOptions::card) {
            let uploaded_media = self.upload_media(&[Media {
                file: card.thumb.clone(),
                description: card.description.clone(),
            }])?;
            let thumb = uploaded_media
                .first()
                .map_or(Value::Null, |media| match media {
                    Value::Array(media) => at(media, "image").clone(),
                    _ => Value::Null,
                });

            return Ok(Some(Value::Array(array([
                ("$type", Value::from("app.bsky.embed.external")),
                (
                    "external",
                    Value::Array(array([
                        ("uri", Value::from(card.uri.as_str())),
                        ("title", Value::from(card.title.as_str())),
                        ("description", Value::from(card.description.as_str())),
                        ("thumb", thumb),
                    ])),
                ),
            ]))));
        }

        Ok(images)
    }

    /// `$response->getStatusCode()`, with upstream's catch of a
    /// `TransportExceptionInterface`.
    fn status_code(response: &Response) -> Result<i64> {
        response.get_status_code().map_err(|error| {
            if error.is_a(TRANSPORT) {
                Error::http_transport("Could not reach the remote bluesky server.", response)
                    .with_previous(Arc::new(error))
            } else {
                thrown(error)
            }
        })
    }

    /// `$response->toArray(false)`, with upstream's catch of a
    /// `DecodingExceptionInterface`.
    fn to_array(response: &Response) -> Result<PhpArray> {
        response.to_array(false).map_err(|error| {
            if error.is_a(DECODING) {
                Error::http_transport("Unexpected response from bluesky server.", response)
                    .with_previous(Arc::new(error))
            } else {
                thrown(error)
            }
        })
    }

    /// `authenticate()`.
    fn authenticate(&self) -> Result<()> {
        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/xrpc/com.atproto.server.createSession",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([(
                "json",
                Value::Array(array([
                    ("identifier", Value::from(self.user.as_str())),
                    ("password", Value::from(self.password.as_str())),
                ])),
            )]),
        )?;

        let status_code = Self::status_code(&response)?;

        if 200 != status_code {
            return Err(Error::http_transport(
                "Could not authenticate with the remote bluesky server.",
                &response,
            ));
        }

        let session = Self::to_array(&response)?;
        *self
            .auth_session
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = session;

        Ok(())
    }

    /// `isSessionExpired($response)`.
    fn is_session_expired(response: &Response) -> bool {
        response
            .to_array(false)
            .is_ok_and(|content| Value::from("ExpiredToken").identical(at(&content, "error")))
    }

    /// `parseFacets($input)`: the mention and link facets of a text.
    ///
    /// Private upstream; public here for the tests (which call it through
    /// reflection).
    ///
    /// # Errors
    ///
    /// The HTTP client's exceptions while it resolves a handle.
    pub fn parse_facets(&self, input: &str) -> Result<PhpArray> {
        let mut facets = Vec::new();
        let text = input.as_bytes();

        for found in Self::get_match_and_position(text, HANDLE_REGEX)? {
            // `ltrim($match['match'], '@')`.
            let handle = found
                .text
                .iter()
                .position(|byte| *byte != b'@')
                .map_or(&[][..], |start| &found.text[start..]);
            let response = request(
                &self.client,
                "GET",
                &format!(
                    "{}://{}/xrpc/com.atproto.identity.resolveHandle",
                    self.base.http_scheme(),
                    self.get_endpoint()
                ),
                array([(
                    "query",
                    Value::Array(array([("handle", Value::String(PhpString::from(handle)))])),
                )]),
            )?;
            match response.get_status_code() {
                Ok(200) => {}
                Ok(_) => continue,
                Err(error) if error.is_a(TRANSPORT) => {
                    self.logger.error(
                        "Could not reach the remote bluesky server. Tried to lookup username.",
                        vec![(
                            "exception".to_owned(),
                            ContextValue::Exception(Arc::new(error.clone())),
                        )],
                    );
                    return Err(thrown(error));
                }
                Err(error) => return Err(thrown(error)),
            }

            let did = at(&response.to_array(false).map_err(thrown)?, "did").clone();
            if did.is_null() {
                self.logger.error(
                    "Could not get a good response from bluesky server. Tried to lookup username.",
                    Vec::new(),
                );
                continue;
            }

            facets.push(Self::facet(
                &found,
                array([
                    ("$type", Value::from("app.bsky.richtext.facet#mention")),
                    ("did", did),
                ]),
            ));
        }

        for found in Self::get_match_and_position(text, URL_REGEX)? {
            let uri = Value::String(PhpString::from(found.text.as_slice()));
            facets.push(Self::facet(
                &found,
                array([
                    ("$type", Value::from("app.bsky.richtext.facet#link")),
                    ("uri", uri),
                ]),
            ));
        }

        for found in Self::get_match_and_position(text, TAG_REGEX)? {
            // The marker is "#" or the fullwidth "＃", which is 3 bytes.
            let tag = found
                .text
                .strip_prefix(b"#")
                .or_else(|| found.text.strip_prefix("＃".as_bytes()))
                .unwrap_or(&found.text);

            // The lexicon caps the tag at 640 bytes and 64 graphemes; a
            // longer one makes the whole post fail.
            if TAG_MAX_BYTES < tag.len()
                || TAG_MAX_GRAPHEMES < graphemes(&String::from_utf8_lossy(tag))
            {
                continue;
            }

            facets.push(Self::facet(
                &found,
                array([
                    ("$type", Value::from("app.bsky.richtext.facet#tag")),
                    ("tag", Value::String(PhpString::from(tag))),
                ]),
            ));
        }

        facets.sort_by_key(|(start, _)| *start);

        Ok(PhpArray::list(facets.into_iter().map(|(_, facet)| facet)))
    }

    /// One facet: its first byte, and its byte range and its one feature.
    fn facet(found: &MatchAndPosition, feature: PhpArray) -> (usize, Value) {
        let to_int = |n: usize| Value::Int(i64::try_from(n).unwrap_or(i64::MAX));
        let facet = Value::Array(array([
            (
                "index",
                Value::Array(array([
                    ("byteStart", to_int(found.start)),
                    ("byteEnd", to_int(found.end)),
                ])),
            ),
            (
                "features",
                Value::Array(PhpArray::list([Value::Array(feature)])),
            ),
        ]));

        (found.start, facet)
    }

    /// `getMatchAndPosition($text, $regex)`: the first group of each match
    /// (`preg_match_all()` with `PREG_OFFSET_CAPTURE`), with its byte
    /// offsets; none when PCRE cannot match the text.
    fn get_match_and_position(text: &[u8], regex: &str) -> Result<Vec<MatchAndPosition>> {
        let pcre = Pcre::new(regex.as_bytes()).map_err(|error| Error::logic(error.to_string()))?;
        let Ok(matches) = pcre.captures_all(text) else {
            return Ok(Vec::new());
        };

        Ok(matches
            .into_iter()
            .filter_map(|groups| groups.get(1).copied().flatten())
            .map(|(start, end)| MatchAndPosition {
                start,
                end,
                text: text[start..end].to_vec(),
            })
            .collect())
    }

    /// `uploadMedia($media)`: the `alt` and `image` of each uploaded file.
    fn upload_media(&self, media: &[Media]) -> Result<Vec<Value>> {
        let mut pool = Vec::new();

        for Media { file, description } in media {
            let body = php2rs_compatibility_tools::value::stream::fopen(file.get_path(), b"r")
                .map_err(|error| Error::logic(error.to_string()))?
                .map_or(Value::Bool(false), Value::Resource);
            let response = request(
                &self.client,
                "POST",
                &format!(
                    "{}://{}/xrpc/com.atproto.repo.uploadBlob",
                    self.base.http_scheme(),
                    self.get_endpoint()
                ),
                array([
                    ("auth_bearer", self.session("accessJwt")),
                    (
                        "headers",
                        Value::Array(PhpArray::list([Value::from(format!(
                            "Content-Type: {}",
                            file.get_content_type()
                        ))])),
                    ),
                    ("body", body),
                ]),
            )?;
            pool.push((description.clone(), response));
        }

        let mut embeds = Vec::new();
        let mut pool = pool.into_iter();

        // `finally`: the responses not read yet are canceled.
        let result = (|| {
            for (description, response) in pool.by_ref() {
                let result = response.to_array(false).map_err(thrown)?;

                if 300 <= response.get_status_code().map_err(thrown)? {
                    return Err(Error::http_transport("Unable to embed media.", &response));
                }

                embeds.push(Value::Array(array([
                    ("alt", Value::from(description.as_str())),
                    ("image", at(&result, "blob").clone()),
                ])));
            }
            Ok(())
        })();
        for (_, response) in pool {
            response.cancel();
        }
        result?;

        Ok(embeds)
    }
}

symfony_notifier::abstract_transport!(BlueskyTransport);
