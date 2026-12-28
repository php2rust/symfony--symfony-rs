//! Port of Symfony\Bundle\WebProfilerBundle\EventListener\WebDebugToolbarListener.php:
//! injects the web debug toolbar into the main request's HTML response,
//! links the profile from `X-Debug-Token-Link`, replaces an intercepted
//! redirect by a page that shows it, and wraps an event stream with the
//! `symfony:debug:*` events.
//!
//! Differences that Rust imposes:
//! - The `twig` environment is a [`TemplateRenderer`].
//! - `ob_start($injectToolbar, 8)` around a streamed response's callback
//!   is the same buffer over this thread's recorded output: each echo
//!   adds to the buffer, which goes through the closure once it holds 8
//!   bytes or more, and at the end.
//! - The event stream's debug events read `X-Debug-Token` and
//!   `X-Debug-Token-Link` when the listener wraps the callback (PHP reads
//!   them when the callback runs; nothing changes them in between).
//! - `class_exists(FullStack::class)` is `false`: the `symfony/symfony`
//!   package is not this port.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle EventListener/WebDebugToolbarListener.php

use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_foundation::php::{OutputCall, set_flush_hook, take_flush_hook, with_output};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::server_event::ServerEvent;
use symfony_http_foundation::session::flash::auto_expire_flash_bag::AutoExpireFlashBag;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::streamed_response::Callback;
use symfony_http_kernel::data_collector::dump_data_collector::DumpDataCollector;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, to_thrown};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::{profiler_listener, session_listener};
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_twig_bridge::event_listener::template_attribute_listener::TemplateRenderer;

use crate::csp::{CspHandlerInterface, Nonces};

/// `WebDebugToolbarListener::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\EventListener\\WebDebugToolbarListener";

/// `WebDebugToolbarListener::DISABLED`.
pub const DISABLED: i64 = 1;
/// `WebDebugToolbarListener::ENABLED`.
pub const ENABLED: i64 = 2;

/// What the listener calls on the `DumpDataCollector`: the collector, or
/// a test's mock.
pub trait DumpNonceTarget: Send + Sync {
    /// `getDumpsCount()`.
    fn get_dumps_count(&self) -> i64;

    /// `setNonce($scriptNonce, $styleNonce)`.
    fn set_nonce(&self, script_nonce: Option<&str>, style_nonce: Option<&str>);
}

impl DumpNonceTarget for Mutex<DumpDataCollector> {
    fn get_dumps_count(&self) -> i64 {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_dumps_count()
    }

    fn set_nonce(&self, script_nonce: Option<&str>, style_nonce: Option<&str>) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_nonce(script_nonce, style_nonce);
    }
}

/// A URL generator the listener can share.
pub type SharedUrlGenerator = Arc<dyn UrlGeneratorInterface + Send + Sync>;

/// The constructor's arguments after `$twig`, with upstream's defaults.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream constructor's bool parameters"
)]
pub struct Options {
    /// `$interceptRedirects`.
    pub intercept_redirects: bool,
    /// `$mode`.
    pub mode: i64,
    /// `$urlGenerator`.
    pub url_generator: Option<SharedUrlGenerator>,
    /// `$excludedAjaxPaths`.
    pub excluded_ajax_paths: String,
    /// `$cspHandler`.
    pub csp_handler: Option<Arc<dyn CspHandlerInterface>>,
    /// `$dumpDataCollector`.
    pub dump_data_collector: Option<Arc<dyn DumpNonceTarget>>,
    /// `$ajaxReplace`.
    pub ajax_replace: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            intercept_redirects: false,
            mode: ENABLED,
            url_generator: None,
            excluded_ajax_paths: "^/bundles|^/_wdt".to_owned(),
            csp_handler: None,
            dump_data_collector: None,
            ajax_replace: false,
        }
    }
}

