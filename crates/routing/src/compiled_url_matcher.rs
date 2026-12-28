//! Port of Symfony\Component\Routing\Matcher\CompiledUrlMatcher.php, with
//! Matcher/Dumper/CompiledUrlMatcherTrait.php: matching on the routes
//! [`CompiledUrlMatcherDumper`] compiled ([`CompiledRoutes`]), with the
//! redirects of `RedirectableUrlMatcherInterface` when the matcher is
//! built with a redirector ([`CompiledUrlMatcher::redirectable`]).
//!
//! Upstream matches each regular expression of the list at once: a
//! branch-reset group of all the routes, each named by its mark, and a
//! route whose checks fail is excluded by `(*F)` before the next try. The
//! translated regex engine has neither branch-reset groups nor marks, so
//! [`CompiledUrlMatcher::new`] splits each expression into its
//! alternatives (one per mark: the prefixes of the tree followed by the
//! route's own pattern, with the same modifiers), and tries them in order,
//! skipping the excluded ones. Groups keep their numbers, since a
//! branch-reset alternative numbers its groups as a pattern of its own.
//! An expression that is not in the dumper's form fails the match that
//! reaches it.
//!
//! Route conditions are checked by the dumper's [`CheckCondition`]
//! (upstream's `$checkCondition` closure), with `request` null for a
//! condition that does not read it, as upstream. `matchRequest()` matches the request's path info on a copy of the
//! context filled by [`RequestContext::from_request`], as [`UrlMatcher`]'s
//! does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/CompiledUrlMatcher.php Matcher/Dumper/CompiledUrlMatcherTrait.php
//!
//! [`CompiledUrlMatcherDumper`]: crate::compiled_url_matcher_dumper::CompiledUrlMatcherDumper
//! [`UrlMatcher`]: crate::url_matcher::UrlMatcher

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::url::rawurldecode;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::exception::{Class, Error, concat};
use crate::php::{preg_match, string_argument};
use crate::redirectable_url_matcher::{
    RedirectableUrlMatcherInterface, own_host_path, scheme_redirect,
};
use crate::request_context::RequestContext;
use crate::url_matcher::{Conditions, create_request, has_dot_segment, merge_defaults};

const REDIRECT: &str = "Symfony\\Component\\Routing\\Matcher\\CompiledUrlMatcher::redirect";

/// The second value of a compiled route: the host a static route requires
/// (lowercased, or its regex when it has variables), or the variable
/// names of a dynamic route, in the order of their groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vars {
    /// `null`.
    None,
    Host(PhpString),
    Names(Vec<PhpString>),
}

/// A compiled route: `[$ret, $vars, $requiredMethods, $requiredSchemes,
/// $hasTrailingSlash, $hasTrailingVar, $condition]`.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's array")]
pub struct RouteEntry {
    /// `['_route' => $name] + $defaults`; `None` (null) for the entry that
    /// marks the last route of the expressions.
    pub ret: Option<PhpArray>,
    pub vars: Vars,
    /// `array_flip($route->getMethods()) ?: null`.
    pub methods: Option<PhpArray>,
    /// `array_flip($route->getSchemes()) ?: null`.
    pub schemes: Option<PhpArray>,
    pub has_trailing_slash: bool,
    pub has_trailing_var: bool,
    /// `0` marks the last route of the expressions.
    pub condition: Option<i64>,
}

impl RouteEntry {
    /// The entry as the PHP array upstream builds.
    pub fn to_array(&self) -> PhpArray {
        let optional = |a: &Option<PhpArray>| a.clone().map_or(Value::Null, Value::Array);
        PhpArray::list([
            optional(&self.ret),
            match &self.vars {
                Vars::None => Value::Null,
                Vars::Host(host) => Value::String(host.clone()),
                Vars::Names(names) => {
                    Value::Array(PhpArray::list(names.iter().cloned().map(Value::String)))
                }
            },
            optional(&self.methods),
            optional(&self.schemes),
            Value::Bool(self.has_trailing_slash),
            Value::Bool(self.has_trailing_var),
            self.condition.map_or(Value::Null, Value::Int),
        ])
    }
}

