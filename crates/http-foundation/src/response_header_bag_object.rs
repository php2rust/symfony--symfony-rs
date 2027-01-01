//! The headers of a response as a PHP object (`$response->headers`): the
//! methods of `HeaderBag` and of `ResponseHeaderBag`. The object reads and
//! changes the headers of the shared response.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::iteration::{PairsIterator, PhpIterator};
use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value,
};

use crate::bag_object::{
    Arguments, HEADER_METHODS, METHODS, change_headers, header_values, read_headers,
};
use crate::cookie_object::CookieObject;
use crate::exception::Result;
use crate::header_bag::{ClearCookie, CookieTree, Cookies, Ordered, ResponseHeaderBag, Values};
use crate::header_utils;
use crate::request_object::{HEADER_BAG_CLASS, thrown, wrong_type};
use crate::response::Response;

/// `Symfony\Component\HttpFoundation\ResponseHeaderBag`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\ResponseHeaderBag";

/// The methods that `HeaderBag` does not have.
const OWN_METHODS: [&str; 7] = [
    "allPreserveCase",
    "allPreserveCaseWithoutCookies",
    "setCookie",
    "removeCookie",
    "getCookies",
    "clearCookie",
    "makeDisposition",
];

/// The headers of one response.
#[derive(Debug)]
pub(crate) struct ResponseHeaderBagObject(Handle<Response>);

/// The headers as an array of lists.
fn lists(headers: &Ordered<Values>) -> Value {
    let headers = headers.iter();
    let headers = headers.map(|(name, values)| (name.clone(), header_values(values)));
    Value::Array(headers.collect())
}

/// `COOKIES_ARRAY`: the cookies by domain, path and name.
fn tree(cookies: &CookieTree) -> Value {
    let cookie = |(name, cookie): (&Key, &_)| {
        let cookie: &crate::cookie::Cookie = cookie;
        (name.clone(), CookieObject::value(cookie.clone()))
    };
    let domains = cookies.iter().map(|(domain, paths)| {
        let paths = paths.iter().map(|(path, names)| {
            let names: PhpArray = names.iter().map(cookie).collect();
            (path.clone(), Value::Array(names))
        });
        (domain.clone(), Value::Array(paths.collect()))
    });
    Value::Array(domains.collect())
}

/// The methods of `ResponseHeaderBag` alone that change it.
fn change(
    bag: &mut ResponseHeaderBag,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<std::result::Result<(), Thrown>> {
    let text = |index: usize| arguments.given(index).then(|| arguments.text(index));
    // `?string $path = '/'`
    let path = || match arguments.0.get(1) {
        None => Some("/".to_owned()),
        Some(_) => text(1),
    };
    match name {
        "setcookie" => {
            let given = arguments.value(0);
            let Some(cookie) = CookieObject::cookie(&given) else {
                let expected = ("cookie", crate::cookie_object::CLASS);
                return Some(Err(wrong_type(CLASS, "setCookie", expected, &given)));
            };
            bag.set_cookie(cookie);
        }
        "removecookie" => {
            bag.remove_cookie(&arguments.text(0), path().as_deref(), text(2).as_deref());
        }
        "clearcookie" => {
            let options = ClearCookie {
                secure: arguments.flag(3, false),
                http_only: arguments.flag(4, true),
                same_site: arguments.nullable(5),
                partitioned: arguments.flag(6, false),
            };
            let (path, domain) = (path(), text(2));
            let cleared = bag.clear_cookie(
                &arguments.text(0),
                path.as_deref(),
                domain.as_deref(),
                options,
            );
            return Some(cleared.map_err(|error| thrown(&error)));
        }
        _ => return None,
    }
    Some(Ok(()))
}

/// The methods of `ResponseHeaderBag` alone that read.
fn read(bag: &ResponseHeaderBag, name: &str, arguments: &Arguments<'_>) -> Option<Result<Value>> {
    Some(match name {
        "allpreservecase" => Ok(lists(&bag.all_preserve_case())),
        "allpreservecasewithoutcookies" => Ok(lists(&bag.all_preserve_case_without_cookies())),
        "getcookies" => {
            let format = match arguments.0.first() {
                None => ResponseHeaderBag::COOKIES_FLAT.to_owned(),
                Some(_) => arguments.text(0),
            };
            bag.get_cookies(&format).map(|cookies| match cookies {
                Cookies::Flat(cookies) => {
                    let cookies = cookies.into_iter().map(CookieObject::value);
                    Value::Array(PhpArray::list(cookies))
                }
                Cookies::Array(cookies) => tree(&cookies),
            })
        }
        "makedisposition" => header_utils::make_disposition(
            arguments.string(0).as_bytes(),
            arguments.string(1).as_bytes(),
            arguments.string(2).as_bytes(),
        )
        .map(Value::String),
        _ => return None,
    })
}

impl ResponseHeaderBagObject {
    /// The object of the headers of `response`, as a value.
    pub(crate) fn value(response: Handle<Response>) -> Value {
        Value::Object(Arc::new(Self(response)))
    }

    /// A loop over the headers, which does not give the cookies.
    fn pairs(&self) -> Vec<(Value, Value)> {
        self.0.with(|response| {
            let headers = response.headers().iter();
            headers
                .map(|(name, values)| (Value::String(name), header_values(values)))
                .collect()
        })
    }
}

impl PhpObject for ResponseHeaderBagObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let methods = METHODS.iter().chain(&HEADER_METHODS).chain(&OWN_METHODS);
        methods.map(|&method| method.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        let arguments = Arguments(arguments);
        let changed = self.0.with_mut(|response| {
            let bag = response.headers_mut();
            change(bag, &name, &arguments).or_else(|| {
                let changed = change_headers(bag, &name, &arguments)?;
                Some(changed.map_err(|error| thrown(&error)))
            })
        });
        if let Some(changed) = changed {
            return Some(changed.map(|()| Value::Null));
        }
        self.0.with(|response| {
            let bag = response.headers();
            if let Some(result) = read(bag, &name, &arguments) {
                return Some(result.map_err(|error| thrown(&error)));
            }
            Some(Ok(match name.as_str() {
                "all" if !arguments.given(0) => lists(&bag.all()),
                "keys" => {
                    let keys = bag.keys().into_iter().map(Value::String);
                    Value::Array(PhpArray::list(keys))
                }
                "count" => Value::Int(i64::try_from(bag.count()).unwrap_or(i64::MAX)),
                "getiterator" => {
                    let headers = bag.iter();
                    let headers = headers.map(|(name, values)| {
                        (Key::from_bytes(name.as_bytes()), header_values(values))
                    });
                    Value::new_object(ArrayIterator::new(headers.collect()))
                }
                name => {
                    let result = read_headers(bag, name, &arguments)?;
                    return Some(result.map_err(|error| thrown(&error)));
                }
            }))
        })
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
            HEADER_BAG_CLASS,
            "Countable",
            "IteratorAggregate",
            "Traversable",
        ]
        .iter()
        .any(|known| class.eq_ignore_ascii_case(known))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.0.with(|response| response.headers().to_php_string()))
    }

    fn iterator(&self) -> Option<std::result::Result<Box<dyn PhpIterator>, Thrown>> {
        Some(Ok(Box::new(PairsIterator::new(self.pairs()))))
    }

    fn php_count(&self) -> Option<std::result::Result<i64, Thrown>> {
        let count = self.0.with(|response| response.headers().count());
        Some(Ok(i64::try_from(count).unwrap_or(i64::MAX)))
    }
}
