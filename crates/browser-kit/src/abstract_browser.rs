//! Port of Symfony\Component\BrowserKit\AbstractBrowser.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit AbstractBrowser.php
//!
//! The abstract and overridable methods (`doRequest()`, `filterRequest()`,
//! `filterResponse()`, `getScript()`) are the [`Client`] trait, which a
//! concrete browser implements; [`AbstractBrowser`] holds the state and
//! the methods upstream implements. There is no Symfony Process component
//! in Rust, so `insulate()` refuses as upstream does without it.

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dom_crawler::{Crawler, Extracted, Form, Link, UriElement, UriResolver};

use crate::cookie_jar::CookieJar;
use crate::error::Error;
use crate::history::History;
use crate::php;
use crate::request::Request;
use crate::response::Response;

/// What a concrete browser implements: how it sends a request.
pub trait Client {
    /// The request type it sends (`object $request`).
    type Request;
    /// The response type it receives (`object $response`).
    type Response;

    /// `doRequest($request)`: sends the request.
    ///
    /// # Errors
    ///
    /// What the application threw.
    fn do_request(&mut self, request: &Self::Request) -> Result<Self::Response, Error>;

    /// `doRequest($request)` for a client that also reads the browser's
    /// cookie jar (`$this->getCookieJar()`, as `HttpBrowser::getHeaders()`
    /// does). The browser calls this one; by default it is
    /// [`do_request()`](Self::do_request).
    ///
    /// # Errors
    ///
    /// What the application threw.
    fn do_request_with_cookie_jar(
        &mut self,
        request: &Self::Request,
        cookie_jar: &mut CookieJar,
    ) -> Result<Self::Response, Error> {
        let _ = cookie_jar;
        self.do_request(request)
    }

    /// `isCrossOriginRedirect()`: called before each request with whether it
    /// follows a redirect to another scheme or authority than the main
    /// request.
    fn set_cross_origin_redirect(&mut self, is_cross_origin_redirect: bool) {
        let _ = is_cross_origin_redirect;
    }

    /// `filterRequest($request)`: the browser's request as this client's
    /// own.
    ///
    /// # Errors
    ///
    /// The request cannot be converted.
    fn filter_request(&mut self, request: &Request) -> Result<Self::Request, Error>;

    /// `filterResponse($response)`: this client's response as the
    /// browser's.
    ///
    /// # Errors
    ///
    /// The response cannot be converted.
    fn filter_response(&mut self, response: &Self::Response) -> Result<Response, Error>;

    /// Called by `insulate($insulated)` before the browser's own checks.
    ///
    /// # Errors
    ///
    /// What the client's `insulate()` throws.
    fn insulate(&mut self, insulated: bool) -> Result<(), Error> {
        let _ = insulated;
        Ok(())
    }

    /// Called by `restart()`, once the cookies and the history are cleared.
    fn restart(&mut self) {}

    /// `getScript($request)`: the PHP script that sends the request in
    /// another process.
    ///
    /// # Errors
    ///
    /// `LogicException`, unless the client overrides it.
    fn get_script(&self, request: &Self::Request) -> Result<String, Error> {
        let _ = request;
        Err(Error::Logic(
            "To insulate requests, you need to override the getScript() method.".to_owned(),
        ))
    }
}

/// The arguments of `request()` after the method and URI.
#[derive(Debug, Clone)]
pub struct RequestOptions {
    /// `$parameters`.
    pub parameters: PhpArray,
    /// `$files`.
    pub files: PhpArray,
    /// `$server`.
    pub server: PhpArray,
    /// `$content`.
    pub content: Option<PhpString>,
    /// `$changeHistory`.
    pub change_history: bool,
}

impl Default for RequestOptions {
    fn default() -> Self {
        Self {
            parameters: PhpArray::new(),
            files: PhpArray::new(),
            server: PhpArray::new(),
            content: None,
            change_history: true,
        }
    }
}

/// What `click()` takes: a link, or a form (a `Link` subclass upstream).
#[derive(Debug, Clone)]
pub enum Clickable {
    Link(Link),
    Form(Form),
}

impl From<Link> for Clickable {
    fn from(link: Link) -> Self {
        Self::Link(link)
    }
}

impl From<Form> for Clickable {
    fn from(form: Form) -> Self {
        Self::Form(form)
    }
}