/// `$checkCondition`, the closure upstream builds from the routes'
/// conditions (`case $index: return $compiled;`), as data: each index,
/// the PHP source `compile()` gave and the condition it was compiled
/// from. A condition is evaluated with the dumper's `ExpressionLanguage`
/// instead of running its PHP source.
#[derive(Debug, Clone)]
pub struct CheckCondition {
    conditions: Vec<(i64, PhpString, PhpString)>,
    language: Conditions,
}

impl PartialEq for CheckCondition {
    fn eq(&self, other: &Self) -> bool {
        self.conditions == other.conditions
    }
}

impl CheckCondition {
    pub(crate) fn new(conditions: Vec<(i64, PhpString, PhpString)>, language: Conditions) -> Self {
        Self {
            conditions,
            language,
        }
    }

    /// The `case`s: each index, the compiled PHP source and the
    /// condition.
    pub fn conditions(&self) -> &[(i64, PhpString, PhpString)] {
        &self.conditions
    }

    /// `($this->checkCondition)($condition, $context, $request, $params)`;
    /// an index without a case returns null.
    pub fn check(
        &self,
        condition: i64,
        context: &RequestContext,
        request: Option<RequestHandle>,
        params: &PhpArray,
    ) -> Result<bool, Error> {
        match self
            .conditions
            .iter()
            .find(|(index, _, _)| *index == condition)
        {
            Some((_, _, expression)) => {
                self.language.evaluate(expression, context, request, params)
            }
            None => Ok(false),
        }
    }
}

/// What `CompiledUrlMatcherDumper::getCompiledRoutes()` returns: `[$matchHost,
/// $staticRoutes, $regexpList, $dynamicRoutes, $checkCondition]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompiledRoutes {
    pub match_host: bool,
    /// The routes of each static path, without its trailing slash.
    pub static_routes: Vec<(PhpString, Vec<RouteEntry>)>,
    /// The regular expressions of the dynamic routes, by offset.
    pub regexp_list: Vec<(i64, PhpString)>,
    /// The dynamic routes of each mark.
    pub dynamic_routes: Vec<(i64, Vec<RouteEntry>)>,
    /// `$checkCondition`: `None` (null) when no route has a condition.
    pub check_condition: Option<CheckCondition>,
}

impl CompiledRoutes {
    /// The PHP array upstream builds, with null for `$checkCondition` (a
    /// closure upstream).
    pub fn to_array(&self) -> PhpArray {
        let mut static_routes = PhpArray::new();
        for (url, routes) in &self.static_routes {
            static_routes.insert(Key::from_bytes(url.as_bytes()), entries(routes));
        }
        let mut regexp_list = PhpArray::new();
        for (offset, regex) in &self.regexp_list {
            regexp_list.insert(Key::Int(*offset), Value::String(regex.clone()));
        }
        let mut dynamic_routes = PhpArray::new();
        for (mark, routes) in &self.dynamic_routes {
            dynamic_routes.insert(Key::Int(*mark), entries(routes));
        }
        PhpArray::list([
            Value::Bool(self.match_host),
            Value::Array(static_routes),
            Value::Array(regexp_list),
            Value::Array(dynamic_routes),
            Value::Null,
        ])
    }
}

fn entries(routes: &[RouteEntry]) -> Value {
    Value::Array(PhpArray::list(
        routes.iter().map(|r| Value::Array(r.to_array())),
    ))
}

/// One alternative of a regular expression: the mark it is named by and
/// the pattern that matches it alone.
#[derive(Debug, Clone)]
struct Alternative {
    mark: i64,
    pattern: Vec<u8>,
}

/// The alternatives of each regular expression, compiled once.
type Compiled = Result<Option<Alternatives>, Error>;

/// The compiled alternatives of an expression, with their marks.
type Alternatives = Vec<(i64, Arc<Pcre>)>;

/// `$allow`, `$allowSchemes` and `$trailingSlashSchemes` of `doMatch()`.
#[derive(Debug, Default)]
struct State {
    allow: PhpArray,
    allow_schemes: PhpArray,
    trailing_slash_schemes: PhpArray,
}

/// The redirector of a [`CompiledUrlMatcher`] that does not implement
/// `RedirectableUrlMatcherInterface`: never called.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotRedirectable;

impl RedirectableUrlMatcherInterface for NotRedirectable {
    fn redirect(&self, _: &[u8], _: &PhpString, _: Option<&[u8]>) -> Result<PhpArray, Error> {
        Ok(PhpArray::new())
    }
}

