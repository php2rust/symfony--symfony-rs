//! Port of Symfony\Bundle\WebProfilerBundle\Controller\ProfilerController.php:
//! the profiler pages (panels, search, toolbar, stylesheet, files).
//!
//! The collaborators are traits, so that tests can give stubs as upstream
//! gives mocks: [`ProfilerService`] (what the controller asks of the
//! `Profiler`) and [`TwigService`] (`render()` and the loader's
//! `exists()`).
//!
//! `phpinfoAction()` and `xdebugAction()` show what PHP knows of itself:
//! there is no PHP runtime here, so `phpinfoAction()` answers 404 (as
//! `xdebugAction()` does when Xdebug is not installed).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Controller/ProfilerController.php

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php_value::{PhpArray, PhpObject, PhpString, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DumpDataCollector, ExceptionDataCollector};
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_http_kernel::profiler::{Collector, Find, ProfileRef, Profiler};
use symfony_routing::url_generator::ReferenceType;
use symfony_twig_bridge::event_listener::TemplateRenderer;

use crate::csp::content_security_policy_handler::CspHandlerInterface;
use crate::event_listener::web_debug_toolbar_listener::{SharedUrlGenerator, keep_flashes};
use crate::profiler::template_manager::{ProfilerCollectors, TemplateExists, TemplateManager};

/// What the controller asks of the `Profiler`.
pub trait ProfilerService: ProfilerCollectors {
    /// `disable()`.
    fn disable(&self);

    /// `find($ip, $url, $limit, $method, $start, $end, $statusCode,
    /// $filter)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn find(
        &self,
        criteria: &Find<'_>,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<Vec<PhpArray>, Throwable>;

    /// `loadProfile($token)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn load_profile(&self, token: &str) -> Result<Option<ProfileRef>, Throwable>;
}

impl ProfilerService for Mutex<Profiler> {
    fn disable(&self) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .disable();
    }

    fn find(
        &self,
        criteria: &Find<'_>,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<Vec<PhpArray>, Throwable> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .find(criteria, start, end)
    }

    fn load_profile(&self, token: &str) -> Result<Option<ProfileRef>, Throwable> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .load_profile(token)
    }
}

/// What the controller asks of Twig: `render()` and
/// `getLoader()->exists()`.
pub trait TwigService: TemplateRenderer + TemplateExists {}

impl<T: TemplateRenderer + TemplateExists + ?Sized> TwigService for T {}

/// `ProfilerController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Controller\\ProfilerController";

/// `class ProfilerController`.
pub struct ProfilerController {
    generator: SharedUrlGenerator,
    profiler: Option<Arc<dyn ProfilerService>>,
    twig: Arc<dyn TwigService>,
    templates: PhpArray,
    csp_handler: Option<Arc<dyn CspHandlerInterface>>,
    base_dir: Option<String>,
    template_manager: OnceLock<TemplateManager>,
}

impl fmt::Debug for ProfilerController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfilerController")
            .field("templates", &self.templates)
            .field("base_dir", &self.base_dir)
            .finish_non_exhaustive()
    }
}