/// `AbstractBrowser`: a browser over the client `C`.
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
#[derive(Debug)]
pub struct AbstractBrowser<C: Client> {
    client: C,
    history: History,
    cookie_jar: CookieJar,
    server: PhpArray,
    internal_request: Option<Request>,
    request: Option<C::Request>,
    internal_response: Option<Response>,
    response: Option<C::Response>,
    crawler: Option<Crawler>,
    wrap_content_pattern: Option<String>,
    redirect: Option<String>,
    follow_redirects: bool,
    follow_meta_refresh: bool,
    max_redirects: i64,
    redirect_count: i64,
    redirects: HashSet<PhpString>,
    is_main_request: bool,
    main_request_origin: Option<String>,
    is_meta_refresh: bool,
    is_referer_set_by_user: bool,
}

/// `\sprintf('The "request()" method must be called before "%s()".', __METHOD__)`.
fn not_requested(method: &str) -> Error {
    Error::BadMethodCall(format!(
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::{method}()\"."
    ))
}

impl<C: Client> AbstractBrowser<C> {
    /// `new Browser($server, $history, $cookieJar)`.
    pub fn new(
        client: C,
        server: &PhpArray,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> Self {
        let mut browser = Self {
            client,
            history: history.unwrap_or_default(),
            cookie_jar: cookie_jar.unwrap_or_default(),
            server: PhpArray::new(),
            internal_request: None,
            request: None,
            internal_response: None,
            response: None,
            crawler: None,
            wrap_content_pattern: None,
            redirect: None,
            follow_redirects: true,
            follow_meta_refresh: false,
            max_redirects: -1,
            redirect_count: 0,
            redirects: HashSet::new(),
            is_main_request: true,
            main_request_origin: None,
            is_meta_refresh: false,
            is_referer_set_by_user: false,
        };
        browser.set_server_parameters(server);
        browser
    }

    /// The client.
    pub fn client(&self) -> &C {
        &self.client
    }

    /// The client, to change.
    pub fn client_mut(&mut self) -> &mut C {
        &mut self.client
    }

    /// `followRedirects($followRedirects)`.
    pub fn follow_redirects(&mut self, follow_redirects: bool) {
        self.follow_redirects = follow_redirects;
    }

    /// `followMetaRefresh($followMetaRefresh)`.
    pub fn follow_meta_refresh(&mut self, follow_meta_refresh: bool) {
        self.follow_meta_refresh = follow_meta_refresh;
    }

    /// `isFollowingRedirects()`.
    pub fn is_following_redirects(&self) -> bool {
        self.follow_redirects
    }

    /// `setMaxRedirects($maxRedirects)`: `-1` (any negative) for no limit;
    /// a limit also turns following redirects on.
    pub fn set_max_redirects(&mut self, max_redirects: i64) {
        self.max_redirects = if max_redirects < 0 { -1 } else { max_redirects };
        self.follow_redirects = -1 != self.max_redirects;
    }

    /// `getMaxRedirects()`.
    pub fn get_max_redirects(&self) -> i64 {
        self.max_redirects
    }

    /// `insulate($insulated)`: requests run in this process only, so
    /// `insulated` must be `false`. (A method, as upstream's.)
    ///
    /// # Errors
    ///
    /// `LogicException` for `true`: requests cannot run in another PHP
    /// process here, as upstream without the Process component.
    pub fn insulate(&mut self, insulated: bool) -> Result<(), Error> {
        self.client.insulate(insulated)?;
        if insulated {
            return Err(Error::Logic("Unable to isolate requests as the Symfony Process Component is not installed. Try running \"composer require symfony/process\".".to_owned()));
        }
        Ok(())
    }

    /// `setServerParameters($server)`: `HTTP_USER_AGENT` is `Symfony
    /// BrowserKit` unless `server` sets it.
    pub fn set_server_parameters(&mut self, server: &PhpArray) {
        let mut defaults = PhpArray::new();
        defaults.insert(
            "HTTP_USER_AGENT",
            Value::String("Symfony BrowserKit".into()),
        );
        self.server = php::array_merge(&defaults, server);
    }

    /// `setServerParameter($key, $value)`.
    pub fn set_server_parameter(&mut self, key: &str, value: &str) {
        self.server.insert(key, Value::String(value.into()));
    }

    /// `getServerParameter($key, $default)`.
    pub fn get_server_parameter(&self, key: &str, default: Value) -> Value {
        match self.server.get(&Key::from(key)) {
            Some(Value::Null) | None => default,
            Some(value) => value.clone(),
        }
    }

    /// `xmlHttpRequest()`: `request()` with `HTTP_X_REQUESTED_WITH:
    /// XMLHttpRequest`.
    ///
    /// # Errors
    ///
    /// As [`Self::request`].
    pub fn xml_http_request(
        &mut self,
        method: &str,
        uri: &str,
        mut options: RequestOptions,
    ) -> Result<Crawler, Error> {
        add_default(
            &mut options.server,
            "HTTP_X_REQUESTED_WITH",
            "XMLHttpRequest",
        );
        self.request(method, uri, options)
    }

    /// `jsonRequest()`: `request()` with the parameters as JSON content.
    ///
    /// # Errors
    ///
    /// As [`Self::request`]; `\TypeError` when the parameters cannot be
    /// encoded.
    pub fn json_request(
        &mut self,
        method: &str,
        uri: &str,
        parameters: &PhpArray,
        mut server: PhpArray,
        change_history: bool,
    ) -> Result<Crawler, Error> {
        let content = php2rs_compatibility_tools::value::json::encode(
            &Value::Array(parameters.clone()),
            php2rs_compatibility_tools::value::json::JSON_PRESERVE_ZERO_FRACTION,
            512,
        )
        .ok()
        .and_then(|encoded| encoded.json);
        let Some(content) = content else {
            return Err(Error::Thrown(
                php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "{}::request(): Argument #6 ($content) must be of type ?string, bool given",
                        "Symfony\\Component\\BrowserKit\\AbstractBrowser"
                    ),
                    0,
                ),
            ));
        };

