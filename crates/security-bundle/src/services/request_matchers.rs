//! The constructors of the request matcher services the security
//! extension registers (`createRequestMatcher()`: a `ChainRequestMatcher`
//! of method, path, host, IPs, attributes and port matchers), and the
//! access map whose `add()` the `access_control` rules call.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request_matcher::attributes_request_matcher::AttributesRequestMatcher;
use symfony_http_foundation::request_matcher::host_request_matcher::HostRequestMatcher;
use symfony_http_foundation::request_matcher::ips_request_matcher::IpsRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher::path_request_matcher::PathRequestMatcher;
use symfony_http_foundation::request_matcher::port_request_matcher::PortRequestMatcher;
use symfony_http_foundation::request_matcher::scheme_request_matcher::SchemeRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_matcher_object::{
    REQUEST_MATCHER_INTERFACE, RequestMatcherObject,
};
use symfony_http_foundation::request_object::{self, RequestObject};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_http_kernel::services::argument;
use symfony_security_http::access_map::{AccessMap, AccessMapInterface, Patterns};

use super::object::{self, ServiceObject};
use super::{add, type_error};

const REQUEST_MATCHER_INTERFACES: &[&str] = &[REQUEST_MATCHER_INTERFACE];
const NAMESPACE: &str = "Symfony\\Component\\HttpFoundation\\RequestMatcher\\";
const CHAIN_REQUEST_MATCHER: &str = "Symfony\\Component\\HttpFoundation\\ChainRequestMatcher";

/// The request matcher a value holds.
pub fn request_matcher_of(value: &Value) -> Option<Arc<dyn RequestMatcherInterface>> {
    ServiceObject::<dyn RequestMatcherInterface>::of(value)
        .or_else(|| Some(Arc::new(RequestMatcherObject::of(value)?)))
}

fn matcher(class: &str, matcher: Arc<dyn RequestMatcherInterface>) -> Value {
    ServiceObject::with_methods(class, REQUEST_MATCHER_INTERFACES, matcher, MATCHER_METHODS)
}

/// `matches($request)`, for the code of an application that takes the
/// matcher of a firewall.
const MATCHER_METHODS: &[object::Method<dyn RequestMatcherInterface>] =
    &[("matches", |matcher, arguments| {
        let method = format!("{REQUEST_MATCHER_INTERFACE}::matches");
        let request = request_argument(&method, arguments)?;
        let matches = matcher.matches_shared(&request);
        matches.map(Value::Bool).map_err(|error| to_thrown(&*error))
    })];

/// A `string|string[]` argument: its strings.
fn strings(value: &Value) -> Vec<PhpString> {
    match value {
        Value::Array(array) => array.values().filter_map(Value::to_php_string).collect(),
        Value::Null => Vec::new(),
        other => other.to_php_string().into_iter().collect(),
    }
}

/// `$arguments[0]`.
fn first(arguments: &PhpArray, name: &str) -> Value {
    argument(arguments, 0, name)
}

/// The access map: `AccessMap` whose rules PHP code adds with `add()`.
#[derive(Default)]
pub struct SharedAccessMap(Mutex<AccessMap>);

impl SharedAccessMap {
    fn lock(&self) -> std::sync::MutexGuard<'_, AccessMap> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AccessMapInterface for SharedAccessMap {
    fn get_patterns(&self, request: &RequestHandle) -> Result<Patterns, Throwable> {
        self.lock().get_patterns(request)
    }
}

/// `add($requestMatcher, $attributes, $channel)`.
fn add_rule(map: &SharedAccessMap, arguments: &[Value]) -> Result<Value, Thrown> {
    let value = |i: usize| arguments.get(i).cloned().unwrap_or_default();
    let request_matcher = match value(0) {
        Value::Null => None,
        matcher => Some(request_matcher_of(&matcher).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{}::add(): Argument #1 ($requestMatcher) must be of type {REQUEST_MATCHER_INTERFACE}, {} given",
                    AccessMap::CLASS,
                    matcher.debug_type()
                ),
                0,
            )
        })?),
    };
    let attributes = value(1).as_array().cloned().unwrap_or_default();
    let channel = value(2)
        .to_php_string()
        .filter(|_| !value(2).is_null())
        .map(|c| c.to_string_lossy().into_owned());
    map.lock()
        .add(request_matcher, attributes, channel.as_deref());
    Ok(Value::Null)
}

