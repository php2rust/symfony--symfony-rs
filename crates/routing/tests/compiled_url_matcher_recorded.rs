//! `CompiledUrlMatcherDumper::getCompiledRoutes()` and `CompiledUrlMatcher`
//! against PHP 8.4.27 running the pinned symfony/routing, recorded by
//! `oracle/recorders/routing_compiled_url_matcher.php` (`scripts/record.sh
//! routing-compiled-url-matcher`): the 15 collections of
//! `CompiledUrlMatcherDumperTest::getRouteCollections()`, whose `testDump`
//! compares `dump()`'s PHP file (not ported), and 1,000 generated
//! collections. The compiled routes are compared as the whole array; a
//! collection with a condition is refused instead (`ExpressionLanguage` is
//! not ported). Each request is matched by `CompiledUrlMatcher` and by a
//! redirecting one, compared as in `url_matcher_recorded.rs`.
//!
//! One collection differs in its compiled form only: the 1,000 routes of
//! `compiled_url_matcher10.php`, whose expression PCRE finds too large, so
//! upstream retries with smaller chunks (not reproduced, see
//! `CompiledUrlMatcherDumper`). Its requests are still compared.
//!
//! Upstream: none

use php_value::{PhpArray, PhpString, Value, vectors};
use serde_json::Value as Json;
use symfony_routing::compiled_url_matcher::CompiledUrlMatcher;
use symfony_routing::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use symfony_routing::exception::{Detail, Error};
use symfony_routing::redirectable_url_matcher::RedirectableUrlMatcherInterface;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;

type TestError = Box<dyn std::error::Error + Send + Sync>;

const DATA: &str = include_str!("data/compiled_url_matcher.json");

fn bytes(json: &Json) -> Result<Vec<u8>, TestError> {
    vectors::base64(json.as_str().ok_or("expected base64")?)
}

fn array(json: &Json) -> Result<PhpArray, TestError> {
    match vectors::decode(json)? {
        Value::Array(a) => Ok(a),
        other => Err(format!("expected an array, got {other:?}").into()),
    }
}

fn strings(json: &Json) -> Result<Vec<PhpString>, TestError> {
    json.as_array()
        .ok_or("expected a list")?
        .iter()
        .map(|s| bytes(s).map(PhpString::from))
        .collect()
}

fn collection(entries: &Json) -> Result<RouteCollection, TestError> {
    let mut routes = RouteCollection::new();
    for entry in entries.as_array().ok_or("entries")? {
        let route = Route::with(
            bytes(&entry[1])?,
            Arguments {
                defaults: array(&entry[2])?,
                requirements: array(&entry[3])?,
                options: array(&entry[4])?,
                host: PhpString::from(bytes(&entry[5])?),
                schemes: strings(&entry[6])?,
                methods: strings(&entry[7])?,
                condition: PhpString::from(bytes(&entry[9])?),
            },
        )?;
        routes.add(
            PhpString::from(bytes(&entry[0])?),
            route,
            entry[8].as_i64().ok_or("priority")?,
        );
    }
    Ok(routes)
}

/// The recorder's subclass: `['_redirect' => [$path, $route, $scheme]]`.
struct Redirecting;

impl RedirectableUrlMatcherInterface for Redirecting {
    fn redirect(
        &self,
        path: &[u8],
        route: &PhpString,
        scheme: Option<&[u8]>,
    ) -> Result<PhpArray, Error> {
        let target = PhpArray::list([
            Value::string(path.to_vec()),
            Value::String(route.clone()),
            scheme.map_or(Value::Null, |s| Value::string(s.to_vec())),
        ]);
        Ok(std::iter::once(("_redirect", Value::Array(target))).collect())
    }
}

/// What a match came to, in a form both sides produce.
#[derive(Debug, PartialEq)]
enum Outcome {
    Ok(PhpArray),
    Throws {
        class: String,
        message: Vec<u8>,
        allowed: Vec<Vec<u8>>,
    },
}

