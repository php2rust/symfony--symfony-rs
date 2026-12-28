//! Port of Symfony\Component\Routing\Matcher\UrlMatcher.php, with
//! UrlMatcherInterface.php: the attributes of the first route of a
//! [`RouteCollection`] that matches a path in a [`RequestContext`].
//!
//! Routes are tried in the collection's order (priorities first). A route
//! matches when its static prefix, path regex (made tolerant of a trailing
//! slash), host regex, condition, trailing slash, scheme and method all
//! agree; the methods and schemes of routes that matched on everything but
//! those are collected for `MethodNotAllowedException` and for the
//! redirecting matcher ([`crate::redirectable_url_matcher`]). The
//! attributes are a PHP array: the route's defaults, overridden by the
//! named matches that are not null, with `_route` (or the
//! `_canonical_route` default) and `_route_mapping`.
//!
//! Each route is compiled once, in [`UrlMatcher::new`]; a route that does
//! not compile fails the match when it is reached, as PHP's lazy
//! `compile()` does. Path and host regexes are compiled once per matcher.
//!
//! A route condition is evaluated by an `ExpressionLanguage` made once
//! per matcher with the providers of
//! [`UrlMatcher::add_expression_language_provider`] ([`Conditions`]), on
//! `context` (a [`RequestContextObject`] of a copy of the context: a setter
//! a condition calls does not change the matcher's context), `request`
//! (the request `matchRequest()` matches, else `createRequest()`'s) and
//! `params` (the route's attributes).
//!
//! `matchRequest()` (RequestMatcherInterface.php) matches the request's
//! path info on a copy of the context filled by
//! [`RequestContext::from_request`]; the matcher's own context is never
//! changed, which is what upstream's `finally` restores. Conditions see a
//! copy of the request as `request`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/UrlMatcher.php Matcher/UrlMatcherInterface.php Matcher/RequestMatcherInterface.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::url::rawurldecode;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_expression_language::{
    ConstantFunctionProvider, ExpressionFunctionProvider, ExpressionLanguage,
};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::compiled_route::CompiledRoute;
use crate::condition_constants;
use crate::exception::{Class, Error, concat};
use crate::php::{isset, preg_match, truthy};
use crate::request_context::RequestContext;
use crate::request_context_object::RequestContextObject;
use crate::route::{Arguments, Route};
use crate::route_collection::RouteCollection;

/// `UrlMatcher::REQUIREMENT_MATCH`, `REQUIREMENT_MISMATCH` and
/// `ROUTE_MATCH`: what `handleRouteRequirements()` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequirementStatus {
    Match,
    Mismatch,
    RouteMatch,
}

impl RequirementStatus {
    /// The constant's value.
    pub fn value(self) -> i64 {
        match self {
            Self::Match => 0,
            Self::Mismatch => 1,
            Self::RouteMatch => 2,
        }
    }
}

/// An `ExpressionFunctionProviderInterface` for route conditions.
pub type ExpressionLanguageProvider = Arc<dyn ExpressionFunctionProvider + Send + Sync>;

/// `ExpressionFunctionProviderInterface`.
const PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface";

/// An expression function provider as a PHP object, the argument of a
/// router's `addExpressionLanguageProvider()`.
pub struct ExpressionLanguageProviderObject {
    class: String,
    provider: ExpressionLanguageProvider,
    methods: Option<ProviderMethods>,
}

/// The other methods of a provider class (`$provider->$name(...)`).
pub type ProviderMethods = Arc<
    dyn Fn(
            &str,
            &[Value],
        ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>>
        + Send
        + Sync,
>;

impl std::fmt::Debug for ExpressionLanguageProviderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpressionLanguageProviderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ExpressionLanguageProviderObject {
    /// The provider as an object of class `class`.
    pub fn value(class: impl Into<String>, provider: ExpressionLanguageProvider) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            provider,
            methods: None,
        }))
    }

    /// The provider as an object of class `class` that has other
    /// methods: `methods(name, arguments)` calls one of them, or gives
    /// `None` for a method the class does not have.
    pub fn with_methods(
        class: impl Into<String>,
        provider: ExpressionLanguageProvider,
        methods: ProviderMethods,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            provider,
            methods: Some(methods),
        }))
    }

    /// The provider of a value that holds one.
    pub fn of(value: &Value) -> Option<ExpressionLanguageProvider> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.provider))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ExpressionLanguageProviderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(PROVIDER_INTERFACE)
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        self.methods.as_ref()?(name, arguments)
    }
}