/// `new NotFoundHttpException($message)`.
fn not_found(message: impl Into<PhpString>) -> Throwable {
    Arc::new(HttpException::not_found(HttpArgs::message(message)))
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

fn twig_error(error: &twig::Error) -> Throwable {
    Arc::new(symfony_twig_bridge::service::thrown(error))
}

/// `new Response($content, $status, ['Content-Type' => $type])`, and other
/// headers.
fn response(
    content: impl Into<PhpString>,
    status: i64,
    headers: &[(&str, &str)],
) -> Result<Response, Throwable> {
    let bag = ResponseHeaderBag::new(headers.iter().map(|(k, v)| (*k, PhpString::from(*v))))
        .map_err(foundation)?;
    Response::new(Some(content.into()), status, bag).map_err(foundation)
}

/// `new RedirectResponse($url, 302, ['Content-Type' => 'text/html'])`.
fn redirect(url: PhpString) -> Result<Response, Throwable> {
    RedirectResponse::new(url, 302, [("Content-Type", PhpString::from("text/html"))])
        .map(Response::from)
        .map_err(foundation)
}

/// `$request->query->get($key, $default)`.
fn query(request: &RequestHandle, key: &str, default: Value) -> Result<Value, Throwable> {
    request
        .with(|r| r.query().get(key, default))
        .map_err(foundation)
}

/// A query value as `?string` (scalars as strings).
fn string_or_null(value: &Value) -> Option<PhpString> {
    if value.is_null() {
        None
    } else {
        value.to_php_string()
    }
}

/// `$request->query->get('limit')` passed as `?int`: numeric strings are
/// converted; anything else is PHP's `TypeError`.
fn limit_of(value: &Value) -> Result<Option<i64>, Throwable> {
    match value {
        Value::Null => Ok(None),
        Value::Int(i) => Ok(Some(*i)),
        Value::String(s) => s
            .to_string_lossy()
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| -> Throwable {
                Arc::new(php_value::Thrown::new(
                    "TypeError",
                    "Symfony\\Component\\HttpKernel\\Profiler\\Profiler::find(): Argument #3 ($limit) must be of type ?int, string given",
                    0,
                ))
            }),
        Value::Bool(b) => Ok(Some(i64::from(*b))),
        other => Err(Arc::new(php_value::Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\HttpKernel\\Profiler\\Profiler::find(): Argument #3 ($limit) must be of type ?int, {} given",
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `! $request->attributes->getBoolean('_stateless') && $request->hasSession()`.
fn stateful_session(
    request: &RequestHandle,
) -> Result<
    Option<Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface>>,
    Throwable,
> {
    request
        .with_mut(|r| {
            if r.attributes().get_boolean("_stateless", false)? || !r.has_session(false) {
                return Ok(None);
            }
            r.get_session().map(Some)
        })
        .map_err(foundation)
}

/// The `profile_type` filter of `find()`: `$profileType ===
/// $profile['virtual_type']`.
fn type_filter(profile_type: &Value) -> impl Fn(&PhpArray) -> bool + '_ {
    move |profile| {
        profile
            .get(&php_value::Key::from("virtual_type"))
            .is_some_and(|v| v.identical(profile_type))
    }
}

impl ProfilerController {
    /// `new ProfilerController($generator, $profiler, $twig, $templates,
    /// $cspHandler, $baseDir)`.
    #[must_use]
    pub fn new(
        generator: SharedUrlGenerator,
        profiler: Option<Arc<dyn ProfilerService>>,
        twig: Arc<dyn TwigService>,
        templates: PhpArray,
        csp_handler: Option<Arc<dyn CspHandlerInterface>>,
        base_dir: Option<String>,
    ) -> Self {
        Self {
            generator,
            profiler,
            twig,
            templates,
            csp_handler,
            base_dir,
            template_manager: OnceLock::new(),
        }
    }

    /// `homeAction()`: redirects to the last profiles.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// the URL generator throws.
    pub fn home_action(&self) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;

        let mut parameters = PhpArray::new();
        parameters.insert("token", Value::from("empty"));
        parameters.insert("limit", Value::Int(10));
        let url = self.generate(
            b"_profiler_search_results",
            parameters,
            ReferenceType::AbsolutePath,
        )?;
        redirect(url)
    }

    /// `panelAction($request, $token)`: a profiler panel of a profile.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled or the
    /// profile has no such panel, and what the profiler, the template
    /// manager or Twig throws.
    pub fn panel_action(
        &self,
        request: &RequestHandle,
        token: &str,
    ) -> Result<Response, Throwable> {
        let profiler = self.deny_access_if_profiler_disabled()?;

        if let Some(csp_handler) = &self.csp_handler {
            csp_handler.disable_csp();
        }

        let panel = query(request, "panel", Value::Null)?;
        let page = query(request, "page", Value::from("home"))?;
        let mut profile_type = query(request, "type", Value::from("request"))?;

        let mut token = token.to_owned();
        if token == "latest" {
            let filter = type_filter(&profile_type);
            let criteria = Find {
                limit: Some(1),
                filter: Some(&filter),
                ..Find::default()
            };
            if let Some(latest) = profiler.find(&criteria, None, None)?.first()
                && let Some(latest_token) = latest
                    .get(&php_value::Key::from("token"))
                    .and_then(Value::to_php_string)
            {
                token = latest_token.to_string_lossy().into_owned();
            }
        }

        let Some(profile) = profiler.load_profile(&token)? else {
            let mut variables = PhpArray::new();
            variables.insert("about", Value::from("no_token"));
            variables.insert("token", Value::from(token.as_str()));
            variables.insert("request", RequestObject::value(request.clone()));
            variables.insert("profile_type", profile_type);
            return self.render_with_csp_nonces(
                request,
                "@WebProfiler/Profiler/info.html.twig",
                variables,
            );
        };

        profile_type = profile
            .get_virtual_type()
            .map_or_else(|| Value::from("request"), Value::String);

        let panel = match string_or_null(&panel) {
            Some(panel) => panel.to_string_lossy().into_owned(),
            None => Self::default_panel(&profile, &profile_type),
        };

        if !profile.has_collector(&panel) {
            return Err(not_found(format!(
                "Panel \"{panel}\" is not available for token \"{token}\"."
            )));
        }

        let template_manager = self.get_template_manager();
        let template = template_manager.get_name(&profile, &panel)?;
        let mut templates = PhpArray::new();
        for (name, template) in template_manager.get_names(&profile)? {
            templates.insert(name.as_str(), Value::String(template));
        }
        let collector = profile.get_collector(&panel)?;

        let mut variables = PhpArray::new();
        variables.insert("token", Value::from(token.as_str()));
        variables.insert("profile", profile_value(Arc::clone(&profile)));
        variables.insert("collector", collector_value(collector));
        variables.insert("panel", Value::from(panel.as_str()));
        variables.insert("page", page);
        variables.insert("request", RequestObject::value(request.clone()));
        variables.insert("templates", Value::Array(templates));
        variables.insert(
            "is_ajax",
            Value::Bool(request.with(Request::is_xml_http_request)),
        );
        // 1 = original profiler, 2 = Symfony 2.8+ profiler, 3 = Symfony 6.2+ profiler
        variables.insert("profiler_markup_version", Value::Int(3));
        variables.insert("profile_type", profile_type);

        self.render_with_csp_nonces(request, &template.to_string_lossy(), variables)
    }

    /// The panel `panelAction()` shows without a `panel` query parameter:
    /// the profile's type, or the first exception collector with an
    /// exception, or else the last dump collector with dumps.
    fn default_panel(profile: &ProfileRef, profile_type: &Value) -> String {
        let mut panel = profile_type
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for (name, collector) in profile.get_collectors() {
            let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
            let any = collector.as_any();
            if any
                .downcast_ref::<ExceptionDataCollector>()
                .is_some_and(ExceptionDataCollector::has_exception)
            {
                return name;
            }
            if any
                .downcast_ref::<DumpDataCollector>()
                .is_some_and(|dump| dump.get_dumps_count() > 0)
            {
                panel = name;
            }
        }
        panel
    }

    /// `toolbarAction($request, $token)`: the web debug toolbar.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// the session, the profiler, the template manager or Twig throws.
    pub fn toolbar_action(
        &self,
        request: &RequestHandle,
        token: Option<&str>,
    ) -> Result<Response, Throwable> {
        let Some(profiler) = &self.profiler else {
            return Err(not_found("The profiler must be enabled."));
        };

        let stateless = request
            .with(|r| r.attributes().get_boolean("_stateless", false))
            .map_err(foundation)?;
        if !stateless {
            keep_flashes(request)?;
        }

        let Some(token) = token.filter(|t| *t != "empty") else {
            return response("", 200, &[("Content-Type", "text/html")]);
        };

        profiler.disable();

        let Some(profile) = profiler.load_profile(token)? else {
            return response("", 404, &[("Content-Type", "text/html")]);
        };

        let mut parameters = PhpArray::new();
        parameters.insert("token", Value::from(token));
        // An error means that the profiler is not enabled.
        let url = self
            .generator
            .generate(b"_profiler", parameters, ReferenceType::AbsoluteUrl)
            .map_or(Value::Null, Value::String);

        let mut templates = PhpArray::new();
        for (name, template) in self.get_template_manager().get_names(&profile)? {
            templates.insert(name.as_str(), Value::String(template));
        }

        let mut variables = PhpArray::new();
        // class_exists(FullStack::class): symfony/symfony is not installed.
        variables.insert("full_stack", Value::Bool(false));
        variables.insert("request", RequestObject::value(request.clone()));
        variables.insert("profile", profile_value(profile));
        variables.insert("templates", Value::Array(templates));
        variables.insert("profiler_url", url);
        variables.insert("token", Value::from(token));
        // 1 = original toolbar, 2 = Symfony 2.8+ profiler, 3 = Symfony 6.2+ profiler
        variables.insert("profiler_markup_version", Value::Int(3));

        self.render_with_csp_nonces(
            request,
            "@WebProfiler/Profiler/toolbar.html.twig",
            variables,
        )
    }

    /// `toolbarStylesheetAction()`: the toolbar's stylesheet.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// Twig throws.
    pub fn toolbar_stylesheet_action(&self) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;

        if let Some(csp_handler) = &self.csp_handler {
            csp_handler.disable_csp();
        }

        let content = self
            .twig
            .render("@WebProfiler/Profiler/toolbar.css.twig", PhpArray::new())
            .map_err(|e| twig_error(&e))?;
        response(
            content,
            200,
            &[
                ("Content-Type", "text/css"),
                ("Cache-Control", "max-age=600, private"),
            ],
        )
    }

    /// `searchBarAction($request)`: the profiler's search bar.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// the session or Twig throws.
    pub fn search_bar_action(&self, request: &RequestHandle) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;

        if let Some(csp_handler) = &self.csp_handler {
            csp_handler.disable_csp();
        }

        let session = stateful_session(request)?;
        let from_session = |key: &str, default: Value| -> Result<Value, Throwable> {
            session
                .as_ref()
                .map_or(Ok(Value::Null), |s| s.get(key, default).map_err(foundation))
        };

        let mut variables = PhpArray::new();
        for (name, key) in [
            ("token", "_profiler_search_token"),
            ("ip", "_profiler_search_ip"),
            ("method", "_profiler_search_method"),
            ("status_code", "_profiler_search_status_code"),
            ("url", "_profiler_search_url"),
            ("start", "_profiler_search_start"),
            ("end", "_profiler_search_end"),
            ("limit", "_profiler_search_limit"),
        ] {
            let default = from_session(key, Value::Null)?;
            variables.insert(name, query(request, name, default)?);
        }
        variables.insert("request", RequestObject::value(request.clone()));
        let default = from_session("_profiler_search_type", Value::from("request"))?;
        variables.insert("profile_type", query(request, "type", default)?);

        let content = self
            .twig
            .render("@WebProfiler/Profiler/search.html.twig", variables)
            .map_err(|e| twig_error(&e))?;
        response(content, 200, &[("Content-Type", "text/html")])
    }

    /// `searchResultsAction($request, $token)`: the search results.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// the profiler or Twig throws.
    pub fn search_results_action(
        &self,
        request: &RequestHandle,
        token: &str,
    ) -> Result<Response, Throwable> {
        let profiler = self.deny_access_if_profiler_disabled()?;

        if let Some(csp_handler) = &self.csp_handler {
            csp_handler.disable_csp();
        }

        let profile = profiler.load_profile(token)?;

        let ip = query(request, "ip", Value::Null)?;
        let method = query(request, "method", Value::Null)?;
        let status_code = query(request, "status_code", Value::Null)?;
        let url = query(request, "url", Value::Null)?;
        let start = query(request, "start", Value::Null)?;
        let end = query(request, "end", Value::Null)?;
        let limit = query(request, "limit", Value::Null)?;
        let profile_type = query(request, "type", Value::from("request"))?;

        let tokens = Self::find(
            profiler.as_ref(),
            [&ip, &url, &limit, &method, &start, &end, &status_code],
            &profile_type,
        )?;

        let mut variables = PhpArray::new();
        variables.insert("request", RequestObject::value(request.clone()));
        variables.insert("token", Value::from(token));
        variables.insert("profile", profile.map_or(Value::Null, profile_value));
        variables.insert(
            "tokens",
            Value::Array(PhpArray::list(tokens.into_iter().map(Value::Array))),
        );
        variables.insert("ip", ip);
        variables.insert("method", method);
        variables.insert("status_code", status_code);
        variables.insert("url", url);
        variables.insert("start", start);
        variables.insert("end", end);
        variables.insert("limit", limit);
        variables.insert("panel", Value::Null);
        variables.insert("profile_type", profile_type);

        self.render_with_csp_nonces(
            request,
            "@WebProfiler/Profiler/results.html.twig",
            variables,
        )
    }

    /// `$this->profiler->find($ip, $url, $limit, $method, $start, $end,
    /// $statusCode, static fn ($profile) => $profileType ===
    /// $profile['virtual_type'])` with the query values.
    fn find(
        profiler: &dyn ProfilerService,
        [ip, url, limit, method, start, end, status_code]: [&Value; 7],
        profile_type: &Value,
    ) -> Result<Vec<PhpArray>, Throwable> {
        let ip = string_or_null(ip);
        let url = string_or_null(url);
        let method = string_or_null(method);
        let start = string_or_null(start).map(|s| s.to_string_lossy().into_owned());
        let end = string_or_null(end).map(|s| s.to_string_lossy().into_owned());
        let status_code = string_or_null(status_code);
        let filter = type_filter(profile_type);
        let criteria = Find {
            ip: ip.as_ref().map(PhpString::as_bytes),
            url: url.as_ref().map(PhpString::as_bytes),
            limit: limit_of(limit)?,
            method: method.as_ref().map(PhpString::as_bytes),
            start: None,
            end: None,
            status_code: status_code.as_ref().map(PhpString::as_bytes),
            filter: Some(&filter),
        };
        profiler.find(&criteria, start.as_deref(), end.as_deref())
    }

    /// `searchAction($request)`: keeps the search in the session and
    /// redirects to the profile or the results.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, and what
    /// the session, the profiler or the URL generator throws.
    pub fn search_action(&self, request: &RequestHandle) -> Result<Response, Throwable> {
        let profiler = self.deny_access_if_profiler_disabled()?;

        let ip = query(request, "ip", Value::Null)?;
        let method = query(request, "method", Value::Null)?;
        let status_code = query(request, "status_code", Value::Null)?;
        let url = query(request, "url", Value::Null)?;
        let start = query(request, "start", Value::Null)?;
        let end = query(request, "end", Value::Null)?;
        let limit = query(request, "limit", Value::Null)?;
        let token = query(request, "token", Value::Null)?;
        let profile_type = query(request, "type", Value::from("request"))?;

        if let Some(session) = stateful_session(request)? {
            for (key, value) in [
                ("_profiler_search_ip", &ip),
                ("_profiler_search_method", &method),
                ("_profiler_search_status_code", &status_code),
                ("_profiler_search_url", &url),
                ("_profiler_search_start", &start),
                ("_profiler_search_end", &end),
                ("_profiler_search_limit", &limit),
                ("_profiler_search_token", &token),
                ("_profiler_search_type", &profile_type),
            ] {
                session.set(key, value.clone()).map_err(foundation)?;
            }
        }

        if token.is_truthy() {
            let mut parameters = PhpArray::new();
            parameters.insert("token", token);
            return redirect(self.generate(
                b"_profiler",
                parameters,
                ReferenceType::AbsolutePath,
            )?);
        }

        let tokens = Self::find(
            profiler.as_ref(),
            [&ip, &url, &limit, &method, &start, &end, &status_code],
            &profile_type,
        )?;

        let first = tokens
            .first()
            .and_then(|t| t.get(&php_value::Key::from("token")).cloned())
            .unwrap_or_else(|| Value::from("empty"));
        let mut parameters = PhpArray::new();
        parameters.insert("token", first);
        parameters.insert("ip", ip);
        parameters.insert("method", method);
        parameters.insert("status_code", status_code);
        parameters.insert("url", url);
        parameters.insert("start", start);
        parameters.insert("end", end);
        parameters.insert("limit", limit);
        parameters.insert("type", profile_type);
        redirect(self.generate(
            b"_profiler_search_results",
            parameters,
            ReferenceType::AbsolutePath,
        )?)
    }

    /// `phpinfoAction()`: there is no PHP runtime to describe, so the
    /// page is not found once the profiler is checked.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException`.
    pub fn phpinfo_action(&self) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;
        Err(not_found(
            "phpinfo() is not available: there is no PHP runtime.",
        ))
    }

    /// `xdebugAction()`: Xdebug is never installed here.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException`.
    pub fn xdebug_action(&self) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;
        Err(not_found("Xdebug must be installed in version 3."))
    }

    /// `fontAction($fontName)`: the profiler's web font.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled, for
    /// another font or when the font file cannot be read.
    pub fn font_action(&self, font_name: &str) -> Result<Response, Throwable> {
        self.deny_access_if_profiler_disabled()?;
        if font_name != "JetBrainsMono" {
            return Err(not_found(format!(
                "Font file \"{font_name}.woff2\" not found."
            )));
        }

        let font_file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources/fonts")
            .join(format!("{font_name}.woff2"));
        let Ok(content) = std::fs::read(&font_file) else {
            return Err(not_found(format!(
                "Cannot read font file \"{}\".",
                font_file.display()
            )));
        };

        if let Some(profiler) = &self.profiler {
            profiler.disable();
        }

        response(content, 200, &[("Content-Type", "font/woff2")])
    }

    /// `openAction($request)`: the source of a file under the base
    /// directory.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` without a base directory, for a path with
    /// a dot segment or a file that cannot be read; what Twig throws.
    pub fn open_action(&self, request: &RequestHandle) -> Result<Response, Throwable> {
        let Some(base_dir) = &self.base_dir else {
            return Err(not_found("The base dir should be set."));
        };

        if let Some(profiler) = &self.profiler {
            profiler.disable();
        }

        let file = query(request, "file", Value::Null)?;
        let line = query(request, "line", Value::Null)?;
        let file_name = file.to_php_string().unwrap_or_default();
        let file_name = file_name.to_string_lossy().into_owned();

        let full_path = format!("{base_dir}{}{file_name}", std::path::MAIN_SEPARATOR);

        // preg_match("'(^|[/\\\\])\.'", $file)
        let hidden = file_name.as_bytes().iter().enumerate().any(|(i, b)| {
            *b == b'.' && (i == 0 || matches!(file_name.as_bytes()[i - 1], b'/' | b'\\'))
        });
        let readable = std::fs::File::open(&full_path).is_ok();
        if hidden || !readable {
            return Err(not_found(format!(
                "The file \"{file_name}\" cannot be opened."
            )));
        }

        let mut variables = PhpArray::new();
        variables.insert("file_info", FileInfo::value(&full_path));
        variables.insert("file", file);
        variables.insert("line", line);
        self.render_with_csp_nonces(request, "@WebProfiler/Profiler/open.html.twig", variables)
    }

    /// `getTemplateManager()`.
    fn get_template_manager(&self) -> &TemplateManager {
        self.template_manager.get_or_init(|| {
            let profiler: Arc<dyn ProfilerCollectors> = match &self.profiler {
                Some(profiler) => Arc::clone(profiler) as Arc<dyn ProfilerCollectors>,
                None => Arc::new(NoProfiler),
            };
            TemplateManager::new(
                profiler,
                Arc::clone(&self.twig) as Arc<dyn TemplateExists>,
                self.templates.clone(),
            )
        })
    }

    /// `denyAccessIfProfilerDisabled()`: the profiler, disabled for this
    /// request.
    fn deny_access_if_profiler_disabled(&self) -> Result<&Arc<dyn ProfilerService>, Throwable> {
        let Some(profiler) = &self.profiler else {
            return Err(not_found("The profiler must be enabled."));
        };
        profiler.disable();
        Ok(profiler)
    }

    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Throwable> {
        self.generator
            .generate(name, parameters, reference_type)
            .map_err(|e| -> Throwable { Arc::new(e) })
    }

    /// `renderWithCspNonces($request, $template, $variables)`: a
    /// `text/html` response with the rendered template, and the CSP
    /// nonces in the variables.
    fn render_with_csp_nonces(
        &self,
        request: &RequestHandle,
        template: &str,
        mut variables: PhpArray,
    ) -> Result<Response, Throwable> {
        let mut response = response("", 200, &[("Content-Type", "text/html")])?;

        let nonces = match &self.csp_handler {
            Some(csp_handler) => request
                .with(|r| csp_handler.get_nonces(r, &mut response))
                .map_err(|e| -> Throwable { Arc::new(e) })?,
            None => crate::csp::content_security_policy_handler::Nonces::default(),
        };

        variables.insert(
            "csp_script_nonce",
            nonces.csp_script_nonce.map_or(Value::Null, Value::String),
        );
        variables.insert(
            "csp_style_nonce",
            nonces.csp_style_nonce.map_or(Value::Null, Value::String),
        );

        let content = self
            .twig
            .render(template, variables)
            .map_err(|e| twig_error(&e))?;
        response
            .set_content(Some(PhpString::from(content)))
            .map_err(foundation)?;
        Ok(response)
    }
}