/// `final class WebDebugToolbarListener implements EventSubscriberInterface`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct WebDebugToolbarListener {
    twig: Arc<dyn TemplateRenderer>,
    intercept_redirects: bool,
    mode: AtomicI64,
    url_generator: Option<SharedUrlGenerator>,
    excluded_ajax_paths: String,
    csp_handler: Option<Arc<dyn CspHandlerInterface>>,
    dump_data_collector: Option<Arc<dyn DumpNonceTarget>>,
    ajax_replace: bool,
}

impl fmt::Debug for WebDebugToolbarListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebDebugToolbarListener")
            .field("intercept_redirects", &self.intercept_redirects)
            .field("mode", &self.mode)
            .field("excluded_ajax_paths", &self.excluded_ajax_paths)
            .field("ajax_replace", &self.ajax_replace)
            .finish_non_exhaustive()
    }
}

fn twig_throwable(error: &twig::Error) -> Throwable {
    Arc::new(symfony_twig_bridge::service::thrown(error))
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

fn thrown(error: Thrown) -> Throwable {
    Arc::new(error)
}

/// `preg_replace('/\s+/', ' ', $text)`.
fn collapse_whitespace(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut in_space = false;
    for &b in text {
        if matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            if !in_space {
                out.push(b' ');
            }
            in_space = true;
        } else {
            out.push(b);
            in_space = false;
        }
    }
    out
}

/// `stripos()`/`strripos()` of an ASCII needle: the last position.
fn strripos(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len())
        .rev()
        .find(|&i| haystack[i..i + needle.len()].eq_ignore_ascii_case(needle))
}

impl WebDebugToolbarListener {
    /// `new WebDebugToolbarListener($twig, ...)`.
    pub fn new(twig: Arc<dyn TemplateRenderer>, options: Options) -> Self {
        Self {
            twig,
            intercept_redirects: options.intercept_redirects,
            mode: AtomicI64::new(options.mode),
            url_generator: options.url_generator,
            excluded_ajax_paths: options.excluded_ajax_paths,
            csp_handler: options.csp_handler,
            dump_data_collector: options.dump_data_collector,
            ajax_replace: options.ajax_replace,
        }
    }

    /// `isEnabled()`.
    pub fn is_enabled(&self) -> bool {
        DISABLED != self.mode.load(Ordering::SeqCst)
    }