        add_default(&mut server, "CONTENT_TYPE", "application/json");
        add_default(&mut server, "HTTP_ACCEPT", "application/json");

        self.request(
            method,
            uri,
            RequestOptions {
                server,
                content: Some(content.into()),
                change_history,
                ..RequestOptions::default()
            },
        )
    }

    /// `getHistory()`.
    pub fn get_history(&self) -> &History {
        &self.history
    }

    /// `getHistory()`, to change.
    pub fn get_history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// `getCookieJar()`.
    pub fn get_cookie_jar(&mut self) -> &mut CookieJar {
        &mut self.cookie_jar
    }

    /// `getCrawler()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`: no request was made.
    pub fn get_crawler(&self) -> Result<&Crawler, Error> {
        self.crawler
            .as_ref()
            .ok_or_else(|| not_requested("getCrawler"))
    }

    /// `wrapContent($pattern)`: a `sprintf()` pattern the content of each
    /// response is put in before it is parsed; `None` for none.
    pub fn wrap_content(&mut self, pattern: Option<&str>) {
        self.wrap_content_pattern = pattern.map(str::to_owned);
    }

    /// `getInternalResponse()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`: no request was made.
    pub fn get_internal_response(&self) -> Result<&Response, Error> {
        self.internal_response
            .as_ref()
            .ok_or_else(|| not_requested("getInternalResponse"))
    }

    /// `getResponse()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`: no request was made.
    pub fn get_response(&self) -> Result<&C::Response, Error> {
        self.response
            .as_ref()
            .ok_or_else(|| not_requested("getResponse"))
    }

    /// `getInternalRequest()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`: no request was made.
    pub fn get_internal_request(&self) -> Result<&Request, Error> {
        self.internal_request
            .as_ref()
            .ok_or_else(|| not_requested("getInternalRequest"))
    }

    /// `getRequest()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`: no request was made.
    pub fn get_request(&self) -> Result<&C::Request, Error> {
        self.request
            .as_ref()
            .ok_or_else(|| not_requested("getRequest"))
    }

    /// `click($link, $serverParameters)`: follows a link, or submits a
    /// form.
    ///
    /// # Errors
    ///
    /// As [`Self::request`]; the link's URI cannot be built.
    pub fn click(
        &mut self,
        link: impl Into<Clickable>,
        server_parameters: PhpArray,
    ) -> Result<Crawler, Error> {
        match link.into() {
            Clickable::Form(form) => self.submit(form, &PhpArray::new(), server_parameters),
            Clickable::Link(link) => {
                let uri = link.get_uri()?;
                self.request(
                    &link.get_method(),
                    &uri,
                    RequestOptions {
                        server: server_parameters,
                        ..RequestOptions::default()
                    },
                )
            }
        }
    }

    /// `clickLink($linkText, $serverParameters)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` before a request; `InvalidArgumentException`
    /// when there is no such link; as [`Self::click`].
    pub fn click_link(
        &mut self,
        link_text: &str,
        server_parameters: PhpArray,
    ) -> Result<Crawler, Error> {
        let crawler = self
            .crawler
            .as_ref()
            .ok_or_else(|| not_requested("clickLink"))?;
        let link = crawler.select_link(link_text).link("GET")?;
        self.click(link, server_parameters)
    }

    /// `submit($form, $values, $serverParameters)`.
    ///
    /// # Errors
    ///
    /// As [`Self::request`]; a value the form cannot take.
    pub fn submit(
        &mut self,
        mut form: Form,
        values: &PhpArray,
        server_parameters: PhpArray,
    ) -> Result<Crawler, Error> {
        form.set_values(values)?;
        let uri = form.get_uri()?;
        self.request(
            &form.get_method(),
            &uri,
            RequestOptions {
                parameters: form.get_php_values(),
                files: form.get_php_files(),
                server: server_parameters,
                ..RequestOptions::default()
            },
        )
    }

    /// `submitForm($button, $fieldValues, $method, $serverParameters)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` before a request; `InvalidArgumentException`
    /// when there is no such button; as [`Self::submit`].
    pub fn submit_form(
        &mut self,
        button: &str,
        field_values: &PhpArray,
        method: &str,
        server_parameters: PhpArray,
    ) -> Result<Crawler, Error> {
        let crawler = self
            .crawler
            .as_ref()
            .ok_or_else(|| not_requested("submitForm"))?;
        let button_node = crawler.select_button(button);

        if 0 == button_node.count() {
            return Err(Error::InvalidArgument(format!(
                "There is no button with \"{button}\" as its content, id, value or name."
            )));
        }

        let form = button_node.form(Some(field_values), Some(method))?;

        self.submit(form, &PhpArray::new(), server_parameters)
    }

    /// `request($method, $uri, ...)`: sends a request, follows redirects
    /// (and meta refreshes) as set, and returns the crawler of the
    /// response.
    ///
    /// # Errors
    ///
    /// What the client or the application threw; `LogicException` past the
    /// maximum number of redirects; the response cannot be parsed.
    #[expect(clippy::too_many_lines, reason = "upstream's method, step by step")]
    pub fn request(
        &mut self,
        method: &str,
        uri: &str,
        options: RequestOptions,
    ) -> Result<Crawler, Error> {
        if self.is_main_request {
            self.redirect_count = 0;
        } else {
            self.redirect_count += 1;
        }

        let original_uri = uri;

        let mut uri = self.get_absolute_uri(uri)?;

        let mut server = php::array_merge(&self.server, &options.server);

        if !self.is_main_request && method.eq_ignore_ascii_case("GET") {
            // Avoid restoring default body headers on subsequent redirects.
            let previous = self
                .internal_request
                .as_ref()
                .filter(|previous| previous.get_method().eq_ignore_ascii_case("GET"))
                .map(Request::get_server);
            server = server
                .iter()
                .filter(|(key, _)| {
                    !is_body_header(key)
                        || previous
                            .and_then(|previous| previous.get(key))
                            .is_some_and(|value| !matches!(value, Value::Null))
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
        }

        let original = php::parse_url(original_uri);
        let http_host = server.get(&Key::from("HTTP_HOST")).cloned();
        if let Some(host) = http_host.filter(Value::is_truthy)
            && original.as_ref().and_then(|u| u.host.as_ref()).is_none()
        {
            let extracted = extract_host(&uri).unwrap_or_default();
            for scheme in ["https://", "http://"] {
                if let Some(rest) = uri.strip_prefix(scheme)
                    && let Some(path) = rest.strip_prefix(extracted.as_str())
                {
                    uri = format!("{scheme}{}{path}", php::to_text(&host));
                    break;
                }
            }
        }

        if let Some(https) = server
            .get(&Key::from("HTTPS"))
            .filter(|v| !matches!(v, Value::Null))
            && original.as_ref().and_then(|u| u.scheme.as_ref()).is_none()
        {
            let scheme = php::parse_url(&uri)
                .and_then(|u| php::part(u.scheme.as_ref()))
                .unwrap_or_default();
            if let Some(rest) = uri.strip_prefix(scheme.as_str()) {
                uri = format!("{}{rest}", if https.is_truthy() { "https" } else { "http" });
            }
        }

        let has_referer = server
            .get(&Key::from("HTTP_REFERER"))
            .is_some_and(|referer| !matches!(referer, Value::Null));
        if self.is_main_request {
            self.is_referer_set_by_user = has_referer;
        }

        if !has_referer && !self.history.is_empty() {
            let referer = self.history.current()?;
            // RFC 9110 forbids the userinfo and the fragment in the Referer header
            let referer = without_userinfo_and_fragment(referer.get_uri());
            server.insert("HTTP_REFERER", Value::String(referer.into()));
        }

        if !server
            .get(&Key::from("HTTP_HOST"))
            .is_some_and(Value::is_truthy)
        {
            server.insert(
                "HTTP_HOST",
                extract_host(&uri).map_or(Value::Null, |h| Value::String(h.into())),
            );
        }

        let scheme = php::parse_url(&uri).and_then(|u| php::part(u.scheme.as_ref()));
        server.insert("HTTPS", Value::Bool(scheme.as_deref() == Some("https")));

        let origin = origin(&uri);
        if self.is_main_request {
            self.main_request_origin = Some(origin.clone());
        }
        self.client
            .set_cross_origin_redirect(self.main_request_origin.as_ref() != Some(&origin));

        if !self.is_main_request && !self.is_referer_set_by_user {
            apply_referrer_policy(&mut server, &origin, scheme.as_deref() == Some("https"));
        }

        let cookies = self.cookie_jar.all_values(&uri);
        let internal_request = Request::new(
            &uri,
            method,
            options.parameters,
            options.files,
            cookies,
            server,
            options.content,
        );

        let request = self.client.filter_request(&internal_request)?;
        self.request = Some(request);

        if options.change_history {
            self.history.add(&internal_request);
        }
        self.internal_request = Some(internal_request);

        let Some(request) = self.request.as_ref() else {
            return Err(not_requested("getRequest"));
        };
        let response = self
            .client
            .do_request_with_cookie_jar(request, &mut self.cookie_jar)?;
        let internal_response = self.client.filter_response(&response)?;
        self.response = Some(response);

        self.cookie_jar
            .update_from_response(&internal_response, Some(&uri));

        let status = internal_response.get_status_code();

        self.redirect = if (300..400).contains(&status) {
            internal_response.get_header("Location")
        } else {
            None
        };

        let content_type = internal_response
            .get_header("Content-Type")
            .unwrap_or_default();
        let mut response_content = internal_response.get_content().as_bytes().to_vec();
        self.internal_response = Some(internal_response);

        if self.follow_redirects && self.redirect.as_deref().is_some_and(|uri| !uri.is_empty()) {
            self.redirects.insert(self.history.current()?.serialize());

            let crawler = self.follow_redirect()?;
            self.crawler = Some(crawler.clone());
            return Ok(crawler);
        }

        if let Some(pattern) = &self.wrap_content_pattern
            && php::truthy_str(pattern)
        {
            response_content = php::sprintf_s(pattern.as_bytes(), &[&response_content])?;
        }
        let request_uri = self
            .internal_request
            .as_ref()
            .map_or_else(String::new, |r| r.get_uri().to_owned());
        self.crawler = Some(Self::create_crawler_from_content(
            &request_uri,
            &response_content,
            &content_type,
        )?);

        // Check for meta refresh redirect
        if self.follow_meta_refresh
            && let Some(redirect) = self.get_meta_refresh_url()?
        {
            self.redirect = Some(redirect);
            self.redirects.insert(self.history.current()?.serialize());
            self.is_meta_refresh = true;
            let crawler = self.follow_redirect()?;
            self.crawler = Some(crawler);
        }

        self.get_crawler().cloned()
    }

    /// `createCrawlerFromContent($uri, $content, $type)`.
    ///
    /// # Errors
    ///
    /// The content cannot be parsed.
    pub fn create_crawler_from_content(
        uri: &str,
        content: &[u8],
        r#type: &str,
    ) -> Result<Crawler, Error> {
        let mut crawler = Crawler::new(None, Some(uri), None)?;
        crawler.add_content(content, Some(r#type))?;
        Ok(crawler)
    }

    /// `back()`: the previous request that was not redirected, again.
    ///
    /// # Errors
    ///
    /// `LogicException` on the first page; as [`Self::request`].
    pub fn back(&mut self) -> Result<Crawler, Error> {
        let mut request = self.history.back()?;
        while self.redirects.contains(&request.serialize()) {
            request = self.history.back()?;
        }
        self.request_from_request(&request, false)
    }

    /// `forward()`: the next request that was not redirected, again.
    ///
    /// # Errors
    ///
    /// `LogicException` on the last page; as [`Self::request`].
    pub fn forward(&mut self) -> Result<Crawler, Error> {
        let mut request = self.history.forward()?;
        while self.redirects.contains(&request.serialize()) {
            request = self.history.forward()?;
        }
        self.request_from_request(&request, false)
    }

    /// `reload()`: the current request, again.
    ///
    /// # Errors
    ///
    /// `LogicException` when the history is empty; as [`Self::request`].
    pub fn reload(&mut self) -> Result<Crawler, Error> {
        let request = self.history.current()?;
        self.request_from_request(&request, false)
    }

    /// `followRedirect()`.
    ///
    /// # Errors
    ///
    /// `LogicException`: the request was not redirected, or the maximum
    /// number of redirects was reached; as [`Self::request`].
    pub fn follow_redirect(&mut self) -> Result<Crawler, Error> {
        let is_meta_refresh = std::mem::take(&mut self.is_meta_refresh);

        let Some(redirect) = self.redirect.clone() else {
            return Err(Error::Logic("The request was not redirected.".to_owned()));
        };

        if -1 != self.max_redirects && self.redirect_count > self.max_redirects {
            self.redirect_count = 0;
            return Err(Error::Logic(format!(
                "The maximum number ({}) of redirections was reached.",
                self.max_redirects
            )));
        }

        let request = self.get_internal_request()?.clone();
        let status = self.get_internal_response()?.get_status_code();

        let method = request.get_method();
        let switch_to_get = match status {
            301 | 302 => method.eq_ignore_ascii_case("POST"),
            303 => !is_get_or_head(method),
            _ => false,
        };

        let (method, files, content) = if is_meta_refresh || switch_to_get {
            ("GET".to_owned(), PhpArray::new(), None)
        } else {
            (
                method.to_owned(),
                request.get_files().clone(),
                request.get_content().cloned(),
            )
        };

        let parameters = if is_get_or_head(&method) {
            // Don't forward query parameters to the redirection URI
            PhpArray::new()
        } else {
            request.get_parameters().clone()
        };

        let mut server = update_server_from_uri(request.get_server().clone(), &redirect);

        // Authorization and Cookie headers MUST NOT follow redirects to another scheme or authority
        if origin(&self.get_absolute_uri(&redirect)?) != origin(request.get_uri()) {
            server = server
                .iter()
                .filter(|(key, _)| !is_credentials(key))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
        }

        self.is_main_request = false;

        let response = self.request(
            &method,
            &redirect,
            RequestOptions {
                parameters,
                files,
                server,
                content,
                change_history: true,
            },
        );

        self.is_main_request = true;

        response
    }

    /// `getMetaRefreshUrl()`: the URL of the first valid
    /// `<meta http-equiv="refresh">` in the head, when it has no delay (see
    /// the shared declarative refresh steps of the HTML standard).
    fn get_meta_refresh_url(&self) -> Result<Option<String>, Error> {
        let meta_refresh = self
            .get_crawler()?
            .filter("head meta[http-equiv=\"refresh\"]")?;
        // `(?|...)` (branch reset) as three groups, one of which matched.
        let (Ok(refresh), Ok(url)) = (
            php2rs_compatibility_tools::regex::Pcre::new(
                br"/^[\t\n\f\r ]*+(?:([0-9]++)|(?=\.))[0-9.]*+(?:(?=[;,\t\n\f\r ])[\t\n\f\r ]*+[;,]?[\t\n\f\r ]*+(.*+))?+\z/s",
            ),
            php2rs_compatibility_tools::regex::Pcre::new(
                br#"/^(?:url[\t\n\f\r ]*+=[\t\n\f\r ]*+)?+(?:'([^']*+)|"([^"]*+)|(.*+)).*+\z/is"#,
            ),
        ) else {
            return Ok(None);
        };
        for content in meta_refresh.extract(&["content"]) {
            let content = match content {
                Extracted::One(content) => content,
                Extracted::Many(mut many) => many.pop().unwrap_or_default(),
            };
            let Ok(Some(groups)) = refresh.captures_from(content.as_bytes(), 0) else {
                continue;
            };
            let group = |at: usize| {
                groups
                    .get(at)
                    .copied()
                    .flatten()
                    .map_or("", |(start, end)| &content[start..end])
            };
            let (delay, target) = (group(1), group(2));
            let target = match url.captures_from(target.as_bytes(), 0) {
                Ok(Some(groups)) => groups
                    .iter()
                    .skip(1)
                    .flatten()
                    .next()
                    .map_or(target, |(start, end)| &target[*start..*end]),
                _ => target,
            };
            let target = target
                .trim_matches(|c| c <= ' ')
                .replace(['\t', '\r', '\n'], "");

            if target
                .get(..11)
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("javascript:"))
            {
                continue;
            }

            // The first valid refresh wins, and it is followed only when it has a URL and no delay
            let is_immediate = delay.trim_start_matches('0').is_empty();
            return Ok(Some(target).filter(|target| is_immediate && !target.is_empty()));
        }
        Ok(None)
    }

    /// `restart()`: clears the cookies and the history.
    pub fn restart(&mut self) {
        self.cookie_jar.clear();
        self.history.clear();
        self.client.restart();
    }

    /// `getAbsoluteUri($uri)`: `uri` resolved against the current request,
    /// or against `http(s)://<HTTP_HOST or localhost>/`.
    ///
    /// # Errors
    ///
    /// None in practice: the history is read only when it is not empty.
    pub fn get_absolute_uri(&self, uri: &str) -> Result<String, Error> {
        // already absolute?
        for scheme in ["http://", "https://"] {
            if let Some((start, rest)) = uri.split_at_checked(scheme.len())
                && start.eq_ignore_ascii_case(scheme)
            {
                return Ok(format!("{scheme}{rest}"));
            }
        }

        let current_uri = if self.history.is_empty() {
            let https = self
                .server
                .get(&Key::from("HTTPS"))
                .is_some_and(|v| !matches!(v, Value::Null));
            let host = match self.server.get(&Key::from("HTTP_HOST")) {
                Some(Value::Null) | None => "localhost".to_owned(),
                Some(host) => php::to_text(host),
            };
            format!("http{}://{host}/", if https { "s" } else { "" })
        } else {
            self.history.current()?.get_uri().to_owned()
        };

        // protocol relative URL
        if !uri.trim_matches('/').is_empty() && uri.starts_with("//") {
            let scheme = php::parse_url(&current_uri)
                .and_then(|u| php::part(u.scheme.as_ref()))
                .unwrap_or_default();
            return Ok(format!("{scheme}:{uri}"));
        }

        // a path made of slashes only
        if uri.starts_with("//") {
            return Ok(format!("{}{uri}", scheme_and_host(&current_uri)));
        }

        // Escape colons so that UriResolver doesn't read them as a scheme or a port.
        let escape = |uri: &str| uri.replace('%', "%25").replace(':', "%3A");
        let resolved = UriResolver::resolve(&escape(uri), Some(&escape(&current_uri)))?;
        Ok(resolved.replace("%3A", ":").replace("%25", "%"))
    }

    /// `requestFromRequest($request, $changeHistory)`.
    ///
    /// # Errors
    ///
    /// As [`Self::request`].
    pub fn request_from_request(
        &mut self,
        request: &Request,
        change_history: bool,
    ) -> Result<Crawler, Error> {
        self.request(
            request.get_method(),
            request.get_uri(),
            RequestOptions {
                parameters: request.get_parameters().clone(),
                files: request.get_files().clone(),
                server: request.get_server().clone(),
                content: request.get_content().cloned(),
                change_history,
            },
        )
    }
}

/// `$server += [$name => $value]`.
fn add_default(server: &mut PhpArray, name: &str, value: &str) {
    if !server.contains_key(&Key::from(name)) {
        server.insert(name, Value::String(value.into()));
    }
}

/// `\in_array(strtoupper($method), ['GET', 'HEAD'], true)`.
fn is_get_or_head(method: &str) -> bool {
    method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD")
}

/// `/^(?:HTTP_)?CONTENT_(?:TYPE|LENGTH|ENCODING|LANGUAGE|LOCATION)$/i`:
/// a header that describes the body of a request.
fn is_body_header(key: &Key) -> bool {
    let name = key.bytes().to_ascii_uppercase();
    let name = name.strip_prefix(b"HTTP_").unwrap_or(&name);
    // `$` also matches before a last newline
    let name = name.strip_suffix(b"\n").unwrap_or(name);
    matches!(
        name,
        b"CONTENT_TYPE"
            | b"CONTENT_LENGTH"
            | b"CONTENT_ENCODING"
            | b"CONTENT_LANGUAGE"
            | b"CONTENT_LOCATION"
    )
}

/// Follows the default referrer policy of browsers on redirects:
/// strict-origin-when-cross-origin.
fn apply_referrer_policy(server: &mut PhpArray, target_origin: &str, is_https: bool) {
    let key = Key::from("HTTP_REFERER");
    let Some(referer) = server
        .get(&key)
        .filter(|referer| !matches!(referer, Value::Null))
        .map(php::to_text)
    else {
        return;
    };
    let referer_origin = origin(&referer);

    if referer_origin.starts_with("https://") && !is_https {
        server.remove(&key);
    } else if target_origin != referer_origin {
        server.insert(
            "HTTP_REFERER",
            Value::String(format!("{referer_origin}/").into()),
        );
    }
}

/// The scheme and authority of `uri`, to compare origins.
fn origin(uri: &str) -> String {
    let scheme = php::parse_url(uri)
        .and_then(|u| php::part(u.scheme.as_ref()))
        .unwrap_or_default();
    format!("{scheme}://{}", extract_host(uri).unwrap_or_default())
}

/// `HTTP_AUTHORIZATION` or `HTTP_COOKIE`, in any case.
fn is_credentials(key: &Key) -> bool {
    let name = key.bytes().to_ascii_lowercase();
    let name: Vec<u8> = name
        .into_iter()
        .map(|b| if b == b'_' { b'-' } else { b })
        .collect();
    matches!(name.as_slice(), b"http-authorization" | b"http-cookie")
}

/// `preg_replace(['{^([^:/?#]++://)[^/?#]*@}', '{#.*}s'], ['$1', ''], $uri)`.
fn without_userinfo_and_fragment(uri: &str) -> String {
    let uri = uri.split('#').next().unwrap_or_default();
    if let Some((scheme, rest)) = uri.split_once("://")
        && !scheme.is_empty()
        && !scheme.contains([':', '/', '?'])
    {
        let authority = rest.find(['/', '?']).unwrap_or(rest.len());
        if let Some(at) = rest[..authority].rfind('@') {
            return format!("{scheme}://{}", &rest[at + 1..]);
        }
    }
    uri.to_owned()
}

/// `preg_replace('{^(.*?//[^/?#]+)[/?#].*$}', '$1', $currentUri)`: the
/// scheme and authority, when a path, query or fragment follows them.
fn scheme_and_host(current_uri: &str) -> &str {
    if current_uri.contains('\n') {
        return current_uri;
    }
    let mut from = 0;
    while let Some(at) = current_uri[from..].find("//") {
        let start = from + at + 2;
        let host = current_uri[start..]
            .find(['/', '?', '#'])
            .map_or(current_uri.len(), |end| start + end);
        if host > start && host < current_uri.len() {
            return &current_uri[..host];
        }
        from = start - 1;
    }
    current_uri
}

/// `updateServerFromUri($server, $uri)`.
fn update_server_from_uri(mut server: PhpArray, uri: &str) -> PhpArray {
    server.insert(
        "HTTP_HOST",
        extract_host(uri).map_or(Value::Null, |h| Value::String(h.into())),
    );
    let scheme = php::parse_url(uri).and_then(|u| php::part(u.scheme.as_ref()));
    let https = match scheme {
        None => server
            .get(&Key::from("HTTPS"))
            .cloned()
            .unwrap_or(Value::Null),
        Some(scheme) => Value::Bool(scheme == "https"),
    };
    server.insert("HTTPS", https);
    server.remove(&Key::from("HTTP_IF_NONE_MATCH"));
    server.remove(&Key::from("HTTP_IF_MODIFIED_SINCE"));
    server
}

/// `extractHost($uri)`: the host, with the port when there is one.
fn extract_host(uri: &str) -> Option<String> {
    let parsed = php::parse_url(uri);
    let host = parsed.as_ref().and_then(|u| php::part(u.host.as_ref()));
    match parsed.and_then(|u| u.port).filter(|p| *p != 0) {
        Some(port) => Some(format!("{}:{port}", host.unwrap_or_default())),
        None => host,
    }
}