/// `$expressionLanguageProviders` and `getExpressionLanguage()`: the
/// `ExpressionLanguage` of route conditions, made when the first condition
/// needs it with the providers added before.
#[derive(Clone, Default)]
pub(crate) struct Conditions {
    providers: Vec<ExpressionLanguageProvider>,
    language: OnceLock<Arc<ExpressionLanguage>>,
}

impl std::fmt::Debug for Conditions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Conditions")
            .field("providers", &self.providers.len())
            .finish_non_exhaustive()
    }
}

impl Conditions {
    /// `addExpressionLanguageProvider($provider)`.
    pub(crate) fn add_provider(&mut self, provider: ExpressionLanguageProvider) {
        self.providers.push(provider);
    }

    /// `getExpressionLanguage()`: `new ExpressionLanguage(null, [new
    /// ConstantFunctionProvider(['*', '*::*']),
    /// ...$this->expressionLanguageProviders])`, once.
    pub(crate) fn language(&self) -> Result<Arc<ExpressionLanguage>, Error> {
        if let Some(language) = self.language.get() {
            return Ok(Arc::clone(language));
        }
        let constants = ConstantFunctionProvider::new(
            &["*", "*::*"],
            Arc::new(condition_constants::current()),
        )?;
        let mut providers: Vec<&dyn ExpressionFunctionProvider> = vec![&constants];
        providers.extend(
            self.providers
                .iter()
                .map(|p| &**p as &dyn ExpressionFunctionProvider),
        );
        let language = Arc::new(ExpressionLanguage::with(None, &providers)?);
        Ok(Arc::clone(self.language.get_or_init(|| language)))
    }

    /// `getExpressionLanguage()->compile($condition, ['context',
    /// 'request', 'params'])`.
    pub(crate) fn compile(&self, condition: &PhpString) -> Result<PhpString, Error> {
        let names = PhpArray::list(
            ["context", "request", "params"]
                .into_iter()
                .map(Value::from),
        );
        Ok(self
            .language()?
            .compile(condition.to_string_lossy().into_owned(), &names)?)
    }

    /// Whether `$condition` evaluates to a truthy value on `context`,
    /// `request` and `params`.
    pub(crate) fn evaluate(
        &self,
        condition: &PhpString,
        context: &RequestContext,
        request: Option<RequestHandle>,
        params: &PhpArray,
    ) -> Result<bool, Error> {
        let language = self.language()?;
        let mut values = PhpArray::new();
        values.insert(
            Key::from_bytes(b"context"),
            RequestContextObject::value(context.clone()),
        );
        values.insert(
            Key::from_bytes(b"request"),
            request.map_or(Value::Null, RequestObject::value),
        );
        values.insert(Key::from_bytes(b"params"), Value::Array(params.clone()));
        let value = language.evaluate(condition.to_string_lossy().into_owned(), &values)?;
        Ok(truthy(&value))
    }
}

/// `preg_match('#/\.\.?(?:/|$)#D', $pathinfo)`.
pub(crate) fn has_dot_segment(pathinfo: &[u8]) -> bool {
    pathinfo
        .split(|&b| b == b'/')
        .skip(1)
        .any(|segment| matches!(segment, b"." | b".."))
}