    /// `setMode($mode)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a mode that is neither `DISABLED`
    /// nor `ENABLED`.
    pub fn set_mode(&self, mode: i64) -> Result<(), Thrown> {
        if DISABLED != mode && ENABLED != mode {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "Invalid value provided for mode, use one of \"{CLASS}::DISABLED\" or \"{CLASS}::ENABLED\"."
                ),
                0,
            ));
        }

        self.mode.store(mode, Ordering::SeqCst);
        Ok(())
    }

    /// `applyCspNoncesToDumps($event)`: the nonces of the response for
    /// the dumps that the dump collector writes to the output.
    ///
    /// # Errors
    ///
    /// What generating a nonce throws.
    pub fn apply_csp_nonces_to_dumps(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        if let Some(csp_handler) = &self.csp_handler
            && event.is_main_request()
            && let Some(collector) = &self.dump_data_collector
            && collector.get_dumps_count() > 0
        {
            let nonces = event
                .get_request()
                .with(|request| {
                    event
                        .get_response()
                        .with_mut(|response| csp_handler.get_nonces(request, response))
                })
                .map_err(thrown)?;
            set_nonces(&**collector, Some(&nonces));
        }
        Ok(())
    }

    /// `keepFlashesOfInterceptedRedirects($event)`: the flashes of the
    /// previous request and of this one stay for the request after the
    /// page that shows the redirect.
    ///
    /// # Errors
    ///
    /// What the request's format or the session throws.
    pub fn keep_flashes_of_intercepted_redirects(
        &self,
        event: &ResponseEvent,
    ) -> Result<(), Throwable> {
        let request = event.get_request();
        if !event.is_main_request()
            || !self.intercept_redirects
            || request.with(symfony_http_foundation::request::Request::is_xml_http_request)
            || !event
                .get_response()
                .with(|r| r.is_redirect(None) && r.headers().has("Location"))
            || !is_html(request)?
        {
            return Ok(());
        }

        let Some(session) = started_session(request, true)? else {
            return Ok(());
        };
        let Some(aware) = session.as_flash_bag_aware() else {
            return Ok(());
        };
        let bag = aware.get_flash_bag().map_err(foundation)?;
        if bag.as_any().downcast_ref::<AutoExpireFlashBag>().is_none() {
            return Ok(());
        }
        // keep current flashes for one more request if using AutoExpireFlashBag
        for (kind, messages) in &bag.peek_all().map_err(foundation)? {
            let kind = kind.to_value().to_php_string().unwrap_or_default();
            for (_, message) in messages.as_array().into_iter().flatten() {
                bag.add(&kind.to_string_lossy(), message.clone())
                    .map_err(foundation)?;
            }
        }
        Ok(())
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What rendering a template, the session or the CSP handler throws.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub fn on_kernel_response(&self, event: &mut ResponseEvent) -> Result<(), Throwable> {
        let response = event.get_response().clone();
        let request = event.get_request().clone();
        let mode = self.mode.load(Ordering::SeqCst);

        if let Some(url_generator) = &self.url_generator {
            let token = response.with(|r| {
                r.headers()
                    .has("X-Debug-Token")
                    .then(|| r.headers().get("X-Debug-Token", None))
            });
            if let Some(token) = token {
                let mut parameters = PhpArray::new();
                parameters.insert("token", token.map_or(Value::Null, Value::String));
                let (name, value) = match url_generator.generate(
                    b"_profiler",
                    parameters,
                    ReferenceType::AbsoluteUrl,
                ) {
                    Ok(link) => ("X-Debug-Token-Link", link),
                    Err(e) => {
                        let mut message = e.class().name().as_bytes().to_vec();
                        message.extend_from_slice(b": ");
                        message.extend_from_slice(&collapse_whitespace(e.message().as_bytes()));
                        ("X-Debug-Error", PhpString::from(message))
                    }
                };
                response
                    .with_mut(|r| r.headers_mut().set(name.as_bytes(), value, true))
                    .map_err(foundation)?;
            }
        }

        if !event.is_main_request() {
            return Ok(());
        }

        let nonces = if let Some(csp_handler) = &self.csp_handler {
            let updated = request
                .with(|request| {
                    response
                        .with_mut(|response| csp_handler.update_response_headers(request, response))
                })
                .map_err(thrown)?;

            if let Some(collector) = &self.dump_data_collector
                && collector.get_dumps_count() > 0
            {
                set_nonces(&**collector, updated.as_ref());
            }
            updated
        } else {
            None
        };

        // do not capture redirects or modify XML HTTP Requests
        if request.with(symfony_http_foundation::request::Request::is_xml_http_request) {
            if ENABLED == mode
                && self.ajax_replace
                && !response.with(|r| r.headers().has("Symfony-Debug-Toolbar-Replace"))
            {
                response
                    .with_mut(|r| {
                        r.headers_mut()
                            .set(b"Symfony-Debug-Toolbar-Replace", "1", true)
                    })
                    .map_err(foundation)?;
            }

            return Ok(());
        }

        let intercept = response.with(|r| r.headers().has("X-Debug-Token") && r.is_redirect(None))
            && self.intercept_redirects
            && is_html(&request)?
            && response.with(|r| r.headers().has("Location"));
        if intercept {
            let location = response.with(|r| r.headers().get("Location", None));
            let host = request
                .with_mut(symfony_http_foundation::request::Request::get_scheme_and_http_host)
                .map_err(foundation)?;
            let mut context = PhpArray::new();
            context.insert("location", location.map_or(Value::Null, Value::String));
            context.insert("host", Value::String(host));
            let page = PhpString::from(
                self.twig
                    .render("@WebProfiler/Profiler/toolbar_redirect.html.twig", context)
                    .map_err(|e| twig_throwable(&e))?,
            );

            response
                .with_mut(|r| {
                    if let Some(stream) = r.stream_mut() {
                        stream.set_callback(Arc::new(move || {
                            symfony_http_foundation::streamed_response::echo(page.clone());
                            Ok(())
                        }));
                    } else {
                        r.set_content(Some(page))?;
                    }
                    r.set_status_code(200, None)?;
                    r.headers_mut().remove("Location");
                    Ok(())
                })
                .map_err(foundation)?;
        }

        response.with_mut(Self::wrap_event_stream);

        let skip = response.with(|r| {
            DISABLED == mode
                || !r.headers().has("X-Debug-Token")
                || r.is_redirection()
                || r.binary_file().is_some()
                || (r.headers().has("Content-Type")
                    && !r
                        .headers()
                        .get("Content-Type", None)
                        .unwrap_or_default()
                        .as_bytes()
                        .windows(4)
                        .any(|w| w == b"html"))
        });
        if skip || !is_html(&request)? {
            return Ok(());
        }
        let disposition = response.with(|r| {
            r.headers()
                .get("Content-Disposition", Some(""))
                .unwrap_or_default()
        });
        if strripos(disposition.as_bytes(), b"attachment;").is_some() {
            return Ok(());
        }

        response.with_mut(|r| self.inject_toolbar(r, &request, nonces.as_ref()))
    }

    /// The `EventStreamResponse` part: `symfony:debug:started` before the
    /// callback, `symfony:debug:error` when it throws and
    /// `symfony:debug:finished` after it.
    fn wrap_event_stream(response: &mut Response) {
        if !response.headers().has("X-Debug-Token") {
            return;
        }
        let token = response
            .headers()
            .get("X-Debug-Token", None)
            .unwrap_or_default();
        let link = response
            .headers()
            .get("X-Debug-Token-Link", None)
            .unwrap_or_default();
        let Some(stream) = response.stream_mut() else {
            return;
        };
        let Some(events) = stream.event_stream().cloned() else {
            return;
        };
        let callback = stream.get_callback();
        let wrapped: Callback = Arc::new(move || {
            events.send_event(&mut ServerEvent::new(
                vec![token.clone(), link.clone()],
                Some(PhpString::from("symfony:debug:started")),
                None,
                None,
                None,
            ));
            let result = match &callback {
                Some(callback) => callback(),
                // `$callback()` on null: an `\Error`.
                None => Err(Arc::new(Thrown::new(
                    "Error",
                    "Value of type null is not callable",
                    0,
                ))
                    as symfony_http_foundation::streamed_response::Throwable),
            };
            if result.is_err() {
                events.send_event(&mut ServerEvent::new(
                    "error",
                    Some(PhpString::from("symfony:debug:error")),
                    None,
                    None,
                    None,
                ));
            }
            events.send_event(&mut ServerEvent::new(
                "-",
                Some(PhpString::from("symfony:debug:finished")),
                None,
                None,
                None,
            ));
            result
        });
        stream.set_callback(wrapped);
    }

    /// `injectToolbar($response, $request, $nonces)`.
    ///
    /// # Errors
    ///
    /// What rendering the toolbar throws.
    pub fn inject_toolbar(
        &self,
        response: &mut Response,
        request: &RequestHandle,
        nonces: Option<&Nonces>,
    ) -> Result<(), Throwable> {
        let debug_token = response.headers().get("X-Debug-Token", None);
        let toolbar = ToolbarInjector {
            twig: self.twig.clone(),
            request: request.clone(),
            debug_token,
            nonces: nonces.cloned(),
            // a chunk of a streamed response can start inside a script or a comment, where "<script" is not a tag
            find_scripts: response.stream().is_none(),
            excluded_ajax_paths: self.excluded_ajax_paths.clone(),
        };
        if response.stream().is_none() {
            let content = response.get_content().cloned().unwrap_or_default();
            let injected = toolbar.inject(content.as_bytes())?;
            response
                .set_content(Some(PhpString::from(injected)))
                .map_err(foundation)?;

            return Ok(());
        }

        let Some(stream) = response.stream_mut() else {
            return Ok(());
        };
        let callback = stream.get_callback();
        let toolbar = Arc::new(toolbar);
        stream.set_callback(Arc::new(move || {
            buffered(
                OUTPUT_CHUNK_SIZE,
                &|buffer| toolbar.inject(buffer),
                &|| match &callback {
                    Some(callback) => callback(),
                    None => Err(Arc::new(Thrown::new(
                        "Error",
                        "Value of type null is not callable",
                        0,
                    ))),
                },
            )
        }));
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::KeyedMethods(vec![
                // the session listener saves the session
                SubscribedMethod {
                    method: "keepFlashesOfInterceptedRedirects",
                    priority: Some(-999),
                    before: vec![session_listener::CLASS],
                    ..SubscribedMethod::default()
                },
                // the dump collector can write dumps to the output
                SubscribedMethod {
                    method: "applyCspNoncesToDumps",
                    priority: Some(-1023),
                    before: vec![profiler_listener::CLASS],
                    ..SubscribedMethod::default()
                },
                // needs the X-Debug-Token header
                SubscribedMethod {
                    method: "onKernelResponse",
                    priority: Some(-2048),
                    after: vec![profiler_listener::CLASS],
                    ..SubscribedMethod::default()
                },
            ]),
        )]
    }
}

