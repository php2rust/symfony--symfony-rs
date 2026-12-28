//! Port of Symfony\Component\Routing\Matcher\Dumper\CompiledUrlMatcherDumper.php,
//! with MatcherDumper.php and MatcherDumperInterface.php: the routes of a
//! [`RouteCollection`] compiled for [`CompiledUrlMatcher`].
//!
//! `getCompiledRoutes()` is ported as data ([`CompiledRoutes`]): static
//! routes by path, then the regular expressions of the dynamic routes,
//! one per group of routes with the same modifiers, built as upstream
//! builds them (a tree of same-prefix routes, `(*:mark)` names, host
//! patterns), and the routes behind each mark. `dump()`, which writes this
//! as a PHP file for `require`, is not ported (owner, November 24, as for
//! [`CompiledUrlGeneratorDumper`]).
//!
//! Each route condition is compiled by an `ExpressionLanguage` with the
//! providers of
//! [`CompiledUrlMatcherDumper::add_expression_language_provider`]; equal
//! compiled sources share an index (positive when the source reads
//! `$request`), and `$checkCondition` is data ([`CheckCondition`]) that
//! evaluates each condition with that `ExpressionLanguage`. The
//! retry with smaller chunks when PCRE finds a regular expression too
//! large is not reproduced: [`CompiledUrlMatcher`] does not compile the
//! whole expression, so each one holds all the routes of its modifiers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/Dumper/CompiledUrlMatcherDumper.php Matcher/Dumper/MatcherDumper.php Matcher/Dumper/MatcherDumperInterface.php
//!
//! [`CompiledUrlMatcher`]: crate::compiled_url_matcher::CompiledUrlMatcher
//! [`CheckCondition`]: crate::compiled_url_matcher::CheckCondition
//! [`CompiledUrlGeneratorDumper`]: crate::compiled_url_generator_dumper::CompiledUrlGeneratorDumper

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::compiled_url_matcher::{CheckCondition, CompiledRoutes, RouteEntry, Vars};
use crate::exception::{Class, Error};
use crate::php::{isset, preg_match};
use crate::route::Route;
use crate::route_collection::RouteCollection;
use crate::static_prefix_collection::{Item, StaticPrefixCollection};
use crate::url_matcher::{Conditions, ExpressionLanguageProvider};

/// `'#^.\^(.*)\$.[a-zA-Z]*$#'`: the body of a compiled route regex.
static BODY: LazyLock<Result<Pcre, PcreError>> =
    LazyLock::new(|| Pcre::new(br"#^.\^(.*)\$.[a-zA-Z]*$#"));

/// `'#\{[\w\x80-\xFF]+\}/?$#'`: a path ending in a variable.
static TRAILING_VARIABLE: LazyLock<Result<Pcre, PcreError>> =
    LazyLock::new(|| Pcre::new(br"#\{[\w\x80-\xFF]+\}/?$#"));

/// `CompiledUrlMatcherDumper`.
#[derive(Debug, Clone)]
pub struct CompiledUrlMatcherDumper {
    routes: RouteCollection,
    conditions: Conditions,
}

/// `$conditions`: each compiled condition with its index and the
/// condition it was compiled from.
struct ConditionList {
    language: Conditions,
    list: Vec<(PhpString, i64, PhpString)>,
}

impl ConditionList {
    /// `$conditions[$compiled] ??= (str_contains($compiled, '$request') ? 1
    /// : -1) * \count($conditions)`, `$conditions` starting with `'' =>
    /// null`.
    fn index(&mut self, condition: &PhpString) -> Result<i64, Error> {
        let compiled = self.language.compile(condition)?;
        if let Some((_, index, _)) = self.list.iter().find(|(c, _, _)| *c == compiled) {
            return Ok(*index);
        }
        let count = i64::try_from(self.list.len() + 1).unwrap_or(i64::MAX);
        let index = if compiled.as_bytes().windows(8).any(|w| w == b"$request") {
            count
        } else {
            -count
        };
        self.list.push((compiled, index, condition.clone()));
        Ok(index)
    }
}