/// `createRequest($pathinfo)`: a request for the context and the path.
pub(crate) fn create_request(
    context: &RequestContext,
    pathinfo: &[u8],
) -> Result<RequestHandle, Error> {
    let base_url = context.base_url().as_bytes();
    let uri = concat(&[
        context.scheme().as_bytes(),
        b"://",
        context.host().as_bytes(),
        base_url,
        pathinfo,
    ]);
    let mut server = PhpArray::new();
    server.insert(
        Key::from_bytes(b"SCRIPT_FILENAME"),
        Value::String(context.base_url().clone()),
    );
    server.insert(
        Key::from_bytes(b"SCRIPT_NAME"),
        Value::String(context.base_url().clone()),
    );
    let request = Request::create_with(
        uri,
        Create {
            method: Some(context.method().clone()),
            parameters: context.parameters().clone(),
            server,
            ..Create::default()
        },
    )?;
    Ok(RequestHandle::new(request))
}

/// `'#\{[\w\x80-\xFF]+\}/?$#'`: a path ending in a variable.
static TRAILING_VARIABLE: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"#\{[\w\x80-\xFF]+\}/?$#").ok());

/// A regex as `preg_match()` compiles it: `None` when PHP cannot compile
/// it either (`preg_match()` warns and returns false).
type Compiled = Option<Arc<Pcre>>;

/// What one `match()` collects: `$allow`, `$allowSchemes` and
/// `$trailingSlashSchemes`, and for a `TraceableUrlMatcher` its
/// `$traces`.
#[derive(Debug, Default, Clone)]
pub(crate) struct State {
    pub(crate) allow: Vec<PhpString>,
    pub(crate) allow_schemes: Vec<PhpString>,
    pub(crate) trailing_slash_schemes: Vec<PhpString>,
    pub(crate) traces: Option<Vec<Trace>>,
    /// `$this->request`: the request `matchRequest()` matches.
    pub(crate) request: Option<RequestHandle>,
}

/// `TraceableUrlMatcher::ROUTE_DOES_NOT_MATCH`.
pub const ROUTE_DOES_NOT_MATCH: i64 = 0;
/// `TraceableUrlMatcher::ROUTE_ALMOST_MATCHES`.
pub const ROUTE_ALMOST_MATCHES: i64 = 1;
/// `TraceableUrlMatcher::ROUTE_MATCHES`.
pub const ROUTE_MATCHES: i64 = 2;

/// One of `TraceableUrlMatcher`'s traces: `['log' => ..., 'name' => ...,
/// 'level' => ..., 'path' => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    /// `log`.
    pub log: String,
    /// `name`.
    pub name: Option<PhpString>,
    /// `level`.
    pub level: i64,
    /// `path`.
    pub path: Option<PhpString>,
}

impl Trace {
    /// The trace as its PHP array.
    pub fn to_array(&self) -> PhpArray {
        let string = |s: &Option<PhpString>| s.clone().map_or(Value::Null, Value::String);
        let mut array = PhpArray::new();
        array.insert(Key::from_bytes(b"log"), Value::from(self.log.as_str()));
        array.insert(Key::from_bytes(b"name"), string(&self.name));
        array.insert(Key::from_bytes(b"level"), Value::Int(self.level));
        array.insert(Key::from_bytes(b"path"), string(&self.path));
        array
    }
}

impl State {
    /// `addTrace($log, $level, $name, $route)`, when traces are kept.
    fn add_trace(
        &mut self,
        log: impl FnOnce() -> String,
        level: i64,
        name: &PhpString,
        route: &Route,
    ) {
        if let Some(traces) = &mut self.traces {
            traces.push(Trace {
                log: log(),
                name: Some(name.clone()),
                level,
                path: Some(route.path().clone()),
            });
        }
    }
}

/// `UrlMatcher`.
pub struct UrlMatcher {
    routes: RouteCollection,
    context: RequestContext,
    patterns: Mutex<HashMap<Vec<u8>, Compiled>>,
    conditions: Conditions,
}

impl std::fmt::Debug for UrlMatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UrlMatcher")
            .field("routes", &self.routes)
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