/// `ob_start($injectToolbar, 8)`: the length of `'</body>'`.
const OUTPUT_CHUNK_SIZE: usize = 8;

/// The `$injectToolbar` closure.
struct ToolbarInjector {
    twig: Arc<dyn TemplateRenderer>,
    request: RequestHandle,
    debug_token: Option<PhpString>,
    nonces: Option<Nonces>,
    find_scripts: bool,
    excluded_ajax_paths: String,
}

impl ToolbarInjector {
    /// `$injectToolbar($buffer)`.
    fn inject(&self, buffer: &[u8]) -> Result<Vec<u8>, Throwable> {
        let Some(pos) = strripos(buffer, b"</body>") else {
            return Ok(buffer.to_vec());
        };
        let html = self.get_toolbar_html()?;
        let script_pos = if self.find_scripts {
            find_script_position(buffer).filter(|script_pos| *script_pos < pos)
        } else {
            None
        };
        let mut out = Vec::with_capacity(buffer.len() + html.len() + 2);
        if let Some(script_pos) = script_pos {
            out.extend_from_slice(&buffer[..script_pos]);
            out.extend(self.get_ajax_interceptor_html()?);
            out.extend_from_slice(&buffer[script_pos..pos]);
        } else {
            out.extend_from_slice(&buffer[..pos]);
        }
        out.push(b'\n');
        out.extend(html.into_iter().filter(|b| *b != b'\n'));
        out.push(b'\n');
        out.extend_from_slice(&buffer[pos..]);
        Ok(out)
    }