/// The request argument of `$class::$method($request)`.
fn request_argument(method: &str, arguments: &[Value]) -> Result<RequestHandle, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    RequestObject::handle(given).ok_or_else(|| {
        let message = format!(
            "{method}(): Argument #1 ($request) must be of type {}, {} given",
            request_object::CLASS,
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    })
}

/// The methods of the access map.
const ACCESS_MAP_METHODS: &[object::Method<SharedAccessMap>] = &[
    ("add", add_rule),
    ("getPatterns", |map, arguments| {
        let request = request_argument(&format!("{}::getPatterns", AccessMap::CLASS), arguments)?;
        let patterns = map.get_patterns(&request);
        let (attributes, channel) = patterns.map_err(|error| to_thrown(&*error))?;
        Ok(PhpArray::list([
            attributes.map_or(Value::Null, Value::from),
            channel.map_or(Value::Null, Value::from),
        ])
        .into())
    }),
];

/// The access map a value holds.
pub fn access_map_of(value: &Value) -> Option<Arc<dyn AccessMapInterface>> {
    if let Some(map) = ServiceObject::<SharedAccessMap>::of(value) {
        return Some(map);
    }
    ServiceObject::<AccessMap>::of(value).map(|map| map as Arc<dyn AccessMapInterface>)
}

/// The access map service.
pub fn access_map(class: &str, interfaces: &'static [&'static str]) -> Value {
    ServiceObject::with_methods(
        class,
        interfaces,
        Arc::new(SharedAccessMap::default()),
        ACCESS_MAP_METHODS,
    )
}

/// Builds a request matcher from its constructor arguments.
type MatcherFactory = fn(&PhpArray) -> Arc<dyn RequestMatcherInterface>;

/// Registers the constructors.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, CHAIN_REQUEST_MATCHER, |arguments| {
        let matchers = first(arguments, "matchers");
        let mut chain = Vec::new();
        if let Value::Array(array) = &matchers {
            for value in array.values() {
                chain.push(request_matcher_of(value).ok_or_else(|| {
                    type_error(CHAIN_REQUEST_MATCHER, 0, "matchers", "iterable", &matchers)
                })?);
            }
        }
        Ok(matcher(
            CHAIN_REQUEST_MATCHER,
            Arc::new(ChainRequestMatcher::new(chain)),
        ))
    });
    let classes: [(&str, MatcherFactory); 7] = [
        ("MethodRequestMatcher", |a| {
            Arc::new(MethodRequestMatcher::new(strings(&first(a, "methods"))))
        }),
        ("PathRequestMatcher", |a| {
            Arc::new(PathRequestMatcher::new(
                first(a, "regexp").to_php_string().unwrap_or_default(),
            ))
        }),
        ("HostRequestMatcher", |a| {
            Arc::new(HostRequestMatcher::new(
                first(a, "regexp").to_php_string().unwrap_or_default(),
            ))
        }),
        ("IpsRequestMatcher", |a| {
            Arc::new(IpsRequestMatcher::new(strings(&first(a, "ips"))))
        }),
        ("AttributesRequestMatcher", |a| {
            let regexps = first(a, "regexps").as_array().cloned().unwrap_or_default();
            Arc::new(AttributesRequestMatcher::new(regexps.iter().map(
                |(key, regexp)| {
                    (
                        String::from_utf8_lossy(&key.bytes()).into_owned(),
                        regexp.to_php_string().unwrap_or_default(),
                    )
                },
            )))
        }),
        ("PortRequestMatcher", |a| {
            Arc::new(PortRequestMatcher::new(
                php2rs_compatibility_tools::value::ops::to_int(&first(a, "port")),
            ))
        }),
        ("SchemeRequestMatcher", |a| {
            Arc::new(SchemeRequestMatcher::new(strings(&first(a, "scheme"))))
        }),
    ];
    for (name, constructor) in classes {
        let class = format!("{NAMESPACE}{name}");
        let id = class.clone();
        add(registry, &class, move |arguments| {
            Ok(matcher(&id, constructor(arguments)))
        });
    }
}