/// A route of the dynamic tree: `[$name, $regex, $vars, $route,
/// $hasTrailingSlash, $hasTrailingVar]`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's array")]
struct Leaf {
    name: PhpString,
    regex: Vec<u8>,
    vars: Vec<PhpString>,
    route: Route,
    has_trailing_slash: bool,
    has_trailing_var: bool,
}

/// `$state` of `compileDynamicRoutes()`.
#[derive(Debug, Default)]
struct State {
    mark: usize,
    mark_tail: usize,
    regex: Vec<u8>,
    routes: Vec<(i64, Vec<RouteEntry>)>,
    host_vars: Vec<PhpString>,
}

impl State {
    fn mark(&self) -> i64 {
        i64::try_from(self.mark).unwrap_or(i64::MAX)
    }

    /// `$state->routes[$state->mark]`, created when missing.
    fn routes_at_mark(&mut self) -> &mut Vec<RouteEntry> {
        let mark = self.mark();
        let index = if let Some(index) = self.routes.iter().position(|(m, _)| *m == mark) {
            index
        } else {
            self.routes.push((mark, Vec::new()));
            self.routes.len() - 1
        };
        &mut self.routes[index].1
    }
}

/// A static route: `[$route, $hasTrailingSlash]` under its name.
type StaticRoute = (PhpString, Route, bool);

/// The static routes by path, and the dynamic routes.
type Grouped = (Vec<(PhpString, Vec<StaticRoute>)>, Vec<(PhpString, Route)>);

impl CompiledUrlMatcherDumper {
    /// `new CompiledUrlMatcherDumper($routes)`.
    pub fn new(routes: RouteCollection) -> Self {
        Self {
            routes,
            conditions: Conditions::default(),
        }
    }

    /// `addExpressionLanguageProvider($provider)`.
    pub fn add_expression_language_provider(&mut self, provider: ExpressionLanguageProvider) {
        self.conditions.add_provider(provider);
    }

    /// `getRoutes()`.
    pub fn routes(&self) -> &RouteCollection {
        &self.routes
    }

    /// `getCompiledRoutes()`: the arrays for [`CompiledUrlMatcher`]'s
    /// constructor. A route that does not compile throws its error.
    ///
    /// [`CompiledUrlMatcher`]: crate::compiled_url_matcher::CompiledUrlMatcher
    pub fn get_compiled_routes(&self) -> Result<CompiledRoutes, Error> {
        // Group hosts by same-suffix, re-order when possible
        let mut match_host = false;
        let mut tree: StaticPrefixCollection<(PhpString, Route)> =
            StaticPrefixCollection::new(b"/");
        for (name, route) in self.routes.all() {
            let host = route.host().as_bytes();
            let prefix = if truthy(host) {
                match_host = true;
                let mut reversed: Vec<u8> = host.iter().rev().copied().collect();
                for b in &mut reversed {
                    *b = match *b {
                        b'}' => b'(',
                        b'.' => b'/',
                        b'{' => b')',
                        other => other,
                    };
                }
                let mut prefix = vec![b'/'];
                prefix.extend(reversed);
                group_host(&prefix, route)?
            } else {
                b"/(.*)".to_vec()
            };
            tree.add_route(&prefix, Item::Route((name.clone(), route.clone())));
        }

        let routes = if match_host {
            let mut routes = RouteCollection::new();
            tree.populate_collection(&mut routes);
            routes
        } else {
            self.routes.clone()
        };
        let mut compiled: Vec<(PhpString, Route)> = Vec::new();
        for (name, route) in routes.all() {
            let mut route = route.clone();
            route.compile()?;
            compiled.push((name.clone(), route));
        }

        let (static_routes, dynamic_routes) = group_static_routes(&compiled)?;
        let mut conditions = ConditionList {
            language: self.conditions.clone(),
            list: Vec::new(),
        };
        let static_routes = compile_static_routes(static_routes, &mut conditions)?;
        let (regexp_list, dynamic_routes) =
            compile_dynamic_routes(&dynamic_routes, match_host, &mut conditions)?;

        let check_condition = (!conditions.list.is_empty()).then(|| {
            CheckCondition::new(
                conditions
                    .list
                    .into_iter()
                    .map(|(compiled, index, condition)| (index, compiled, condition))
                    .collect(),
                conditions.language,
            )
        });
        Ok(CompiledRoutes {
            match_host,
            static_routes,
            regexp_list,
            dynamic_routes,
            check_condition,
        })
    }
}