    /// `getToolbarHTML($request, $debugToken, $nonces)`.
    fn get_toolbar_html(&self) -> Result<Vec<u8>, Throwable> {
        let mut context = PhpArray::new();
        context.insert("full_stack", Value::Bool(false));
        context.insert(
            "excluded_ajax_paths",
            Value::string(self.excluded_ajax_paths.as_str()),
        );
        context.insert(
            "token",
            self.debug_token.clone().map_or(Value::Null, Value::String),
        );
        context.insert("request", RequestObject::value(self.request.clone()));
        context.insert("csp_script_nonce", self.nonce(|n| &n.csp_script_nonce));
        context.insert("csp_style_nonce", self.nonce(|n| &n.csp_style_nonce));
        self.twig
            .render("@WebProfiler/Profiler/toolbar_js.html.twig", context)
            .map_err(|e| twig_throwable(&e))
    }

    /// `$nonces[...] ?? null`.
    fn nonce(&self, get: fn(&Nonces) -> &Option<PhpString>) -> Value {
        self.nonces
            .as_ref()
            .and_then(|n| get(n).clone())
            .map_or(Value::Null, Value::String)
    }

    /// `getAjaxInterceptorHTML($request, $nonces)`.
    fn get_ajax_interceptor_html(&self) -> Result<Vec<u8>, Throwable> {
        let mut context = PhpArray::new();
        context.insert(
            "excluded_ajax_paths",
            Value::string(self.excluded_ajax_paths.as_str()),
        );
        context.insert("request", RequestObject::value(self.request.clone()));
        context.insert("csp_script_nonce", self.nonce(|n| &n.csp_script_nonce));
        let mut html = self
            .twig
            .render("@WebProfiler/Profiler/ajax_interceptor.html.twig", context)
            .map_err(|e| twig_throwable(&e))?;
        html.retain(|b| *b != b'\n');
        Ok(html)
    }
}

