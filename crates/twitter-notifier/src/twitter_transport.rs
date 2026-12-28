//! Port of Symfony\Component\Notifier\Bridge\Twitter\TwitterTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twitter-notifier TwitterTransport.php

use std::any::Any;
use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};

use hmac::{Hmac, KeyInit, Mac};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_http_client::exception::Exception as HttpClientException;
use symfony_mime::part::multipart::form_data_part::FormValue;
use symfony_mime::part::{DataPart, MultipartPart};
use symfony_notifier::exception::Class;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, get, random_bytes, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::{MediaAttachment, TwitterOptions};

const HOST: &str = "api.twitter.com";

/// The size of an `APPEND` segment.
const SEGMENT: u64 = 1024 * 1024;

/// `self::$nonce`: the last nonce, shared by all transports.
static NONCE: Mutex<Option<String>> = Mutex::new(None);

/// `final class TwitterTransport extends AbstractTransport`.
pub struct TwitterTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    api_secret: String,
    access_token: String,
    access_secret: String,
}

impl std::fmt::Debug for TwitterTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwitterTransport").finish_non_exhaustive()
    }
}

/// What a `catch (ExceptionInterface $e)` sees: an HTTP client exception,
/// or a notifier exception that passes through.
enum Caught {
    Http(HttpClientException),
    Notifier(Error),
}

impl From<Error> for Caught {
    fn from(error: Error) -> Self {
        Self::Notifier(error)
    }
}

impl From<HttpClientException> for Caught {
    fn from(error: HttpClientException) -> Self {
        Self::Http(error)
    }
}

/// A mime exception (a file that cannot be read).
fn mime_error(error: &symfony_mime::Error) -> Error {
    Error::runtime(error.to_string())
}

/// `throw new TransportException($e->getMessage(), $response, 0, $e)`
/// when there is a response, else `RuntimeException`.
fn rethrow(caught: Caught, response: Option<&Response>) -> Error {
    match caught {
        Caught::Notifier(error) => error,
        Caught::Http(error) => {
            let message = error.to_string();
            match response {
                Some(response) => {
                    Error::http_transport(message, response).with_previous(Arc::new(error))
                }
                None => Error::new(Class::Runtime, message).with_previous(Arc::new(error)),
            }
        }
    }
}

/// `rawurlencode($string)`.
fn rawurlencode(string: &[u8]) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
        string,
    ))
    .into_owned()
}

/// A PHP array key as a value (`array_search()`'s result, a key in a JSON
/// body): numeric strings are integers.
fn key_value(key: &str) -> Value {
    match Key::from(key) {
        Key::Int(int) => Value::Int(int),
        Key::Str(string) => Value::String(string),
    }
}

/// `pathinfo($path, PATHINFO_FILENAME)` and `PATHINFO_EXTENSION`.
fn pathinfo(path: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let basename = path
        .iter()
        .rposition(|byte| *byte == b'/')
        .map_or(path, |slash| &path[slash + 1..]);
    match basename.iter().rposition(|byte| *byte == b'.') {
        Some(dot) => (basename[..dot].to_vec(), basename[dot + 1..].to_vec()),
        None => (basename.to_vec(), Vec::new()),
    }
}

/// `$response->getInfo('user_data')` of an upload request.
struct UserData {
    /// `$i`.
    index: usize,
    /// `$mediaId`.
    media_id: Option<String>,
    /// `$seq`: the next segment, `-1` to finalize, `-2` to check the
    /// processing state, `-3` for the alt text request.
    seq: i64,
    /// `$h`.
    handle: Option<std::fs::File>,
    /// `$alt`: `None` for a subtitles upload.
    alt: Option<String>,
    /// `$subtitles`: the attachment whose subtitles file this is.
    subtitles: Option<usize>,
}

/// The state `uploadMedia()` keeps across the responses.
#[derive(Default)]
struct Uploads {
    /// `$mediaIds`.
    media: Vec<String>,
    /// `$subtitlesVideoIds`: video media id and its subtitles (an
    /// attachment index).
    videos: Vec<(String, Option<usize>)>,
    /// `$subtitlesMediaIds`: subtitles media id and its attachment index.
    subtitles: Vec<(String, Option<usize>)>,
}