/// `CompiledUrlMatcher`; `R` is the `redirect()` of a subclass that
/// implements `RedirectableUrlMatcherInterface`
/// ([`CompiledUrlMatcher::redirectable`]).
pub struct CompiledUrlMatcher<R = NotRedirectable> {
    context: RequestContext,
    routes: CompiledRoutes,
    static_index: HashMap<PhpString, usize>,
    dynamic_index: HashMap<i64, usize>,
    alternatives: Vec<Result<Vec<Alternative>, String>>,
    compiled: Mutex<HashMap<usize, Compiled>>,
    redirector: Option<R>,
}

impl<R> std::fmt::Debug for CompiledUrlMatcher<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompiledUrlMatcher")
            .field("context", &self.context)
            .field("routes", &self.routes)
            .finish_non_exhaustive()
    }
}

impl CompiledUrlMatcher {
    /// `new CompiledUrlMatcher($compiledRoutes, $context)`.
    pub fn new(compiled_routes: CompiledRoutes, context: RequestContext) -> Self {
        Self::build(compiled_routes, context, None)
    }
}

impl<R: RedirectableUrlMatcherInterface> CompiledUrlMatcher<R> {
    /// A subclass implementing `RedirectableUrlMatcherInterface` with
    /// `redirector`'s `redirect()`.
    pub fn redirectable(
        compiled_routes: CompiledRoutes,
        context: RequestContext,
        redirector: R,
    ) -> Self {
        Self::build(compiled_routes, context, Some(redirector))
    }

    /// The redirector given to [`Self::redirectable`].
    pub fn redirector(&self) -> Option<&R> {
        self.redirector.as_ref()
    }

    fn build(
        compiled_routes: CompiledRoutes,
        context: RequestContext,
        redirector: Option<R>,
    ) -> Self {
        let static_index = compiled_routes
            .static_routes
            .iter()
            .enumerate()
            .map(|(i, (url, _))| (url.clone(), i))
            .collect();
        let dynamic_index = compiled_routes
            .dynamic_routes
            .iter()
            .enumerate()
            .map(|(i, (mark, _))| (*mark, i))
            .collect();
        let alternatives = compiled_routes
            .regexp_list
            .iter()
            .map(|(_, regex)| split(regex.as_bytes()))
            .collect();
        Self {
            context,
            routes: compiled_routes,
            static_index,
            dynamic_index,
            alternatives,
            compiled: Mutex::new(HashMap::new()),
            redirector,
        }
    }

