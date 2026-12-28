//! Port of Symfony\Component\HttpClient\RecorderHttpClient.php: records
//! HTTP exchanges into a HAR file and replays them.
//!
//! The replay client hands over one response at a time through
//! `$this->replayedResponse`; here each thread has its own, because a
//! client can be used from several threads.
//!
//! Upstream: symfony/http-client RecorderHttpClient.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use std::thread::{self, ThreadId};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::async_decorator_trait;
use crate::contracts::{Chunk, HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::har::HarFile;
use crate::http_client_trait::{HttpClientTrait, merge_default_query};
use crate::mock_http_client::{MockHttpClient, ResponseFactory, Returned};
use crate::recorder::redactor::{DefaultRedactor, RedactorInterface};
use crate::recorder::{RecorderConfiguration, RecorderConfigurationInterface, RecorderMode};
use crate::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};

const CLASS: &str = "Symfony\\Component\\HttpClient\\RecorderHttpClient";

const MULTIPART_BOUNDARY: &[u8] = b"symfony-http-recorder";

/// `$this->replayClient` and `$this->replayedResponse`.
struct Replay {
    client: Arc<MockHttpClient>,
    responses: Arc<Mutex<HashMap<ThreadId, Response>>>,
}

impl Replay {
    fn new() -> Self {
        let responses: Arc<Mutex<HashMap<ThreadId, Response>>> = Arc::default();
        let replayed = Arc::clone(&responses);
        let factory = ResponseFactory::callback(move |_, _, _| {
            replayed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&thread::current().id())
                .cloned()
                .map(Returned::Response)
                .ok_or_else(|| Exception::transport("There is no response to replay."))
        });

        Self {
            client: Arc::new(MockHttpClient::with_factory(factory)),
            responses,
        }
    }
}

/// `RecorderHttpClient`: records HTTP exchanges into a HAR file and replays
/// them. A `RecorderConfigurationInterface` tells the mode and the file for
/// each request.
///
/// Requests are matched on their method, URL and body, compared with
/// secrets masked and with the random boundary of a multipart body replaced
/// by a fixed one.
///
/// Only fully received responses are recorded: a response that is destroyed
/// unread, canceled, or consumed through the exception thrown for an error
/// status is skipped, so that replaying it misses loudly instead of serving
/// an empty body. Recording an error response therefore requires consuming
/// it without throwing, with `get_content(false)` or `to_array(false)`.
pub struct RecorderHttpClient<C> {
    client: Arc<C>,
    configuration: Arc<dyn RecorderConfigurationInterface>,
    redactor: Arc<dyn RedactorInterface>,
    trait_: HttpClientTrait,
    default_options: PhpArray,
    replay: OnceLock<Replay>,
}

/// What a request is recorded as: its URL, its body (when it is a string)
/// and its headers.
struct Described {
    url: Vec<u8>,
    body: Option<Vec<u8>>,
    headers: PhpArray,
}

/// An exchange being recorded.
struct Recording {
    method: String,
    request: Described,
    rewrite: bool,
    configuration: Arc<dyn RecorderConfigurationInterface>,
    redactor: Arc<dyn RedactorInterface>,
    buffer: Mutex<Vec<u8>>,
}

fn first_value(headers: &PhpArray, name: &str) -> Option<Value> {
    match headers.get(&Key::from(name)) {
        Some(Value::Array(values)) => values.get(&Key::Int(0)).cloned(),
        _ => None,
    }
}