/// The elements whose content is text for the HTML parser.
const RAW_TEXT_ELEMENTS: [&[u8]; 9] = [
    b"script",
    b"title",
    b"textarea",
    b"style",
    b"xmp",
    b"iframe",
    b"noembed",
    b"noframes",
    b"noscript",
];

/// `findScriptPosition($content)`: where the first script element that the
/// browser runs starts. As `preg_match()` that fails, a pattern that hits
/// a limit finds nothing.
fn find_script_position(content: &[u8]) -> Option<usize> {
    let find = |pattern: &[u8], offset: usize| {
        Pcre::new(pattern)
            .ok()?
            .captures_from(content, offset)
            .ok()
            .flatten()
    };
    let mut offset = 0;
    let mut template_depth = 0_usize;

    while let Some(matches) = find(TAG_PATTERN, offset) {
        let group = |i: usize| matches.get(i).copied().flatten();
        let (start, end) = group(0)?;
        offset = end;
        let Some((name_start, name_end)) = group(2) else {
            continue;
        };

        let name = content[name_start..name_end].to_ascii_lowercase();
        if group(1).is_some_and(|(start, end)| start < end) {
            if name == b"template" {
                template_depth = template_depth.saturating_sub(1);
            }

            continue;
        }

        if name == b"script" && template_depth == 0 {
            return Some(start);
        }

        if name == b"template" {
            template_depth += 1;
        } else if RAW_TEXT_ELEMENTS.contains(&name.as_slice()) {
            let end_tag = [
                b"~</",
                name.as_slice(),
                br#"(?=[\s/>])(?:[^>"']++|"[^"]*+"|'[^']*+')*+>~i"#,
            ]
            .concat();
            offset = find(&end_tag, offset)?.first().copied().flatten()?.1;
        }
    }

    None
}

/// `$tagPattern`.
const TAG_PATTERN: &[u8] = br#"~<!--.*?(?:--!?>|$)|<![^>]*+>|<(/?)([a-z][a-z0-9:-]*+)(?=[\s/>])(?:[^>"']++|"[^"]*+"|'[^']*+')*+>~is"#;

/// Runs `callback` inside an output buffer of `chunk_size` whose handler
/// is `handler`, then `ob_end_flush()` (also when the callback throws).
/// An output handler: the buffer's content, then what is output.
type OutputHandler<'a> = &'a dyn Fn(&[u8]) -> Result<Vec<u8>, Throwable>;

fn buffered(
    chunk_size: usize,
    handler: OutputHandler<'_>,
    callback: &dyn Fn() -> Result<(), symfony_http_foundation::streamed_response::Throwable>,
) -> Result<(), symfony_http_foundation::streamed_response::Throwable> {
    let start = with_output(|o| o.calls.len());
    // The buffer keeps flush() from sending its content.
    let hook = take_flush_hook();
    let result = callback();
    set_flush_hook(hook);

    let calls = with_output(|o| o.calls.drain(start..).collect::<Vec<_>>());
    let mut buffer: Vec<u8> = Vec::new();
    let mut out = Vec::with_capacity(calls.len());
    let mut failure = None;
    let mut pass = |buffer: &mut Vec<u8>, out: &mut Vec<OutputCall>| {
        if failure.is_some() {
            buffer.clear();
            return;
        }
        match handler(buffer) {
            Ok(text) => {
                if !text.is_empty() {
                    out.push(OutputCall::Echo(PhpString::from(text)));
                }
            }
            Err(e) => failure = Some(e),
        }
        buffer.clear();
    };
    for call in calls {
        match call {
            OutputCall::Echo(text) => {
                buffer.extend_from_slice(text.as_bytes());
                if buffer.len() >= chunk_size {
                    pass(&mut buffer, &mut out);
                }
            }
            OutputCall::ObFlush => {
                if !buffer.is_empty() {
                    pass(&mut buffer, &mut out);
                }
            }
            // Inside the buffer: nothing reaches the client.
            OutputCall::Flush => {}
            other => out.push(other),
        }
    }
    if !buffer.is_empty() {
        pass(&mut buffer, &mut out);
    }
    with_output(|o| o.calls.extend(out));
    if let Some(e) = failure {
        return Err(Arc::new(to_thrown(e.as_ref())));
    }
    result
}