    /// The compiled routes.
    pub fn compiled_routes(&self) -> &CompiledRoutes {
        &self.routes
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

    /// `match($pathinfo)`.
    pub fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Error> {
        self.match_in(pathinfo, &self.context, None)
    }

    /// `matchRequest($request)`: `match($request->getPathInfo())` in the
    /// context of the request.
    pub fn match_request(&self, request: &mut Request) -> Result<PhpArray, Error> {
        let mut context = self.context.clone();
        context.from_request(request)?;
        let pathinfo = request.get_path_info()?;
        let request = RequestHandle::new(request.clone());
        self.match_in(pathinfo.as_bytes(), &context, Some(&request))
    }

    /// `match()` in a context; `this_request` is `$this->request`.
    fn match_in(
        &self,
        pathinfo: &[u8],
        context: &RequestContext,
        this_request: Option<&RequestHandle>,
    ) -> Result<PhpArray, Error> {
        let mut state = State::default();
        let ret = self.do_match(pathinfo, context, this_request, &mut state)?;
        if !ret.is_empty() {
            return Ok(ret);
        }
        if !state.allow.is_empty() {
            let allowed: Vec<Vec<u8>> =
                state.allow.keys().map(|k| k.bytes().into_owned()).collect();
            return Err(Error::method_not_allowed(allowed, ""));
        }
        let not_found = |pathinfo: &[u8]| {
            Error::new(
                Class::ResourceNotFound,
                concat(&[b"No routes found for \"", pathinfo, b"\"."]),
            )
        };
        let Some(redirector) = &self.redirector else {
            return Err(not_found(pathinfo));
        };
        let method = context.method().as_bytes();
        let mut pathinfo = pathinfo.to_vec();
        let allow_schemes = if method != b"HEAD" && method != b"GET" {
            // no-op
            None
        } else if !state.allow_schemes.is_empty() {
            Some(state.allow_schemes)
        } else {
            let trimmed = rtrim_slashes(&pathinfo).to_vec();
            if trimmed.is_empty() {
                None
            } else {
                let fallback_schemes = std::mem::take(&mut state.trailing_slash_schemes);
                let fallback_pathinfo = pathinfo.clone();
                if trimmed == pathinfo {
                    pathinfo.push(b'/');
                } else {
                    pathinfo = trimmed;
                }
                let ret = self.do_match(&pathinfo, context, this_request, &mut state)?;
                if !ret.is_empty() {
                    return Self::redirect(redirector, &pathinfo, &ret, None, context);
                }
                let allow_schemes = if state.allow_schemes.is_empty() {
                    state.trailing_slash_schemes
                } else {
                    state.allow_schemes
                };
                if !allow_schemes.is_empty() {
                    Some(allow_schemes)
                } else if !fallback_schemes.is_empty() {
                    pathinfo = fallback_pathinfo;
                    Some(fallback_schemes)
                } else {
                    None
                }
            }
        };

        if let Some(allow_schemes) = allow_schemes {
            // redirect_scheme:
            let mut context = context.clone();
            if let Some((scheme, _)) = allow_schemes.first() {
                context.set_scheme(scheme.bytes());
            }
            let ret = self.do_match(&pathinfo, &context, this_request, &mut State::default())?;
            if !ret.is_empty() {
                let scheme = context.scheme().clone();
                return Self::redirect(
                    redirector,
                    &pathinfo,
                    &ret,
                    Some(scheme.as_bytes()),
                    &context,
                )
                .map(|redirect| scheme_redirect(&redirect));
            }
        }

        Err(not_found(&pathinfo))
    }

    /// `$this->redirect($pathinfo, $ret['_route'], $scheme) + $ret`.
    fn redirect(
        redirector: &R,
        pathinfo: &[u8],
        ret: &PhpArray,
        scheme: Option<&[u8]>,
        context: &RequestContext,
    ) -> Result<PhpArray, Error> {
        let route = ret
            .get(&Key::from_bytes(b"_route"))
            .cloned()
            .unwrap_or(Value::Null);
        let route = string_argument(&route, REDIRECT, 2, "route")?;
        let mut redirect =
            redirector.redirect_in(&own_host_path(pathinfo), &route, scheme, context)?;
        redirect.union(ret);
        Ok(redirect)
    }

    /// `doMatch($pathinfo, $allow, $allowSchemes, $trailingSlashSchemes)`.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn do_match(
        &self,
        pathinfo: &[u8],
        context: &RequestContext,
        this_request: Option<&RequestHandle>,
        state: &mut State,
    ) -> Result<PhpArray, Error> {
        *state = State::default();
        let mut request: Option<RequestHandle> = None;
        let decoded = rawurldecode(pathinfo);
        let pathinfo: &[u8] = if decoded.is_empty() { b"/" } else { &decoded };

        // browsers resolve "." and ".." segments before sending a request, and URLs that contain them cannot be generated
        if has_dot_segment(pathinfo) {
            return Ok(PhpArray::new());
        }

        let trimmed = rtrim_slashes(pathinfo);
        let trimmed_pathinfo: &[u8] = if trimmed.is_empty() { b"/" } else { trimmed };
        let has_extra_slashes = trimmed_pathinfo != pathinfo && pathinfo.ends_with(b"//");
        let request_method = context.method().as_bytes();
        let host = if self.routes.match_host {
            context.host().as_bytes().to_ascii_lowercase()
        } else {
            Vec::new()
        };

        let canonical_method: &[u8] = if request_method == b"HEAD" {
            b"GET"
        } else {
            request_method
        };
        let supports_redirections = canonical_method == b"GET" && self.redirector.is_some();
        let scheme = context.scheme().as_bytes();
        let isset = |array: &Option<PhpArray>, key: &[u8]| {
            array
                .as_ref()
                .is_some_and(|a| a.get(&Key::from_bytes(key)).is_some_and(|v| !v.is_null()))
        };

        let static_routes = self
            .static_index
            .get(&PhpString::from(trimmed_pathinfo))
            .map_or(&[][..], |&i| self.routes.static_routes[i].1.as_slice());
        for entry in static_routes {
            if has_extra_slashes {
                break;
            }

            let Some(mut ret) = entry.ret.clone() else {
                continue;
            };
            if let Vars::Host(required_host) = &entry.vars {
                let required_host = required_host.as_bytes();
                if required_host.first() == Some(&b'{') {
                    let Some(regex) = pattern(required_host)? else {
                        continue;
                    };
                    let Some(mut host_matches) = preg_match(&regex, &host) else {
                        continue;
                    };
                    if !host_matches.is_empty() {
                        if let Some(route) = ret.get(&Key::from_bytes(b"_route")).cloned() {
                            host_matches.insert(Key::from_bytes(b"_route"), route);
                        }
                        ret = merge_defaults(&host_matches, ret);
                    }
                } else if required_host != host.as_slice() {
                    continue;
                }
            }

            if !self.check_condition(entry, context, &mut request, this_request, pathinfo, &ret)? {
                continue;
            }

            if pathinfo != b"/" && entry.has_trailing_slash == (trimmed_pathinfo == pathinfo) {
                if supports_redirections
                    && (entry.methods.is_none() || isset(&entry.methods, b"GET"))
                {
                    state.trailing_slash_schemes = std::mem::take(&mut state.allow_schemes);
                    state.allow = PhpArray::new();
                    return Ok(PhpArray::new());
                }
                continue;
            }

            let has_required_scheme = entry.schemes.is_none() || isset(&entry.schemes, scheme);
            if has_required_scheme
                && entry.methods.is_some()
                && !isset(&entry.methods, canonical_method)
                && !isset(&entry.methods, request_method)
            {
                if let Some(methods) = &entry.methods {
                    state.allow.union(methods);
                }
                continue;
            }

            if !has_required_scheme {
                if let Some(schemes) = &entry.schemes {
                    state.allow_schemes.union(schemes);
                }
                continue;
            }

            return Ok(ret);
        }

        let with_host = |path: &[u8]| {
            if self.routes.match_host {
                concat(&[&host, b".", path])
            } else {
                path.to_vec()
            }
        };
        let matched_pathinfo = with_host(pathinfo);

        'regexps: for index in 0..self.routes.regexp_list.len() {
            let Some(alternatives) = self.alternatives(index)? else {
                continue;
            };
            let mut excluded = vec![false; alternatives.len()];
            while let Some((at, mut matches)) =
                first_match(&alternatives, &excluded, &matched_pathinfo)
            {
                let m = alternatives[at].0;
                let routes = self
                    .dynamic_index
                    .get(&m)
                    .map_or(&[][..], |&i| self.routes.dynamic_routes[i].1.as_slice());
                for entry in routes {
                    if entry.condition == Some(0) {
                        // marks the last route in the regexp
                        continue 'regexps;
                    }
                    let Some(mut ret) = entry.ret.clone() else {
                        continue;
                    };
                    let vars: &[PhpString] = match &entry.vars {
                        Vars::Names(names) => names,
                        _ => &[],
                    };

                    let mut has_trailing_var =
                        trimmed_pathinfo != pathinfo && entry.has_trailing_var;

                    // the trailing slash of the route stands for one slash only: with more, the variable keeps them all
                    if has_trailing_var && !has_extra_slashes {
                        let index = i64::try_from(vars.len()).unwrap_or(i64::MAX);
                        let last = match matches.get(&Key::Int(index)) {
                            None | Some(Value::Null) => None,
                            Some(Value::String(n)) => {
                                Some(n.as_bytes().last().copied().unwrap_or(b'/'))
                            }
                            Some(_) => Some(b'/'),
                        };
                        if (entry.has_trailing_slash || last.is_none_or(|c| c != b'/'))
                            && let Some((at, n)) =
                                first_match(&alternatives, &excluded, &with_host(trimmed_pathinfo))
                            && alternatives[at].0 == m
                        {
                            if entry.has_trailing_slash {
                                matches = n;
                            } else {
                                has_trailing_var = false;
                            }
                        }
                    }

                    for (i, v) in vars.iter().enumerate() {
                        let i = i64::try_from(i + 1).unwrap_or(i64::MAX);
                        if v.as_bytes() != b"_route"
                            && let Some(value) = matches.get(&Key::Int(i)).filter(|v| !v.is_null())
                        {
                            ret.insert(Key::from_bytes(v.as_bytes()), value.clone());
                        }
                    }

                    if !self.check_condition(
                        entry,
                        context,
                        &mut request,
                        this_request,
                        pathinfo,
                        &ret,
                    )? {
                        continue;
                    }

                    if pathinfo != b"/"
                        && !has_trailing_var
                        && entry.has_trailing_slash == (trimmed_pathinfo == pathinfo)
                    {
                        if supports_redirections
                            && trimmed_pathinfo != b"/"
                            && (entry.methods.is_none() || isset(&entry.methods, b"GET"))
                        {
                            state.trailing_slash_schemes = std::mem::take(&mut state.allow_schemes);
                            state.allow = PhpArray::new();
                            return Ok(PhpArray::new());
                        }
                        continue;
                    }

                    if entry.schemes.is_some() && !isset(&entry.schemes, scheme) {
                        if let Some(schemes) = &entry.schemes {
                            state.allow_schemes.union(schemes);
                        }
                        continue;
                    }

                    if entry.methods.is_some()
                        && !isset(&entry.methods, canonical_method)
                        && !isset(&entry.methods, request_method)
                    {
                        if let Some(methods) = &entry.methods {
                            state.allow.union(methods);
                        }
                        continue;
                    }

                    return Ok(ret);
                }

                excluded[at] = true;
            }
        }