impl TwitterTransport {
    /// `TwitterTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Twitter\\TwitterTransport";

    /// `new TwitterTransport($apiKey, $apiSecret, $accessToken,
    /// $accessSecret, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        api_secret: &str,
        access_token: &str,
        access_secret: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            api_secret: api_secret.to_owned(),
            access_token: access_token.to_owned(),
            access_secret: access_secret.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("twitter://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, TwitterOptions>(message)
    }

    /// The next `self::$nonce`: `hash('xxh128', self::$nonce ??=
    /// random_bytes(16))`.
    fn nonce() -> Result<String> {
        let mut nonce = NONCE.lock().unwrap_or_else(PoisonError::into_inner);
        let seed = match nonce.take() {
            Some(previous) => previous.into_bytes(),
            None => random_bytes(16)?,
        };
        let next = format!("{:032x}", twox_hash::XxHash3_128::oneshot(&seed));
        *nonce = Some(next.clone());
        Ok(next)
    }

    /// `request($method, $url, $options)`: signs the request with OAuth
    /// 1.0a. A `media` part is sent as `multipart/form-data` (upstream:
    /// a `DataPart` in `$options['body']`).
    fn request(
        &self,
        method: &str,
        url: &str,
        mut options: PhpArray,
        media: Option<DataPart>,
    ) -> std::result::Result<Response, Caught> {
        let host = if url.starts_with("/1.1/media/") {
            "upload."
        } else {
            "api."
        };
        let url = format!(
            "{}://{}{url}",
            self.base.http_scheme(),
            self.get_endpoint().replace("api.", host)
        );

        let mut headers: Vec<Value> = match at(&options, "headers") {
            Value::Array(headers) => headers.values().cloned().collect(),
            _ => Vec::new(),
        };

        if let Some(media) = media {
            let form_data_part =
                MultipartPart::form_data(vec![("media".into(), FormValue::from(media))]);

            for (_, header) in form_data_part
                .get_prepared_headers()
                .map_err(|e| mime_error(&e))?
                .all()
            {
                headers.push(Value::String(PhpString::from(
                    header.to_string().map_err(|e| mime_error(&e))?,
                )));
            }

            let body = form_data_part
                .body_to_iterable()
                .map_err(|e| mime_error(&e))?
                .concat();
            options.insert("body", Value::String(PhpString::from(body)));
        }

        let mut oauth = array([
            ("oauth_consumer_key", Value::from(self.api_key.as_str())),
            ("oauth_nonce", Value::from(Self::nonce()?)),
            ("oauth_signature_method", Value::from("HMAC-SHA1")),
            (
                "oauth_timestamp",
                Value::Int(php2rs_compatibility_tools::value::clock::time()),
            ),
            ("oauth_token", Value::from(self.access_token.as_str())),
            ("oauth_version", Value::from("1.0")),
        ]);

        // `$oauth + ($options['query'] ?? []) + (is_array($options['body']
        // ?? null) ? $options['body'] : [])`.
        let mut sign = oauth.clone();
        for extra in [at(&options, "query"), at(&options, "body")] {
            if let Value::Array(extra) = extra {
                for (key, value) in extra.iter() {
                    if sign.get(key).is_none() {
                        sign.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        sign.ksort();

        let parameters = sign
            .iter()
            .map(|(key, value)| {
                format!(
                    "{}={}",
                    rawurlencode(&key.bytes()),
                    rawurlencode(text(value).as_bytes())
                )
            })
            .collect::<Vec<_>>()
            .join("&");
        let data = [method, url.as_str(), parameters.as_str()]
            .map(|part| rawurlencode(part.as_bytes()))
            .join("&");
        let key = format!(
            "{}&{}",
            rawurlencode(self.api_secret.as_bytes()),
            rawurlencode(self.access_secret.as_bytes())
        );
        let mut mac = <Hmac<sha1::Sha1> as KeyInit>::new_from_slice(key.as_bytes())
            .map_err(|error| Error::runtime(error.to_string()))?;
        mac.update(data.as_bytes());
        oauth.insert(
            "oauth_signature",
            Value::from(php2rs_compatibility_tools::value::base64::encode(
                &mac.finalize().into_bytes(),
            )),
        );

        let authorization = oauth
            .iter()
            .map(|(key, value)| {
                format!(
                    "{}=\"{}\"",
                    String::from_utf8_lossy(&key.bytes()),
                    rawurlencode(text(value).as_bytes())
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        headers.push(Value::from(format!("Authorization: OAuth {authorization}")));
        options.insert("headers", Value::Array(PhpArray::list(headers)));

        Ok(self.client.request(method, url.as_bytes(), options)?)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let message_options = message.options();
        let attachments = message_options
            .as_deref()
            .and_then(|options| (options as &dyn Any).downcast_ref::<TwitterOptions>())
            .map_or(&[][..], TwitterOptions::attachments);
        let mut options = message_options
            .as_ref()
            .map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("text", Value::from(message.subject()));
        let mut response = None;

        let result = (|| -> std::result::Result<(i64, PhpArray), Caught> {
            if !attachments.is_empty() {
                let media_ids = self.upload_media(attachments)?;
                let mut media = match at(&options, "media") {
                    Value::Array(media) => media.clone(),
                    _ => PhpArray::new(),
                };
                media.insert(
                    "media_ids",
                    Value::Array(PhpArray::list(media_ids.into_iter().map(Value::from))),
                );
                options.insert("media", Value::Array(media));
            }

            let sent = self.request(
                "POST",
                "/2/tweets",
                array([("json", Value::Array(options.clone()))]),
                None,
            )?;
            let sent = response.insert(sent);
            let status_code = sent.get_status_code()?;
            let result = sent.to_array(false)?;
            Ok((status_code, result))
        })();
        let (status_code, result) = result.map_err(|caught| rethrow(caught, response.as_ref()))?;
        let Some(response) = response else {
            return Err(Error::runtime("No response."));
        };

        if 400 <= status_code {
            let detail = match get(get(at(&result, "errors"), 0), "message") {
                Value::Null => at(&result, "detail"),
                message => message,
            };
            return Err(Error::http_transport(
                format!("{}: {}", text(at(&result, "title")), text(detail)),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(at(&result, "data"), "id")));

        Ok(sent_message)
    }

    /// `uploadMedia($media)`: uploads each file in segments (and its
    /// subtitles), waits for the processing, and gives the media ids.
    ///
    /// Upstream streams the pending responses together; here each round
    /// of pending responses is completed in order, which sends the
    /// requests in the same order.
    fn upload_media(&self, media: &[MediaAttachment]) -> std::result::Result<Vec<String>, Caught> {
        let mut i = 0;
        let mut pool: Vec<(Response, UserData)> = Vec::new();

        for (index, attachment) in media.iter().enumerate() {
            let MediaAttachment {
                file,
                alt,
                subtitles,
                category,
                owners,
            } = attachment;
            let mut body = array([
                ("command", Value::from("INIT")),
                ("total_bytes", Self::size(file)?),
                ("media_type", Value::from(file.get_content_type())),
            ]);

            if let Some(category) = category.as_deref().filter(|c| Value::from(*c).is_truthy()) {
                body.insert("media_category", Value::from(category));
            }

            if !owners.is_empty() {
                body.insert("additional_owners", Value::from(owners.join(",")));
            }

            i += 1;
            pool.push((
                self.request(
                    "POST",
                    "/1.1/media/upload.json",
                    array([("body", Value::Array(body.clone()))]),
                    None,
                )?,
                UserData {
                    index: i,
                    media_id: None,
                    seq: 0,
                    handle: Some(Self::fopen(file)?),
                    alt: Some(alt.clone()),
                    subtitles: subtitles.as_ref().map(|_| index),
                },
            ));

            if let Some(subtitles) = subtitles {
                body.insert("total_bytes", Self::size(subtitles)?);
                body.insert("media_type", Value::from(subtitles.get_content_type()));
                body.insert("media_category", Value::from("subtitles"));

                i += 1;
                pool.push((
                    self.request(
                        "POST",
                        "/1.1/media/upload.json",
                        array([("body", Value::Array(body))]),
                        None,
                    )?,
                    UserData {
                        index: i,
                        media_id: None,
                        seq: 0,
                        handle: Some(Self::fopen(subtitles)?),
                        alt: None,
                        subtitles: Some(index),
                    },
                ));
            }
        }

        let mut uploads = Uploads::default();

        let mut result = Ok(());
        while !pool.is_empty() && result.is_ok() {
            let mut round = std::mem::take(&mut pool).into_iter();
            for (response, user_data) in round.by_ref() {
                if let Err(caught) =
                    self.process_chunk(&mut pool, &response, user_data, &mut uploads)
                {
                    result = Err(rethrow(caught, Some(&response)));
                    break;
                }
            }
            // `finally`: the responses not processed are canceled.
            for (response, _) in round {
                response.cancel();
            }
        }
        for (response, _) in pool {
            response.cancel();
        }
        result?;

        self.create_subtitles(media, &uploads)?;

        Ok(uploads.media)
    }

    /// The `/1.1/media/subtitles/create.json` requests of the videos
    /// with subtitles.
    fn create_subtitles(
        &self,
        media: &[MediaAttachment],
        uploads: &Uploads,
    ) -> std::result::Result<(), Caught> {
        // `array_filter($subtitlesVideoIds)`.
        for (video_id, subtitles) in &uploads.videos {
            let Some(subtitles) = subtitles else {
                continue;
            };
            let Some(file) = media.get(*subtitles).and_then(|m| m.subtitles.as_ref()) else {
                continue;
            };
            let (name, _) = pathinfo(&file.get_filename());
            let (display_name, language_code) = pathinfo(&name);
            let subtitles_media_id = uploads
                .subtitles
                .iter()
                .find(|(_, media)| *media == Some(*subtitles))
                .map_or(Value::Bool(false), |(media_id, _)| key_value(media_id));

            // Upstream keeps this response and does not read it.
            let _response = self.request(
                "POST",
                "/1.1/media/subtitles/create.json",
                array([(
                    "json",
                    Value::Array(array([
                        ("media_id", key_value(video_id)),
                        ("media_category", Value::from("tweet_video")),
                        (
                            "subtitle_info",
                            Value::Array(array([(
                                "subtitles",
                                Value::Array(PhpArray::list([Value::Array(array([
                                    ("media_id", subtitles_media_id),
                                    (
                                        "language_code",
                                        Value::String(PhpString::from(language_code)),
                                    ),
                                    ("display_name", Value::String(PhpString::from(display_name))),
                                ]))])),
                            )])),
                        ),
                    ])),
                )]),
                None,
            )?;
        }

        Ok(())
    }

    /// `$file->getSize()`.
    fn size(file: &symfony_mime::part::File) -> std::result::Result<Value, Caught> {
        let size = file.get_size().map_err(|e| mime_error(&e))?;
        Ok(Value::Int(i64::try_from(size).unwrap_or(i64::MAX)))
    }

    /// `fopen($file->getPath(), 'r')`.
    fn fopen(file: &symfony_mime::part::File) -> std::result::Result<std::fs::File, Caught> {
        let path = String::from_utf8_lossy(file.get_path()).into_owned();
        std::fs::File::open(&path).map_err(|error| {
            Caught::Notifier(Error::runtime(format!(
                "fopen({path}): Failed to open stream: {error}"
            )))
        })
    }

    /// A processed upload: its alt text request, and its media id.
    fn succeeded(
        &self,
        pool: &mut Vec<(Response, UserData)>,
        index: usize,
        media_id: String,
        alt: Option<&str>,
        subtitles: Option<usize>,
        uploads: &mut Uploads,
    ) -> std::result::Result<(), Caught> {
        if let Some(alt) = alt.filter(|alt| Value::from(*alt).is_truthy()) {
            pool.push((
                self.request(
                    "POST",
                    "/1.1/media/metadata/create.json",
                    array([(
                        "json",
                        Value::Array(array([
                            ("media_id", Value::from(media_id.as_str())),
                            (
                                "alt_text",
                                Value::Array(array([("text", Value::from(alt))])),
                            ),
                        ])),
                    )]),
                    None,
                )?,
                UserData {
                    index,
                    media_id: Some(media_id.clone()),
                    seq: -3,
                    handle: None,
                    alt: None,
                    subtitles: None,
                },
            ));
        }
        if alt.is_some() {
            uploads.media.push(media_id.clone());
            uploads.videos.push((media_id, subtitles));
        } else {
            uploads.subtitles.push((media_id, subtitles));
        }

        Ok(())
    }

    /// The `TransportException` of a failed upload request.
    fn upload_error(response: &Response) -> Caught {
        let error = match response.to_array(false) {
            Ok(error) => error,
            Err(error) => return Caught::Http(error),
        };
        let first = get(at(&error, "errors"), 0);
        let message = match get(first, "message") {
            Value::Null => format!(
                "{}: {}",
                text(at(&error, "request")),
                text(at(&error, "error"))
            ),
            message => text(message),
        };
        let code = match get(first, "code") {
            Value::Null => 0,
            code => php2rs_compatibility_tools::value::ops::to_int(code),
        };

        Error::http_transport(message, response)
            .with_code(code)
            .into()
    }

    /// `processChunk(...)` for the last chunk of a response: the next
    /// request of this upload, if any.
    fn process_chunk(
        &self,
        pool: &mut Vec<(Response, UserData)>,
        response: &Response,
        user_data: UserData,
        uploads: &mut Uploads,
    ) -> std::result::Result<(), Caught> {
        if 400 <= response.get_status_code()? {
            return Err(Self::upload_error(response));
        }

        let UserData {
            index,
            media_id,
            mut seq,
            mut handle,
            alt,
            subtitles,
        } = user_data;

        let mut method = "POST";
        let mut options = PhpArray::new();
        let mut media = None;
        let media_id = match media_id {
            Some(media_id) => media_id,
            None => text(at(&response.to_array(true)?, "media_id_string")),
        };
        let mut pause = 0;

        if 0 <= seq {
            options.insert(
                "query",
                Value::Array(array([
                    ("command", Value::from("APPEND")),
                    ("media_id", Value::from(media_id.as_str())),
                    ("segment_index", Value::from(seq.to_string())),
                ])),
            );
            let mut segment = Vec::new();
            if let Some(handle) = handle.as_mut() {
                handle
                    .take(SEGMENT)
                    .read_to_end(&mut segment)
                    .map_err(|error| Error::runtime(error.to_string()))?;
            }
            // `feof($h)`: a plain file read short of the segment size.
            let eof = (segment.len() as u64) < SEGMENT;
            media = Some(DataPart::new(segment, None, None, None).map_err(|e| mime_error(&e))?);
            seq = if eof { -1 } else { 1 + seq };
        } else if -1 == seq {
            options.insert(
                "query",
                Value::Array(array([
                    ("command", Value::from("FINALIZE")),
                    ("media_id", Value::from(media_id.as_str())),
                ])),
            );
            seq = -2;
        } else if -2 != seq {
            return Ok(());
        } else {
            let result = response.to_array(true)?;
            let processing_info = at(&result, "processing_info");
            let state = match get(processing_info, "state") {
                Value::Null => "succeeded".to_owned(),
                state => text(state),
            };
            if "succeeded" == state {
                self.succeeded(pool, index, media_id, alt.as_deref(), subtitles, uploads)?;

                return Ok(());
            } else if "failed" == state {
                let error = get(processing_info, "error");

                return Err(Error::http_transport(text(get(error, "message")), response)
                    .with_code(php2rs_compatibility_tools::value::ops::to_int(get(
                        error, "code",
                    )))
                    .into());
            }

            method = "GET";
            options.insert(
                "query",
                Value::Array(array([
                    ("command", Value::from("STATUS")),
                    ("media_id", Value::from(media_id.as_str())),
                ])),
            );
            pause = php2rs_compatibility_tools::value::ops::to_int(get(
                processing_info,
                "check_after_secs",
            ));
        }

        let next = self.request(method, "/1.1/media/upload.json", options, media)?;
        pool.push((
            next,
            UserData {
                index,
                media_id: Some(media_id),
                seq,
                handle,
                alt,
                subtitles,
            },
        ));

        if 0 < pause {
            std::thread::sleep(std::time::Duration::from_secs(pause.unsigned_abs()));
        }

        Ok(())
    }
}

symfony_notifier::abstract_transport!(TwitterTransport);