impl UrlMatcher {
    /// `new UrlMatcher($routes, $context)`. The routes are compiled here.
    pub fn new(mut routes: RouteCollection, context: RequestContext) -> Self {
        let names: Vec<PhpString> = routes.all().into_iter().map(|(n, _)| n.clone()).collect();
        for name in names {
            if let Ok(Some(route)) = routes.get_mut(name.as_bytes()) {
                // A route that does not compile fails the match that reaches it.
                let _ = route.compile();
            }
        }
        Self {
            routes,
            context,
            patterns: Mutex::new(HashMap::new()),
            conditions: Conditions::default(),
        }
    }

    /// `addExpressionLanguageProvider($provider)`: its functions are
    /// available to route conditions (once the matcher's first condition
    /// made the `ExpressionLanguage`, later providers are not used).
    pub fn add_expression_language_provider(&mut self, provider: ExpressionLanguageProvider) {
        self.conditions.add_provider(provider);
    }

    /// `getContext()`.
    pub fn context(&self) -> &RequestContext {
        &self.context
    }

    /// `getContext()` for changing the context in place.
    pub fn context_mut(&mut self) -> &mut RequestContext {
        &mut self.context
    }

    /// `setContext($context)`.
    pub fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    /// The routes the matcher was built with.
    pub fn routes(&self) -> &RouteCollection {
        &self.routes
    }

    /// `match($pathinfo)`: the attributes of the matching route, or
    /// `ResourceNotFoundException`, `MethodNotAllowedException` or
    /// `NoConfigurationException`.
    pub fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Error> {
        self.match_in(pathinfo, &self.context, &mut State::default(), false)
    }

    /// `matchRequest($request)`: `match($request->getPathInfo())` in the
    /// context of the request. A Request exception, or PHP's `\TypeError`
    /// for a port that is not an int, propagates.
    pub fn match_request(&self, request: &mut Request) -> Result<PhpArray, Error> {
        let context = self.request_context(request)?;
        let pathinfo = request.get_path_info()?;
        let mut state = State {
            request: Some(RequestHandle::new(request.clone())),
            ..State::default()
        };
        self.match_in(pathinfo.as_bytes(), &context, &mut state, false)
    }

    /// `(clone $this->context)->fromRequest($request)`.
    pub(crate) fn request_context(&self, request: &mut Request) -> Result<RequestContext, Error> {
        let mut context = self.context.clone();
        context.from_request(request)?;
        Ok(context)
    }

    /// `match()` with the context and state it runs on; `redirectable` is
    /// `$this instanceof RedirectableUrlMatcherInterface`.
    pub(crate) fn match_in(
        &self,
        pathinfo: &[u8],
        context: &RequestContext,
        state: &mut State,
        redirectable: bool,
    ) -> Result<PhpArray, Error> {
        *state = State {
            traces: state.traces.take(),
            request: state.request.take(),
            ..State::default()
        };
        let decoded = rawurldecode(pathinfo);
        let pathinfo: &[u8] = if decoded.is_empty() { b"/" } else { &decoded };

        // browsers resolve "." and ".." segments before sending a request, and URLs that contain them cannot be generated
        if has_dot_segment(pathinfo) {
            return Err(Error::new(
                Class::ResourceNotFound,
                concat(&[b"No routes found for \"", pathinfo, b"\"."]),
            ));
        }

        let ret = self.match_collection(pathinfo, context, state, redirectable)?;
        if !ret.is_empty() {
            return Ok(ret);
        }

        if pathinfo == b"/" && state.allow.is_empty() && state.allow_schemes.is_empty() {
            return Err(Error::new(Class::NoConfiguration, ""));
        }

        if state.allow.is_empty() {
            Err(Error::new(
                Class::ResourceNotFound,
                concat(&[b"No routes found for \"", pathinfo, b"\"."]),
            ))
        } else {
            Err(Error::method_not_allowed(unique(&state.allow), ""))
        }
    }