        if pathinfo == b"/" && state.allow.is_empty() && state.allow_schemes.is_empty() {
            return Err(Error::new(Class::NoConfiguration, ""));
        }

        Ok(PhpArray::new())
    }

    /// `!$condition || ($this->checkCondition)($condition, $context, 0 <
    /// $condition ? $request ??= $this->request ?:
    /// $this->createRequest($pathinfo) : null, $ret)`.
    fn check_condition(
        &self,
        entry: &RouteEntry,
        context: &RequestContext,
        request: &mut Option<RequestHandle>,
        this_request: Option<&RequestHandle>,
        pathinfo: &[u8],
        ret: &PhpArray,
    ) -> Result<bool, Error> {
        let Some(condition) = entry.condition.filter(|&c| c != 0) else {
            return Ok(true);
        };
        let request = if condition > 0 {
            if request.is_none() {
                *request = Some(match this_request {
                    Some(this_request) => this_request.clone(),
                    None => create_request(context, pathinfo)?,
                });
            }
            request.clone()
        } else {
            None
        };
        match &self.routes.check_condition {
            Some(check) => check.check(condition, context, request, ret),
            None => Err(Error::new(
                Class::PhpError,
                "Value of type null is not callable",
            )),
        }
    }

    /// The compiled alternatives of an expression; `None` when PHP could
    /// not compile the expression (`preg_match()` returns false).
    fn alternatives(&self, index: usize) -> Compiled {
        let mut cache = match self.compiled.lock() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(compiled) = cache.get(&index) {
            return compiled.clone();
        }
        let compiled = match &self.alternatives[index] {
            Err(e) => Err(Error::new(
                Class::NotPorted,
                format!("a compiled route expression not in CompiledUrlMatcherDumper's form: {e}"),
            )),
            Ok(alternatives) => {
                let mut compiled = Vec::new();
                let mut failed = false;
                for alternative in alternatives {
                    match Pcre::new(&alternative.pattern) {
                        Ok(regex) => compiled.push((alternative.mark, Arc::new(regex))),
                        Err(PcreError::Compile(_)) => failed = true,
                        Err(e @ PcreError::Unsupported(_)) => {
                            return Err(Error::new(Class::NotPorted, e.to_string()));
                        }
                    }
                }
                Ok((!failed).then_some(compiled))
            }
        };
        cache.insert(index, compiled.clone());
        compiled
    }
}