/// The requirements that can only match a part of a host label.
static LABEL_REQUIREMENT: LazyLock<Result<Pcre, PcreError>> = LazyLock::new(|| {
    Pcre::new(
        br"#^(?:[\w|?*+{},:)-]|\((?!\?)|\(\?[:|]|\\[dw]|\[(?:\w|\\[dw]|(?<=\w)-(?=\w)|(?<=\[)-|-(?=\]))++\])++$#",
    )
});

/// The reversed host the routes are grouped by. Routes are grouped and
/// reordered only on variables that take a whole label and can't match a
/// dot, as the label of a variable that is next to other characters may
/// also be matched by a variable alone; the others become `(.*)`.
fn group_host(host: &[u8], route: &Route) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(host.len());
    let mut i = 0;
    while let Some(&byte) = host.get(i) {
        let name_end = (byte == b'(' && i > 0 && host[i - 1] != b'\n')
            .then(|| {
                let length = host[i + 1..]
                    .iter()
                    .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80)
                    .count();
                i + 1 + length
            })
            .filter(|&end| end > i + 1);
        let close = name_end.map(|end| end + usize::from(host.get(end) == Some(&b'!')));
        let (Some(name_end), Some(close)) =
            (name_end, close.filter(|&c| host.get(c) == Some(&b')')))
        else {
            out.push(byte);
            i += 1;
            continue;
        };
        let whole_label =
            host[i - 1] == b'/' && matches!(host.get(close + 1), None | Some(b'/' | b'\n'));
        let name: Vec<u8> = host[i + 1..name_end].iter().rev().copied().collect();
        let keep = whole_label
            && match route.requirement(&name) {
                None => true,
                Some(requirement) => is_match(
                    Some(static_regex(&LABEL_REQUIREMENT)?),
                    requirement.as_bytes(),
                ),
            };
        if keep {
            out.extend_from_slice(&host[i..=close]);
        } else {
            out.extend_from_slice(b"(.*)");
        }
        i = close + 1;
    }
    Ok(out)
}

/// `if ($string)`.
fn truthy(s: &[u8]) -> bool {
    !s.is_empty() && s != b"0"
}

/// A pattern as `preg_match()` compiles it: `None` when PHP cannot compile
/// it either (it warns and returns false).
fn compile(pattern: &[u8]) -> Result<Option<Pcre>, Error> {
    match Pcre::new(pattern) {
        Ok(regex) => Ok(Some(regex)),
        Err(PcreError::Compile(_)) => Ok(None),
        Err(e @ PcreError::Unsupported(_)) => Err(Error::new(Class::NotPorted, e.to_string())),
    }
}

fn is_match(regex: Option<&Pcre>, subject: &[u8]) -> bool {
    regex.is_some_and(|r| preg_match(r, subject).is_some())
}

fn static_regex(
    pattern: &'static LazyLock<Result<Pcre, PcreError>>,
) -> Result<&'static Pcre, Error> {
    pattern
        .as_ref()
        .map_err(|e| Error::new(Class::NotPorted, e.to_string()))
}

/// The compiled route of a route the dumper compiled.
fn compiled_route(route: &Route) -> Result<&crate::compiled_route::CompiledRoute, Error> {
    route
        .compiled()
        .ok_or_else(|| Error::new(Class::NotPorted, "route not compiled"))
}