    /// `matchCollection($pathinfo, $routes)`.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn match_collection(
        &self,
        pathinfo: &[u8],
        context: &RequestContext,
        state: &mut State,
        redirectable: bool,
    ) -> Result<PhpArray, Error> {
        // HEAD and GET are equivalent as per RFC
        let request_method = context.method().as_bytes();
        let method: &[u8] = if request_method == b"HEAD" {
            b"GET"
        } else {
            request_method
        };
        let supports_trailing_slash = method == b"GET" && redirectable;
        let trimmed = rtrim_slashes(pathinfo);
        let trimmed_pathinfo: &[u8] = if trimmed.is_empty() { b"/" } else { trimmed };

        for (name, route) in self.routes.all() {
            let mut uncompiled;
            let compiled_route: &CompiledRoute = if let Some(compiled) = route.compiled() {
                compiled
            } else {
                uncompiled = route.clone();
                uncompiled.compile()?
            };
            let static_prefix = rtrim_slashes(compiled_route.static_prefix().as_bytes());
            let required_methods = strings(route.methods());

            // check the static prefix of the URL first. Only use the more expensive preg_match when it matches
            if !static_prefix.is_empty() && !trimmed_pathinfo.starts_with(static_prefix) {
                state.add_trace(
                    || path_does_not_match(route),
                    ROUTE_DOES_NOT_MATCH,
                    name,
                    route,
                );
                continue;
            }
            let regex = compiled_route.regex().as_bytes();

            let Some(pos) = regex.iter().rposition(|&b| b == b'$') else {
                return Err(Error::new(
                    Class::NotPorted,
                    "a compiled route regex without '$'",
                ));
            };
            let has_trailing_slash = pos > 0 && regex[pos - 1] == b'/';
            let start = pos - usize::from(has_trailing_slash);
            let regex = concat(&[&regex[..start], b"/?$", &regex[pos + 1..]]);
            let Some(regex) = self.pattern(&regex)? else {
                continue;
            };

            let Some(mut matches) = preg_match(&regex, pathinfo) else {
                if state.traces.is_some() {
                    self.trace_requirements(pathinfo, name, route, state)?;
                }
                continue;
            };

            let mut has_trailing_var = trimmed_pathinfo != pathinfo
                && match TRAILING_VARIABLE.as_ref() {
                    Some(trailing) => trailing.is_match(route.path()).unwrap_or(false),
                    None => false,
                };

            // the trailing slash of the route stands for one slash only: with more, the variable keeps them all
            if has_trailing_var && !pathinfo.ends_with(b"//") {
                let index =
                    i64::try_from(compiled_route.path_variables().len()).unwrap_or(i64::MAX);
                let last = match matches.get(&Key::Int(index)) {
                    Some(Value::String(m)) => Some(m.as_bytes().last().copied().unwrap_or(b'/')),
                    Some(Value::Null) | None => None,
                    Some(_) => Some(b'/'),
                };
                if (has_trailing_slash || last.is_none_or(|c| c != b'/'))
                    && let Some(m) = preg_match(&regex, trimmed_pathinfo)
                {
                    if has_trailing_slash {
                        matches = m;
                    } else {
                        has_trailing_var = false;
                    }
                }
            }

            let mut host_matches = PhpArray::new();
            if let Some(host_regex) = compiled_route
                .host_regex()
                .filter(|r| truthy_bytes(r.as_bytes()))
            {
                let Some(host_regex) = self.pattern(host_regex.as_bytes())? else {
                    continue;
                };
                if let Some(m) = preg_match(&host_regex, context.host().as_bytes()) {
                    host_matches = m;
                } else {
                    state.add_trace(
                        || {
                            format!(
                                "Host \"{}\" does not match the requirement (\"{}\")",
                                context.host(),
                                route.host().to_string_lossy()
                            )
                        },
                        ROUTE_ALMOST_MATCHES,
                        name,
                        route,
                    );
                    continue;
                }
            }

            for (key, value) in host_matches.iter() {
                matches.insert(key.clone(), value.clone());
            }
            let attributes = get_attributes(route, name, matches);

            let status =
                self.handle_route_requirements(pathinfo, context, state, route, &attributes)?;

            if status == RequirementStatus::Mismatch {
                state.add_trace(
                    || {
                        format!(
                            "Condition \"{}\" does not evaluate to \"true\"",
                            route.condition().to_string_lossy()
                        )
                    },
                    ROUTE_ALMOST_MATCHES,
                    name,
                    route,
                );
                continue;
            }

            if pathinfo != b"/"
                && !has_trailing_var
                && has_trailing_slash == (trimmed_pathinfo == pathinfo)
            {
                if supports_trailing_slash
                    && (required_methods.is_empty()
                        || required_methods.iter().any(|m| m.as_bytes() == b"GET"))
                {
                    state.add_trace(|| "Route matches!".to_owned(), ROUTE_MATCHES, name, route);
                    state.trailing_slash_schemes = std::mem::take(&mut state.allow_schemes);
                    state.allow.clear();
                    return Ok(PhpArray::new());
                }
                state.add_trace(
                    || path_does_not_match(route),
                    ROUTE_DOES_NOT_MATCH,
                    name,
                    route,
                );
                continue;
            }

            let schemes = strings(route.schemes());
            if !schemes.is_empty() && !route.has_scheme(context.scheme().as_bytes()) {
                state.add_trace(
                    || {
                        format!(
                            "Scheme \"{}\" does not match any of the required schemes ({})",
                            context.scheme(),
                            join(&schemes)
                        )
                    },
                    ROUTE_ALMOST_MATCHES,
                    name,
                    route,
                );
                state.allow_schemes.extend(schemes);
                continue;
            }

            if !required_methods.is_empty()
                && !required_methods.iter().any(|m| m.as_bytes() == method)
                && !required_methods
                    .iter()
                    .any(|m| m.as_bytes() == request_method)
            {
                state.add_trace(
                    || {
                        format!(
                            "Method \"{}\" does not match any of the required methods ({})",
                            context.method(),
                            join(&required_methods)
                        )
                    },
                    ROUTE_ALMOST_MATCHES,
                    name,
                    route,
                );
                state.allow.extend(required_methods);
                continue;
            }

            state.add_trace(|| "Route matches!".to_owned(), ROUTE_MATCHES, name, route);
            return Ok(attributes);
        }

        Ok(PhpArray::new())
    }

    /// `TraceableUrlMatcher`'s traces for a route whose regex does not
    /// match: the path without requirements, or the first requirement
    /// that does not match.
    fn trace_requirements(
        &self,
        pathinfo: &[u8],
        name: &PhpString,
        route: &Route,
        state: &mut State,
    ) -> Result<(), Error> {
        // does it match without any requirements?
        let without = |requirements: PhpArray| {
            Route::with(
                route.path().clone(),
                Arguments {
                    defaults: route.defaults().clone(),
                    requirements,
                    options: route.options().clone(),
                    ..Arguments::default()
                },
            )
        };
        let mut r = without(PhpArray::new())?;
        let cr = r.compile()?;
        let matches = match self.pattern(cr.regex().as_bytes())? {
            Some(regex) => preg_match(&regex, pathinfo).is_some(),
            None => false,
        };
        if !matches {
            state.add_trace(
                || path_does_not_match(route),
                ROUTE_DOES_NOT_MATCH,
                name,
                route,
            );
            return Ok(());
        }

        for (n, regex) in route.requirements().iter() {
            let mut requirement = PhpArray::new();
            requirement.insert(n.clone(), regex.clone());
            let mut r = without(requirement)?;
            let cr = r.compile()?;
            let n = match n {
                Key::Int(i) => PhpString::from(i.to_string().as_str()),
                Key::Str(s) => s.clone(),
            };
            let is_variable = cr
                .variables()
                .values()
                .any(|v| matches!(v, Value::String(s) if *s == n));
            let matches = match self.pattern(cr.regex().as_bytes())? {
                Some(compiled) => preg_match(&compiled, pathinfo).is_some(),
                None => false,
            };
            if is_variable && !matches {
                state.add_trace(
                    || {
                        format!(
                            "Requirement for \"{}\" does not match ({})",
                            n.to_string_lossy(),
                            string_of(regex)
                        )
                    },
                    ROUTE_ALMOST_MATCHES,
                    name,
                    route,
                );
                return Ok(());
            }
        }
        Ok(())
    }

    /// `handleRouteRequirements($pathinfo, $name, $route,
    /// $routeParameters)`: a route whose condition is not truthy does not
    /// match.
    fn handle_route_requirements(
        &self,
        pathinfo: &[u8],
        context: &RequestContext,
        state: &State,
        route: &Route,
        route_parameters: &PhpArray,
    ) -> Result<RequirementStatus, Error> {
        // expression condition
        if !route.condition().is_empty() {
            let request = match &state.request {
                Some(request) => request.clone(),
                None => create_request(context, pathinfo)?,
            };
            if !self.conditions.evaluate(
                route.condition(),
                context,
                Some(request),
                route_parameters,
            )? {
                return Ok(RequirementStatus::Mismatch);
            }
        }
        Ok(RequirementStatus::Match)
    }

    /// `preg_match($regex, ...)`'s compilation, cached.
    fn pattern(&self, pattern: &[u8]) -> Result<Compiled, Error> {
        let mut cache = match self.patterns.lock() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(compiled) = cache.get(pattern) {
            return Ok(compiled.clone());
        }
        let compiled = match Pcre::new(pattern) {
            Ok(regex) => Some(Arc::new(regex)),
            Err(PcreError::Compile(_)) => None,
            Err(e @ PcreError::Unsupported(_)) => {
                return Err(Error::new(Class::NotPorted, e.to_string()));
            }
        };
        cache.insert(pattern.to_vec(), compiled.clone());
        Ok(compiled)
    }
}