/// `preg_match()`'s compilation of a static route's host regex.
fn pattern(pattern: &[u8]) -> Result<Option<Pcre>, Error> {
    match Pcre::new(pattern) {
        Ok(regex) => Ok(Some(regex)),
        Err(PcreError::Compile(_)) => Ok(None),
        Err(e @ PcreError::Unsupported(_)) => Err(Error::new(Class::NotPorted, e.to_string())),
    }
}

/// `preg_match($regex, $subject, $matches)` on the expression: the first
/// alternative not excluded that matches, and its `$matches`.
fn first_match(
    alternatives: &[(i64, Arc<Pcre>)],
    excluded: &[bool],
    subject: &[u8],
) -> Option<(usize, PhpArray)> {
    alternatives
        .iter()
        .enumerate()
        .filter(|(i, _)| !excluded[*i])
        .find_map(|(i, (_, regex))| preg_match(regex, subject).map(|m| (i, m)))
}

/// `rtrim($s, '/')`.
fn rtrim_slashes(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&b| b != b'/').map_or(0, |e| e + 1);
    &s[..end]
}

/// The alternatives of an expression the dumper built:
/// `{^(?|alternative|...)/?$}modifiers`, an alternative being either
/// `pattern(*:mark)` or `prefix(?|alternative|...)`.
fn split(regex: &[u8]) -> Result<Vec<Alternative>, String> {
    let close = regex
        .iter()
        .rposition(|&b| b == b'}')
        .ok_or("no closing delimiter")?;
    let modifiers = &regex[close + 1..];
    let body = regex[..close]
        .strip_prefix(b"{^(?")
        .and_then(|b| b.strip_suffix(b")/?$"))
        .ok_or("not {^(?...)/?$}")?;
    let mut parser = Splitter {
        s: body,
        pos: 0,
        modifiers,
        prefix: Vec::new(),
        out: Vec::new(),
    };
    parser.group()?;
    if parser.pos != body.len() {
        return Err(format!("unexpected ')' at {}", parser.pos));
    }
    Ok(parser.out)
}