fn actual(result: Result<PhpArray, Error>) -> Outcome {
    match result {
        Ok(attributes) => Outcome::Ok(attributes),
        Err(e) => Outcome::Throws {
            class: e.class().name().to_owned(),
            message: e.message().as_bytes().to_vec(),
            allowed: match e.detail() {
                Detail::AllowedMethods(methods) => {
                    methods.iter().map(|m| m.as_bytes().to_vec()).collect()
                }
                _ => Vec::new(),
            },
        },
    }
}

fn expected(json: &Json) -> Result<Outcome, TestError> {
    Ok(if json[0] == "ok" {
        Outcome::Ok(array(&json[1])?)
    } else {
        Outcome::Throws {
            class: json[1].as_str().ok_or("class")?.to_owned(),
            message: bytes(&json[2])?,
            allowed: json[3]
                .as_array()
                .ok_or("allowed")?
                .iter()
                .map(bytes)
                .collect::<Result<_, _>>()?,
        }
    })
}

/// The collection whose expression PCRE finds too large.
const TOO_LARGE: &str = "compiled_url_matcher10.php";

#[test]
fn compiles_and_matches_as_recorded() -> Result<(), TestError> {
    let cases: Json = serde_json::from_str(DATA)?;
    let cases = cases.as_array().ok_or("cases")?;
    let mut failures = Vec::new();
    let mut requests = 0;
    let mut compiled_count = 0;
    for (index, case) in cases.iter().enumerate() {
        let name = case[0]
            .as_str()
            .map_or_else(|| format!("case {index}"), str::to_owned);
        let routes = collection(&case[1])?;
        let compiled = CompiledUrlMatcherDumper::new(routes).get_compiled_routes();
        let recorded = &case[2];
        let has_condition = recorded[2].as_bool() == Some(true);
        let compiled = match (compiled, recorded[0].as_str()) {
            (Err(e), _) if has_condition => {
                if e.class().name() != "LogicException" {
                    failures.push(format!("{name}: a condition refused with {e:?}"));
                }
                continue;
            }
            (Ok(compiled), Some("ok")) if !has_condition => {
                let want = array(&recorded[1])?;
                if compiled.to_array() != want && name != TOO_LARGE {
                    failures.push(format!(
                        "{name}: compiled routes differ:\n got {:?}\nwant {want:?}",
                        compiled.to_array()
                    ));
                    continue;
                }
                compiled_count += 1;
                compiled
            }
            (got, _) => {
                failures.push(format!("{name}: got {got:?}, want {recorded}"));
                continue;
            }
        };
        // one matcher per collection, so its expressions compile once
        let mut plain = CompiledUrlMatcher::new(compiled.clone(), RequestContext::default());
        let mut redirecting =
            CompiledUrlMatcher::redirectable(compiled, RequestContext::default(), Redirecting);
        for request in case[3].as_array().ok_or("requests")? {
            let path = bytes(&request[0])?;
            let context = RequestContext::new(
                bytes(&request[4])?,
                request[1].as_str().ok_or("method")?,
                request[2].as_str().ok_or("host")?,
                request[3].as_str().ok_or("scheme")?,
                80,
                443,
                "/",
                "",
                None,
            );
            plain.set_context(context.clone());
            redirecting.set_context(context);
            for (kind, got, want) in [
                (
                    "CompiledUrlMatcher",
                    actual(plain.match_path(&path)),
                    &request[5],
                ),
                (
                    "redirecting CompiledUrlMatcher",
                    actual(redirecting.match_path(&path)),
                    &request[6],
                ),
            ] {
                let want = expected(want)?;
                if got != want {
                    failures.push(format!(
                        "{name} {kind} {:?}: got {got:?}, want {want:?}",
                        String::from_utf8_lossy(&path)
                    ));
                }
            }
            requests += 1;
        }
    }
    assert!(
        compiled_count >= 1_000,
        "{compiled_count} compiled collections"
    );
    assert!(requests >= 5_500, "{requests} requests");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures[..failures.len().min(10)].join("\n")
    );
    Ok(())
}