/// The template manager's profiler when there is none (PHP would fail on
/// `null->has()`; the controller checks the profiler first).
struct NoProfiler;

impl ProfilerCollectors for NoProfiler {
    fn has(&self, _name: &str) -> bool {
        false
    }
}

/// A collector as a PHP object for the templates: its class, and the
/// collector itself for the Twig runtime.
#[derive(Clone)]
pub struct CollectorObject {
    class: String,
    collector: Collector,
}

impl fmt::Debug for CollectorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CollectorObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl CollectorObject {
    /// The collector a PHP value holds.
    pub fn of(value: &Value) -> Option<Collector> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.collector))
    }
}

impl PhpObject for CollectorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let collector = self
            .collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::iter::once("getName")
            .chain(collector.template_methods())
            .map(str::to_owned)
            .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php_value::Thrown>> {
        let collector = self
            .collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if name.eq_ignore_ascii_case("getName") {
            return Some(Ok(Value::from(collector.get_name())));
        }
        collector.call_template_method(name, arguments)
    }
}

/// `collector` of the panel templates: the collector's class, `getName()`
/// and the getters it gives the templates.
pub fn collector_value(collector: Collector) -> Value {
    let class = collector
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class()
        .to_owned();
    Value::new_object(CollectorObject { class, collector })
}

/// A profile as the PHP object the templates get.
fn profile_value(profile: ProfileRef) -> Value {
    Value::new_object(ProfileObject(profile))
}

/// `new \SplFileInfo($filename)`: `getPathname()`, `getMTime()`,
/// `getSize()`.
#[derive(Debug, Clone)]
struct FileInfo {
    pathname: String,
}

impl FileInfo {
    fn value(pathname: &str) -> Value {
        Value::new_object(Self {
            pathname: pathname.to_owned(),
        })
    }
}

impl PhpObject for FileInfo {
    fn class(&self) -> &'static str {
        "SplFileInfo"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "getPathname".to_owned(),
            "getMTime".to_owned(),
            "getSize".to_owned(),
        ]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php_value::Thrown>> {
        let metadata = || std::fs::metadata(&self.pathname).ok();
        match name.to_ascii_lowercase().as_str() {
            "getpathname" => Some(Ok(Value::from(self.pathname.as_str()))),
            "getmtime" => Some(Ok(metadata()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .map_or(Value::Bool(false), Value::Int))),
            "getsize" => Some(Ok(metadata()
                .and_then(|m| i64::try_from(m.len()).ok())
                .map_or(Value::Bool(false), Value::Int))),
            _ => None,
        }
    }
}