struct Splitter<'a> {
    s: &'a [u8],
    pos: usize,
    modifiers: &'a [u8],
    prefix: Vec<u8>,
    out: Vec<Alternative>,
}

impl Splitter<'_> {
    /// `|item|item...`, up to `)` or the end.
    fn group(&mut self) -> Result<(), String> {
        while self.s.get(self.pos) == Some(&b'|') {
            self.pos += 1;
            self.item()?;
        }
        Ok(())
    }

    fn item(&mut self) -> Result<(), String> {
        let start = self.pos;
        let mut depth = 0usize;
        loop {
            let c = *self.s.get(self.pos).ok_or("unterminated alternative")?;
            match c {
                b'\\' => self.pos += 2,
                b'[' => self.skip_class()?,
                b'(' if depth == 0 && self.s[self.pos..].starts_with(b"(?|") => {
                    let before = self.prefix.len();
                    self.prefix.extend_from_slice(&self.s[start..self.pos]);
                    self.pos += 2;
                    self.group()?;
                    if self.s.get(self.pos) != Some(&b')') {
                        return Err(format!("expected ')' at {}", self.pos));
                    }
                    self.pos += 1;
                    self.prefix.truncate(before);
                    return Ok(());
                }
                b'(' if depth == 0 && self.s[self.pos..].starts_with(b"(*:") => {
                    let text = &self.s[start..self.pos];
                    let digits_start = self.pos + 3;
                    let end = self.s[digits_start..]
                        .iter()
                        .position(|&b| b == b')')
                        .ok_or("unterminated mark")?
                        + digits_start;
                    let mark = std::str::from_utf8(&self.s[digits_start..end])
                        .ok()
                        .and_then(|m| m.parse().ok())
                        .ok_or("a mark that is not a number")?;
                    let mut pattern = b"{^(?:".to_vec();
                    pattern.extend_from_slice(&self.prefix);
                    pattern.extend_from_slice(text);
                    pattern.extend_from_slice(b")/?$}");
                    pattern.extend_from_slice(self.modifiers);
                    self.out.push(Alternative { mark, pattern });
                    self.pos = end + 1;
                    return Ok(());
                }
                b'(' => {
                    depth += 1;
                    self.pos += 1;
                }
                b')' => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or("an alternative without a mark")?;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
    }

    /// A character class, `[` to its `]`.
    fn skip_class(&mut self) -> Result<(), String> {
        self.pos += 1;
        if self.s.get(self.pos) == Some(&b'^') {
            self.pos += 1;
        }
        if self.s.get(self.pos) == Some(&b']') {
            self.pos += 1;
        }
        loop {
            match *self.s.get(self.pos).ok_or("unterminated class")? {
                b']' => {
                    self.pos += 1;
                    return Ok(());
                }
                b'\\' => self.pos += 2,
                b'[' if self.s.get(self.pos + 1) == Some(&b':') => {
                    let end = self.s[self.pos..]
                        .windows(2)
                        .position(|w| w == b":]")
                        .ok_or("unterminated POSIX class")?;
                    self.pos += end + 2;
                }
                _ => self.pos += 1,
            }
        }
    }
}