/// `groupStaticRoutes($collection)`: splits static routes from dynamic
/// routes, so that they can be matched first, using a simple switch.
fn group_static_routes(collection: &[(PhpString, Route)]) -> Result<Grouped, Error> {
    let mut static_routes: Vec<(PhpString, Vec<StaticRoute>)> = Vec::new();
    let mut dynamic_regex: Vec<(Option<Pcre>, Option<Pcre>, Vec<u8>)> = Vec::new();
    let mut dynamic_routes: Vec<(PhpString, Route)> = Vec::new();

    'routes: for (name, route) in collection {
        let compiled = compiled_route(route)?;
        let static_prefix = rtrim_slashes(compiled.static_prefix().as_bytes()).to_vec();
        let host_regex = compiled.host_regex().map(|r| r.as_bytes().to_vec());
        let mut regex = compiled.regex().as_bytes().to_vec();
        let mut has_trailing_slash = route.path().as_bytes() != b"/";
        if has_trailing_slash {
            let Some(pos) = regex.iter().rposition(|&b| b == b'$') else {
                return Err(Error::new(
                    Class::NotPorted,
                    "a compiled route regex without '$'",
                ));
            };
            has_trailing_slash = pos > 0 && regex[pos - 1] == b'/';
            let start = pos - usize::from(has_trailing_slash);
            regex.splice(start..=pos, b"/?$".iter().copied());
        }

        if compiled.path_variables().is_empty() {
            let host: Vec<u8> = if compiled.host_variables().is_empty() {
                route.host().as_bytes().to_vec()
            } else {
                Vec::new()
            };
            let mut url = route.path().as_bytes().to_vec();
            if has_trailing_slash {
                url.pop();
            }
            for (host_rx, rx, prefix) in &dynamic_regex {
                let mut slashed = url.clone();
                slashed.push(b'/');
                if (prefix.is_empty() || url.starts_with(prefix))
                    && (is_match(rx.as_ref(), &url) || is_match(rx.as_ref(), &slashed))
                    && (!truthy(&host) || host_rx.is_none() || is_match(host_rx.as_ref(), &host))
                {
                    dynamic_regex.push((
                        host_pattern(host_regex.as_deref())?,
                        compile(&regex)?,
                        static_prefix,
                    ));
                    dynamic_routes.push((name.clone(), route.clone()));
                    continue 'routes;
                }
            }

            let url = PhpString::from(url);
            let entry = (name.clone(), route.clone(), has_trailing_slash);
            match static_routes.iter_mut().find(|(u, _)| *u == url) {
                Some((_, routes)) => {
                    // `$staticRoutes[$url][$name]`: a name is set once
                    routes.retain(|(n, _, _)| n != name);
                    routes.push(entry);
                }
                None => static_routes.push((url, vec![entry])),
            }
        } else {
            dynamic_regex.push((
                host_pattern(host_regex.as_deref())?,
                compile(&regex)?,
                static_prefix,
            ));
            dynamic_routes.push((name.clone(), route.clone()));
        }
    }

    Ok((static_routes, dynamic_routes))
}

/// A host regex, compiled; `None` for no host regex (`!$hostRx`) and for
/// one that does not compile.
fn host_pattern(host_regex: Option<&[u8]>) -> Result<Option<Pcre>, Error> {
    match host_regex {
        Some(regex) if truthy(regex) => compile(regex),
        _ => Ok(None),
    }
}

/// `compileStaticRoutes($staticRoutes, $conditions)`.
fn compile_static_routes(
    static_routes: Vec<(PhpString, Vec<StaticRoute>)>,
    conditions: &mut ConditionList,
) -> Result<Vec<(PhpString, Vec<RouteEntry>)>, Error> {
    let mut compiled_routes = Vec::new();
    for (url, routes) in static_routes {
        let mut entries = Vec::new();
        for (name, route, has_trailing_slash) in routes {
            let compiled = compiled_route(&route)?;
            let host: Vec<u8> = if compiled.host_variables().is_empty() {
                route.host().as_bytes().to_ascii_lowercase()
            } else {
                compiled
                    .host_regex()
                    .map_or_else(Vec::new, |r| r.as_bytes().to_vec())
            };
            let vars = if truthy(&host) {
                Vars::Host(PhpString::from(host))
            } else {
                Vars::None
            };
            entries.push(compile_route(
                &route,
                &name,
                vars,
                has_trailing_slash,
                false,
                conditions,
            )?);
        }
        compiled_routes.push((url, entries));
    }
    Ok(compiled_routes)
}