/// `sprintf('Path "%s" does not match', $route->getPath())`.
fn path_does_not_match(route: &Route) -> String {
    format!("Path \"{}\" does not match", route.path().to_string_lossy())
}

/// `implode(', ', $values)`.
fn join(values: &[PhpString]) -> String {
    values
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A requirement's string.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `rtrim($s, '/')`.
fn rtrim_slashes(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&b| b != b'/').map_or(0, |e| e + 1);
    &s[..end]
}

/// A non-empty string is truthy unless it is `"0"`.
fn truthy_bytes(s: &[u8]) -> bool {
    !s.is_empty() && s != b"0"
}

/// The values of a list of strings (a route's methods or schemes).
fn strings(array: &PhpArray) -> Vec<PhpString> {
    array
        .values()
        .filter_map(|v| match v {
            Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// `array_unique($values)` for strings: the first of equal values, in
/// order.
fn unique(values: &[PhpString]) -> Vec<PhpString> {
    let mut seen: Vec<PhpString> = Vec::new();
    for value in values {
        if !seen.contains(value) {
            seen.push(value.clone());
        }
    }
    seen
}

/// `getAttributes($route, $name, $attributes)`.
fn get_attributes(route: &Route, name: &PhpString, mut attributes: PhpArray) -> PhpArray {
    let mut defaults = route.defaults().clone();
    let mut name = Value::String(name.clone());
    if isset(&defaults, b"_canonical_route") {
        let key = Key::from_bytes(b"_canonical_route");
        if let Some(canonical) = defaults.remove(&key) {
            name = canonical;
        }
    }
    attributes.insert(Key::from_bytes(b"_route"), name);

    if let Some(mapping) = route.option(b"mapping").filter(|m| truthy(m)) {
        attributes.insert(Key::from_bytes(b"_route_mapping"), mapping.clone());
    }

    merge_defaults(&attributes, defaults)
}

/// `mergeDefaults($params, $defaults)`: each parameter with a string key
/// and a value that is not null replaces the default of that name.
pub(crate) fn merge_defaults(params: &PhpArray, mut defaults: PhpArray) -> PhpArray {
    for (key, value) in params.iter() {
        if !matches!(key, Key::Int(_)) && !value.is_null() {
            defaults.insert(key.clone(), value.clone());
        }
    }
    defaults
}