fn find(text: &[u8], needle: &[u8]) -> Option<usize> {
    text.windows(needle.len()).position(|part| part == needle)
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(search: &[u8], replace: &[u8], mut subject: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(subject.len());
    while let Some(at) = find(subject, search) {
        replaced.extend_from_slice(&subject[..at]);
        replaced.extend_from_slice(replace);
        subject = &subject[at + search.len()..];
    }
    replaced.extend_from_slice(subject);
    replaced
}

/// The place of the boundary in the content type of a multipart body.
fn boundary(content_type: &[u8]) -> Option<(usize, usize)> {
    static BOUNDARY: LazyLock<Option<Pcre>> = LazyLock::new(|| {
        Pcre::new(br#"{^multipart/[^;]++;.*?\bboundary=(?:"([^"]++)"|([^\s;]++))}i"#).ok()
    });

    let groups = BOUNDARY
        .as_ref()?
        .captures_from(content_type, 0)
        .ok()
        .flatten()?;
    groups.into_iter().skip(1).flatten().next()
}

/// `normalizeHeadersForRedactor($normalizedHeaders)`.
fn normalize_headers_for_redactor(normalized_headers: &PhpArray) -> PhpArray {
    let mut headers = PhpArray::new();

    for (name, values) in normalized_headers.iter() {
        let Value::Array(values) = values else {
            continue;
        };
        let values: Vec<Value> = values
            .values()
            .filter_map(|value| match value {
                Value::String(value) => find(value.as_bytes(), b": ")
                    .map(|at| Value::String(PhpString::from(&value.as_bytes()[at + 2..]))),
                _ => None,
            })
            .collect();
        if !values.is_empty() {
            headers.insert(name.clone(), Value::Array(PhpArray::list(values)));
        }
    }

    headers
}

impl Recording {
    /// The passthru of `record()`.
    fn on_chunk(&self, chunk: &Chunk, context: &AsyncContext) -> Result<()> {
        if chunk.get_error().is_some() {
            return Ok(());
        }

        let is_last = chunk.is_last()?;
        if !chunk.is_first()? && !is_last {
            self.buffer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(chunk.get_content()?.as_bytes());
        }

        if !is_last || context.get_info(Some("canceled")).is_truthy() {
            return Ok(());
        }

        let buffer = self
            .buffer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut headers = self.redactor.redact_headers(&context.get_headers());
        let body = self.redactor.redact_body(&buffer);

        // a length that described the received body must describe the redacted one
        let length = |text: &[u8]| Value::from(text.len().to_string());
        if first_value(&headers, "content-length")
            .is_some_and(|value| length(&buffer).identical(&value))
        {
            headers.insert(
                "content-length",
                Value::Array(PhpArray::list([length(&body)])),
            );
        }

        self.persist(HarFile::create_entry(
            &self.method,
            &self.request.url,
            self.request.body.as_deref().filter(|b| !b.is_empty()),
            &self.request.headers,
            context.get_status_code(),
            &headers,
            &body,
        ))
    }

    /// `persist($entry, $rewrite)`.
    fn persist(&self, entry: PhpArray) -> Result<()> {
        let path = self.configuration.get_har_file_path();

        // recording rewrites the file entry by entry, while recording what is missing appends to it
        let index = if self.rewrite {
            HarFile::rewrite(
                &path,
                self.configuration.get_consumed_entries().len(),
                entry,
            )?
        } else {
            HarFile::update(&path, |har| Ok(har.add_entry(entry)))?
        };

        // an entry recorded during the session is not served again to the next identical request
        self.configuration.consume_entry(index);
        Ok(())
    }
}

impl<C: HttpClientInterface + 'static> RecorderHttpClient<C> {
    /// `RecorderHttpClient::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new RecorderHttpClient($inner, $configuration, $redactor,
    /// $defaultOptions)`: `None` is upstream's default, a
    /// `RecorderConfiguration` in passthrough mode and a `DefaultRedactor`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid default option.
    pub fn new(
        inner: C,
        configuration: Option<Arc<dyn RecorderConfigurationInterface>>,
        redactor: Option<Arc<dyn RedactorInterface>>,
        default_options: PhpArray,
    ) -> Result<Self> {
        let trait_ = HttpClientTrait::new(CLASS);
        let mut defaults = symfony_http_client_contracts::options_defaults();
        if !default_options.is_empty() {
            (_, defaults) =
                trait_.prepare_request(None, None, default_options, &defaults, false)?;
        }

        Ok(Self {
            client: Arc::new(inner),
            configuration: configuration
                .unwrap_or_else(|| Arc::new(RecorderConfiguration::default())),
            redactor: redactor.unwrap_or_else(|| Arc::new(DefaultRedactor::default())),
            trait_,
            default_options: defaults,
            replay: OnceLock::new(),
        })
    }

    fn inner(&self) -> Arc<dyn HttpClientInterface> {
        Arc::clone(&self.client) as Arc<dyn HttpClientInterface>
    }

    /// `prepare($method, $url, $options)`.
    fn prepare(&self, method: &str, url: &[u8], options: PhpArray) -> Result<(Vec<u8>, PhpArray)> {
        let (url, options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            options,
            &self.default_options,
            false,
        )?;

        Ok((url.unwrap_or_default().implode(), options))
    }

    /// `describe($url, $options)`: the request the way it is recorded,
    /// with secrets masked and the boundary of a multipart body fixed.
    fn describe(&self, url: &[u8], options: &PhpArray) -> Described {
        let mut headers = match options.get(&Key::from("normalized_headers")) {
            Some(Value::Array(headers)) => normalize_headers_for_redactor(headers),
            _ => PhpArray::new(),
        };
        let mut body = match options.get(&Key::from("body")) {
            Some(Value::String(body)) => Some(body.as_bytes().to_vec()),
            _ => None,
        };

        if let Some(Value::String(content_type)) = first_value(&headers, "content-type")
            && let Some((start, end)) = boundary(content_type.as_bytes())
        {
            let content_type = content_type.as_bytes();
            let fixed = [
                &content_type[..start],
                MULTIPART_BOUNDARY,
                &content_type[end..],
            ]
            .concat();
            if let Some(Value::Array(values)) = headers.get_mut(&Key::from("content-type")) {
                values.insert(Key::Int(0), Value::String(fixed.into()));
            }
            body = body.map(|body| {
                str_replace(
                    &[b"--", &content_type[start..end]].concat(),
                    &[b"--", MULTIPART_BOUNDARY].concat(),
                    &body,
                )
            });
        }

        Described {
            url: self.redactor.redact_url(url),
            body: body.map(|body| self.redactor.redact_body(&body)),
            headers: self.redactor.redact_headers(&headers),
        }
    }

    /// `replay($method, $url, $options, $recordMissing)`.
    fn replay(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
        record_missing: bool,
    ) -> Result<Response> {
        // the replay client never touches the network, so it can safely be fed the fully normalized request: there is no inner client whose own defaults could be shadowed
        let (normalized_url, mut normalized_options) =
            self.prepare(method, url, options.clone())?;
        let recorded = self.describe(&normalized_url, &normalized_options);

        let response = match self.find_response(method, &recorded, record_missing) {
            Ok(response) => response,
            Err(e) if matches!(e.kind(), Kind::HarEntryNotFound) => {
                if record_missing {
                    // the caller's original options, untouched, so the real request below gets them
                    return self.record(method, url, options, false);
                }

                self.configuration.report_miss(method, &recorded.url);

                return Err(e);
            }
            Err(e) => return Err(e),
        };

        // clear the query option before handing the options over, because the URL prepared by this client already carries it and MockHttpClient would otherwise merge it a second time
        normalized_options.insert("query", Value::Array(PhpArray::new()));

        // The client is shared so that multiple responses can be streamed together (AsyncResponse::stream() requires all responses to share one client)
        let replay = self.replay.get_or_init(Replay::new);
        let thread = thread::current().id();
        let replayed = || {
            replay
                .responses
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        replayed().insert(thread, response);

        let client = Arc::clone(&replay.client) as Arc<dyn HttpClientInterface>;
        let response =
            AsyncResponse::new(client, method, &normalized_url, normalized_options, None);
        replayed().remove(&thread);

        Ok(response?)
    }

    /// `findResponse($method, $url, $body, $recordMissing)`.
    fn find_response(
        &self,
        method: &str,
        recorded: &Described,
        record_missing: bool,
    ) -> Result<Response> {
        let path = self.configuration.get_har_file_path();
        if !php2rs_compatibility_tools::value::path::to_path(&path)
            .is_some_and(|path| path.is_file())
        {
            let message = [
                b"No HAR file found at \"".as_slice(),
                &path,
                b"\" for HTTP request \"",
                method.as_bytes(),
                b"\" \"",
                &recorded.url,
                b"\".",
            ]
            .concat();
            return Err(Exception::new(
                Kind::HarEntryNotFound,
                PhpString::from(message),
            ));
        }

        let har = HarFile::from_file(&path)?;

        // when recording is allowed, a request whose recorded responses were all served is a miss, so that e.g. polling until a 202 turns into a 200 records every step instead of replaying the first one forever
        let index = har.find_entry_index(
            method,
            &recorded.url,
            recorded.body.as_deref(),
            &self.configuration.get_consumed_entries(),
            !record_missing,
        )?;
        self.configuration.consume_entry(index);

        har.create_response(index)
    }

    /// `record($method, $url, $options, $rewrite)`.
    fn record(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
        rewrite: bool,
    ) -> Result<Response> {
        // normalized only to compute the HAR key: the real request below keeps the caller's original options, so that the decorated client still applies its own default options
        let (normalized_url, normalized_options) = self.prepare(method, url, options.clone())?;
        let recording = Recording {
            method: method.to_owned(),
            request: self.describe(&normalized_url, &normalized_options),
            rewrite,
            configuration: Arc::clone(&self.configuration),
            redactor: Arc::clone(&self.redactor),
            buffer: Mutex::default(),
        };

        let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
            let result = recording.on_chunk(&chunk, &context).map(|()| chunk);
            let chunks: ChunkIter = Box::new(std::iter::once(result));
            Ok(Some(chunks))
        });

        Ok(AsyncResponse::new(
            self.inner(),
            method,
            url,
            options,
            Some(passthru),
        )?)
    }
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for RecorderHttpClient<C> {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        // the caller's original options are forwarded as is in every mode, so that a client decorated by this one keeps applying its own defaults; normalization only happens internally, to compute the HAR key or feed the replay client
        match self.configuration.get_mode() {
            RecorderMode::Passthrough => Ok(AsyncResponse::new(
                self.inner(),
                method,
                url,
                options,
                None,
            )?),
            RecorderMode::Record => self.record(method, url, options, true),
            RecorderMode::Replay => self.replay(method, url, options, false),
            RecorderMode::Missing => self.replay(method, url, options, true),
        }
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        let client = self.client.with_options(options.clone())?;
        let mut default_options =
            self.trait_
                .merge_default_options(options, &self.default_options, false)?;
        let query = |options: &PhpArray| match options.get(&Key::from("query")) {
            Some(Value::Array(query)) => query.clone(),
            _ => PhpArray::new(),
        };
        let query = merge_default_query(&query(&default_options), &query(&self.default_options))?;
        default_options.insert("query", Value::Array(query));

        Ok(Self {
            client: Arc::new(client),
            configuration: Arc::clone(&self.configuration),
            redactor: Arc::clone(&self.redactor),
            trait_: HttpClientTrait::new(CLASS),
            default_options,
            replay: OnceLock::new(),
        })
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }
}