/// `compileDynamicRoutes($collection, $matchHost, $chunkLimit,
/// $conditions)`: `[$regexpList, $dynamicRoutes]`.
#[expect(clippy::type_complexity, reason = "the two arrays upstream returns")]
#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
fn compile_dynamic_routes(
    collection: &[(PhpString, Route)],
    match_host: bool,
    conditions: &mut ConditionList,
) -> Result<(Vec<(i64, PhpString)>, Vec<(i64, Vec<RouteEntry>)>), Error> {
    if collection.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let body = static_regex(&BODY)?;
    let trailing_variable = static_regex(&TRAILING_VARIABLE)?;
    let mut regexp_list = Vec::new();
    let mut state = State::default();

    let mut prev: Option<Vec<u8>> = None;
    let mut per_modifiers: Vec<(Vec<u8>, Vec<(PhpString, Route)>)> = Vec::new();
    for (name, route) in collection {
        let compiled = compiled_route(route)?;
        let regex = compiled.regex().as_bytes();
        let start = regex
            .iter()
            .rposition(|b| !b.is_ascii_alphabetic())
            .map_or(0, |p| p + 1);
        let rx = regex[start..].to_vec();
        if per_modifiers.is_empty()
            || prev.as_ref() != Some(&rx) && !compiled.path_variables().is_empty()
        {
            per_modifiers.push((rx.clone(), Vec::new()));
            prev = Some(rx);
        }
        if let Some((_, routes)) = per_modifiers.last_mut() {
            routes.push((name.clone(), route.clone()));
        }
    }

    for (modifiers, routes) in per_modifiers {
        let mut prev_host: Option<Option<PhpString>> = None;
        let mut per_host: Vec<(Option<PhpString>, Vec<(PhpString, Route)>)> = Vec::new();
        for (name, route) in routes {
            let regex = compiled_route(&route)?.host_regex().cloned();
            if prev_host.as_ref() != Some(&regex) {
                per_host.push((regex.clone(), Vec::new()));
                prev_host = Some(regex);
            }
            if let Some((_, routes)) = per_host.last_mut() {
                routes.push((name, route));
            }
        }
        let mut prev = false;
        let rx: &[u8] = b"{^(?";
        let starting_mark = state.mark();
        state.mark += rx.len();
        state.regex = rx.to_vec();

        for (host_regex, routes) in per_host {
            if match_host {
                let host_regex =
                    if let Some(host_regex) = host_regex.filter(|r| truthy(r.as_bytes())) {
                        {
                            let rx = body_of(body, host_regex.as_bytes());
                            let (replaced, vars) = take_vars(&rx);
                            let mut host_regex = b"(?i:".to_vec();
                            host_regex.extend(replaced);
                            host_regex.extend_from_slice(br")\.");
                            state.host_vars = vars;

                            if let Some(first) = state.host_vars.first().cloned() {
                                // Group 1 captures the path so that host variables cannot match any part of it.
                                // Group 1 is mapped to the first host variable, then the group of that variable overwrites it.
                                // The first lookahead skips the capture when the host cannot match.
                                let mut regex = b"(?=(?i:".to_vec();
                                regex.extend(unname_groups(&rx));
                                regex.extend_from_slice(br")\.)");
                                regex.extend_from_slice(b"(?=[^/]*+(.*+))");
                                regex.extend(host_regex);
                                regex.extend_from_slice(br"(?=\1)");
                                host_regex = regex;
                                state.host_vars.insert(0, first);
                            }
                            host_regex
                        }
                    } else {
                        state.host_vars = Vec::new();
                        br"(?:(?:[^./]*+\.)++)".to_vec()
                    };
                let mut rx = if prev { b")".to_vec() } else { Vec::new() };
                rx.push(b'|');
                rx.extend(host_regex);
                rx.extend_from_slice(b"(?");
                state.mark += rx.len();
                state.regex.extend(rx);
                prev = true;
            }

            let mut tree: StaticPrefixCollection<Leaf> = StaticPrefixCollection::new(b"/");
            for (name, route) in routes {
                let rx = body_of(body, compiled_route(&route)?.regex().as_bytes());
                let (mut regex, vars) = take_vars(&rx);
                let has_trailing_slash = regex != b"/" && regex.last() == Some(&b'/');
                if has_trailing_slash {
                    regex.pop();
                }
                let has_trailing_var = preg_match(trailing_variable, route.path()).is_some();

                tree.add_route(
                    &regex.clone(),
                    Item::Route(Leaf {
                        name,
                        regex,
                        vars,
                        route,
                        has_trailing_slash,
                        has_trailing_var,
                    }),
                );
            }

            compile_static_prefix_collection(&tree, &mut state, 0, conditions)?;
        }
        if match_host {
            state.regex.push(b')');
        }
        state.regex.extend_from_slice(b")/?$}");
        state.regex.extend(modifiers);
        state.mark_tail = 0;

        regexp_list.push((
            starting_mark,
            PhpString::from(std::mem::take(&mut state.regex)),
        ));
    }

    state.routes_at_mark().push(RouteEntry {
        ret: None,
        vars: Vars::None,
        methods: None,
        schemes: None,
        has_trailing_slash: false,
        has_trailing_var: false,
        condition: Some(0),
    });

    Ok((regexp_list, state.routes))
}