fn boxed(e: Throwable) -> symfony_event_dispatcher::Throwable {
    Box::new(e)
}

impl Callable for WebDebugToolbarListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let listen: fn(&Self, &mut ResponseEvent) -> Result<(), Throwable> = match method {
            "keepFlashesOfInterceptedRedirects" => {
                |listener, event| listener.keep_flashes_of_intercepted_redirects(event)
            }
            "applyCspNoncesToDumps" => |listener, event| listener.apply_csp_nonces_to_dumps(event),
            "onKernelResponse" => Self::on_kernel_response,
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        let Some(event) = event.downcast_mut::<ResponseEvent>() else {
            return Err(boxed(
                PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::{method}(): Argument #1 ($event) must be of type {}",
                        ResponseEvent::CLASS
                    ),
                )
                .throwable(),
            ));
        };
        listen(self, event).map_err(boxed)
    }
}

impl EventSubscriber for WebDebugToolbarListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}

/// `'html' === $request->getRequestFormat()`.
fn is_html(request: &RequestHandle) -> Result<bool, Throwable> {
    request
        .with_mut(|r| r.get_request_format(Some("html")))
        .map_err(foundation)
        .map(|format| format.is_some_and(|f| f.as_bytes() == b"html"))
}

/// `$dumpDataCollector->setNonce($nonces['csp_script_nonce'],
/// $nonces['csp_style_nonce'])`.
fn set_nonces(collector: &dyn DumpNonceTarget, nonces: Option<&Nonces>) {
    let get = |nonce: Option<&PhpString>| nonce.map(|n| n.to_string_lossy().into_owned());
    let script = get(nonces.and_then(|n| n.csp_script_nonce.as_ref()));
    let style = get(nonces.and_then(|n| n.csp_style_nonce.as_ref()));
    collector.set_nonce(script.as_deref(), style.as_deref());
}

/// `$request->hasSession($skipIfUninitialized)` and
/// `$request->getSession()->isStarted()`: the started session.
fn started_session(
    request: &RequestHandle,
    skip_if_uninitialized: bool,
) -> Result<Option<Arc<dyn SessionInterface>>, Throwable> {
    let session = request.with_mut(|r| {
        if r.has_session(skip_if_uninitialized) {
            r.get_session().map(Some)
        } else {
            Ok(None)
        }
    });
    Ok(session.map_err(foundation)?.filter(|s| s.is_started()))
}

/// Keeps the current flashes for one more request when the session is
/// started and its flash bag is an `AutoExpireFlashBag`.
pub(crate) fn keep_flashes(request: &RequestHandle) -> Result<(), Throwable> {
    let Some(session) = started_session(request, false)? else {
        return Ok(());
    };
    let Some(aware) = session.as_flash_bag_aware() else {
        return Ok(());
    };
    let bag = aware.get_flash_bag().map_err(foundation)?;
    if bag.as_any().downcast_ref::<AutoExpireFlashBag>().is_none() {
        return Ok(());
    }
    // keep current flashes for one more request if using AutoExpireFlashBag
    let flashes = bag.peek_all().map_err(foundation)?;
    bag.set_all(flashes).map_err(foundation)
}