/// `preg_match('#^.\^(.*)\$.[a-zA-Z]*$#', $regex, $rx)` and `$rx[1]`
/// (null, read as `''`, when it does not match).
fn body_of(body: &Pcre, regex: &[u8]) -> Vec<u8> {
    preg_match(body, regex)
        .and_then(|m| match m.get(&Key::Int(1)) {
            Some(Value::String(s)) => Some(s.as_bytes().to_vec()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The `?P<name>` of each named group: `(offset, end, name)`, as
/// `'#\?P<([^>]++)>#'` finds them.
fn named_groups(regex: &[u8]) -> Vec<(usize, usize, &[u8])> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + 3 <= regex.len() {
        if regex[i..].starts_with(b"?P<") {
            let start = i + 3;
            let end = regex[start..]
                .iter()
                .position(|&b| b == b'>')
                .map_or(regex.len(), |p| start + p);
            if end > start && end < regex.len() {
                found.push((i, end + 1, &regex[start..end]));
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// `preg_replace_callback('#\?P<([^>]++)>#', $state->getVars, $rx)`: each
/// name goes to `$state->vars` and is removed, except `_route`, whose
/// group becomes non-capturing.
fn take_vars(regex: &[u8]) -> (Vec<u8>, Vec<PhpString>) {
    let mut out = Vec::new();
    let mut vars = Vec::new();
    let mut last = 0;
    for (start, end, name) in named_groups(regex) {
        out.extend_from_slice(&regex[last..start]);
        vars.push(PhpString::from(name));
        last = end;
    }
    out.extend_from_slice(&regex[last..]);
    (out, vars)
}

/// `preg_replace('#\?P<[^>]++>#', '?:', $rx)`.
fn unname_groups(regex: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut last = 0;
    for (start, end, _) in named_groups(regex) {
        out.extend_from_slice(&regex[last..start]);
        out.extend_from_slice(b"?:");
        last = end;
    }
    out.extend_from_slice(&regex[last..]);
    out
}

/// `compileStaticPrefixCollection($tree, $state, $prefixLen,
/// $conditions)`: a regexp tree of subpatterns that matches nested
/// same-prefix routes.
fn compile_static_prefix_collection(
    tree: &StaticPrefixCollection<Leaf>,
    state: &mut State,
    prefix_len: usize,
    conditions: &mut ConditionList,
) -> Result<(), Error> {
    let mut prev_regex: Option<PhpString> = None;

    for item in tree.routes() {
        let leaf = match item {
            Item::Collection(route) => {
                prev_regex = None;
                let prefix = route.prefix().get(prefix_len..).unwrap_or_default();
                let mut rx = vec![b'|'];
                rx.extend_from_slice(prefix);
                rx.extend_from_slice(b"(?");
                state.mark += rx.len();
                state.regex.extend(rx);
                compile_static_prefix_collection(
                    route,
                    state,
                    prefix_len + prefix.len(),
                    conditions,
                )?;
                state.regex.push(b')');
                state.mark_tail += 1;
                continue;
            }
            Item::Route(leaf) => leaf,
        };

        let compiled = compiled_route(&leaf.route)?;
        let mut vars = state.host_vars.clone();
        // as in UrlMatcher, a variable that is also in the host takes the value of the host: groups named "_route" are skipped
        vars.extend(leaf.vars.iter().map(|var| {
            if state.host_vars.contains(var) {
                PhpString::from("_route")
            } else {
                var.clone()
            }
        }));
        let entry = compile_route(
            &leaf.route,
            &leaf.name,
            Vars::Names(vars),
            leaf.has_trailing_slash,
            leaf.has_trailing_var,
            conditions,
        )?;

        if prev_regex.as_ref() == Some(compiled.regex()) {
            state.routes_at_mark().push(entry);
            continue;
        }

        state.mark =
            (state.mark + 3 + state.mark_tail + leaf.regex.len()).saturating_sub(prefix_len);
        state.mark_tail = 2 + state.mark.to_string().len();
        let mut rx = vec![b'|'];
        rx.extend_from_slice(leaf.regex.get(prefix_len..).unwrap_or_default());
        rx.extend_from_slice(b"(*:");
        rx.extend_from_slice(state.mark.to_string().as_bytes());
        rx.push(b')');
        state.regex.extend(rx);

        prev_regex = Some(compiled.regex().clone());
        let mark = state.mark();
        match state.routes.iter_mut().find(|(m, _)| *m == mark) {
            Some((_, routes)) => *routes = vec![entry],
            None => state.routes.push((mark, vec![entry])),
        }
    }

    Ok(())
}

/// `compileRoute($route, $name, $vars, $hasTrailingSlash,
/// $hasTrailingVar, $conditions)`.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
fn compile_route(
    route: &Route,
    name: &PhpString,
    vars: Vars,
    has_trailing_slash: bool,
    has_trailing_var: bool,
    conditions: &mut ConditionList,
) -> Result<RouteEntry, Error> {
    let mut defaults = route.defaults().clone();
    let name = if isset(&defaults, b"_canonical_route")
        && let Some(canonical) = defaults.remove(&Key::from_bytes(b"_canonical_route"))
    {
        canonical
    } else {
        Value::String(name.clone())
    };

    let condition = if route.condition().is_empty() {
        None
    } else {
        Some(conditions.index(route.condition())?)
    };

    let mut ret = PhpArray::new();
    ret.insert(Key::from_bytes(b"_route"), name);
    ret.union(&defaults);

    Ok(RouteEntry {
        ret: Some(ret),
        vars,
        methods: flip(route.methods()),
        schemes: flip(route.schemes()),
        has_trailing_slash,
        has_trailing_var,
        condition,
    })
}

/// `array_flip($values) ?: null` for a list of strings.
fn flip(values: &PhpArray) -> Option<PhpArray> {
    let mut flipped = PhpArray::new();
    for (index, value) in values.iter() {
        if let Value::String(s) = value {
            let index = match index {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            };
            flipped.insert(Key::from_bytes(s.as_bytes()), index);
        }
    }
    (!flipped.is_empty()).then_some(flipped)
}

/// `rtrim($s, '/')`.
fn rtrim_slashes(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&b| b != b'/').map_or(0, |e| e + 1);
    &s[..end]
}
