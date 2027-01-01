//! The bags of a request as PHP objects (`$request->query`,
//! `$request->attributes`, `$request->headers`): their public methods, for
//! templates and code in PHP style. An object reads and changes the bag of
//! the shared request, as the object that PHP's property holds does. Not
//! upstream's.
//!
//! Not there: `getEnum()` and `filterCallback()`, which take a PHP class.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::filter::FILTER_DEFAULT;
use php2rs_compatibility_tools::value::iteration::{PairsIterator, PhpIterator};
use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, datetime};

use crate::exception::Result;
use crate::header_bag::{HeaderBag, HeaderValues, Values};
use crate::input_bag::InputBag;
use crate::parameter_bag::{ParameterBag, key_string};
use crate::request::Request;
use crate::request_object::{
    HEADER_BAG_CLASS, INPUT_BAG_CLASS, PARAMETER_BAG_CLASS, SERVER_BAG_CLASS, thrown,
};
use crate::request_stack::RequestHandle;
use crate::response::date_argument;

/// `Symfony\Component\HttpFoundation\FileBag`.
pub const FILE_BAG_CLASS: &str = "Symfony\\Component\\HttpFoundation\\FileBag";

/// The methods that every bag has.
pub(crate) const METHODS: [&str; 10] = [
    "all",
    "keys",
    "replace",
    "add",
    "get",
    "set",
    "has",
    "remove",
    "getIterator",
    "count",
];

/// The methods of `ParameterBag` that `HeaderBag` does not have.
const PARAMETER_METHODS: [&str; 7] = [
    "getAlpha",
    "getAlnum",
    "getDigits",
    "getString",
    "getInt",
    "getBoolean",
    "filter",
];

/// The methods of `HeaderBag` alone.
pub(crate) const HEADER_METHODS: [&str; 6] = [
    "__toString",
    "contains",
    "addCacheControlDirective",
    "hasCacheControlDirective",
    "getCacheControlDirective",
    "removeCacheControlDirective",
];

/// Which bag of the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bag {
    Attributes,
    Request,
    Query,
    Cookies,
    Server,
    Files,
    Headers,
}

/// One bag of a request.
#[derive(Debug)]
pub(crate) struct BagObject {
    request: RequestHandle,
    bag: Bag,
}

/// The parameters of a bag at one moment. The methods that read them can
/// call PHP code, so they do not hold the request.
enum Parameters {
    Plain(ParameterBag),
    Input(InputBag),
}

/// The same method of both.
macro_rules! read {
    ($parameters:expr, $bag:ident => $call:expr) => {
        match $parameters {
            Parameters::Plain($bag) => $call,
            Parameters::Input($bag) => $call,
        }
    };
}

/// The arguments of a call.
pub(crate) struct Arguments<'a>(pub(crate) &'a [Value]);

impl Arguments<'_> {
    pub(crate) fn value(&self, index: usize) -> Value {
        self.0.get(index).cloned().unwrap_or(Value::Null)
    }

    pub(crate) fn given(&self, index: usize) -> bool {
        self.0.get(index).is_some_and(|value| !value.is_null())
    }

    pub(crate) fn string(&self, index: usize) -> PhpString {
        self.value(index).to_php_string().unwrap_or_default()
    }

    pub(crate) fn text(&self, index: usize) -> String {
        self.string(index).to_string_lossy().into_owned()
    }

    pub(crate) fn array(&self, index: usize) -> PhpArray {
        self.value(index).as_array().cloned().unwrap_or_default()
    }

    /// `?string`.
    pub(crate) fn nullable(&self, index: usize) -> Option<PhpString> {
        self.given(index).then(|| self.string(index))
    }

    /// `bool`, or `default` when it is not there.
    pub(crate) fn flag(&self, index: usize, default: bool) -> bool {
        self.0.get(index).map_or(default, Value::is_truthy)
    }

    /// The headers of an array.
    pub(crate) fn headers(&self, index: usize) -> Vec<(Vec<u8>, HeaderValues)> {
        let headers = self.array(index);
        let headers = headers.iter();
        let headers = headers.map(|(key, values)| (key.bytes().to_vec(), to_header(values)));
        headers.collect()
    }
}

impl BagObject {
    pub(crate) fn value(request: RequestHandle, bag: Bag) -> Value {
        Value::Object(Arc::new(Self { request, bag }))
    }

    /// A bag that belongs to no request (`$request->getPayload()`).
    pub(crate) fn of_input(bag: InputBag) -> Value {
        let mut request = Request::default();
        *request.request_mut() = bag;
        Self::value(RequestHandle::new(request), Bag::Request)
    }

    fn parameters(&self) -> Parameters {
        self.request.with(|request| match self.bag {
            Bag::Request => Parameters::Input(request.request().clone()),
            Bag::Query => Parameters::Input(request.query().clone()),
            Bag::Cookies => Parameters::Input(request.cookies().clone()),
            Bag::Server => Parameters::Plain(ParameterBag::clone(request.server())),
            Bag::Files => Parameters::Plain(ParameterBag::clone(request.files())),
            Bag::Attributes | Bag::Headers => Parameters::Plain(request.attributes().clone()),
        })
    }

    /// `all()`.
    fn all(&self) -> PhpArray {
        if self.bag == Bag::Headers {
            return self.request.with(|request| {
                let headers = request.headers().all();
                headers
                    .iter()
                    .map(|(key, values)| (key.clone(), header_values(values)))
                    .collect()
            });
        }
        read!(self.parameters(), bag => bag.all().clone())
    }

    /// A loop over the bag: the keys are strings.
    fn pairs(&self) -> Vec<(Value, Value)> {
        let all = self.all();
        let pairs = all.iter();
        pairs
            .map(|(key, value)| (Value::String(key_string(key)), value.clone()))
            .collect()
    }

    /// The methods that change a bag, and `None` for another one.
    fn change(&self, name: &str, arguments: &Arguments<'_>) -> Option<Result<()>> {
        let key = arguments.text(0);
        self.request.with_mut(|request| {
            let bag = match self.bag {
                Bag::Headers => return change_headers(request.headers_mut(), name, arguments),
                Bag::Files => return change_files(request, name, arguments),
                Bag::Attributes => request.attributes_mut(),
                Bag::Server => &mut **request.server_mut(),
                Bag::Request => return change_input(request.request_mut(), name, arguments),
                Bag::Query => return change_input(request.query_mut(), name, arguments),
                Bag::Cookies => return change_input(request.cookies_mut(), name, arguments),
            };
            match name {
                "replace" => bag.replace(arguments.array(0)),
                "add" => bag.add(arguments.array(0)),
                "set" => bag.set(&key, arguments.value(1)),
                "remove" => bag.remove(&key),
                _ => return None,
            }
            Some(Ok(()))
        })
    }

    /// The methods that only headers have, and those that differ there.
    fn read_header(&self, name: &str, arguments: &Arguments<'_>) -> Option<Result<Value>> {
        self.request
            .with(|request| read_headers(request.headers(), name, arguments))
    }

    /// The methods of `ParameterBag` that read.
    fn read(&self, name: &str, arguments: &Arguments<'_>) -> Option<Result<Value>> {
        let key = arguments.text(0);
        let default = arguments.value(1);
        let parameters = self.parameters();
        Some(match name {
            "all" if arguments.given(0) => {
                read!(parameters, bag => bag.all_of(&key)).map(Value::Array)
            }
            "get" => match parameters {
                Parameters::Plain(bag) => Ok(bag.get(&key, default)),
                Parameters::Input(bag) => bag.get(&key, default),
            },
            "has" => Ok(Value::Bool(read!(parameters, bag => bag.has(&key)))),
            "getalpha" => read!(parameters, bag => bag.get_alpha(&key, arguments.string(1)))
                .map(Value::String),
            "getalnum" => read!(parameters, bag => bag.get_alnum(&key, arguments.string(1)))
                .map(Value::String),
            "getdigits" => read!(parameters, bag => bag.get_digits(&key, arguments.string(1)))
                .map(Value::String),
            "getstring" => read!(parameters, bag => bag.get_string(&key, arguments.string(1)))
                .map(Value::String),
            "getint" => {
                read!(parameters, bag => bag.get_int(&key, to_int(&default))).map(Value::Int)
            }
            "getboolean" => read!(parameters, bag => bag.get_boolean(&key, default.is_truthy()))
                .map(Value::Bool),
            "filter" => {
                let filter = if arguments.given(2) {
                    to_int(&arguments.value(2))
                } else {
                    FILTER_DEFAULT
                };
                let options = match arguments.value(3) {
                    Value::Null => Value::Array(PhpArray::new()),
                    options => options,
                };
                read!(parameters, bag => bag.filter(&key, default, filter, &options))
            }
            _ => return None,
        })
    }
}

/// The methods that change an input bag.
fn change_input(bag: &mut InputBag, name: &str, arguments: &Arguments<'_>) -> Option<Result<()>> {
    Some(match name {
        "replace" => bag.replace(arguments.array(0)),
        "add" => bag.add(arguments.array(0)),
        "set" => bag.set(&arguments.text(0), arguments.value(1)),
        "remove" => {
            bag.remove(&arguments.text(0));
            Ok(())
        }
        _ => return None,
    })
}

/// The methods that change the files.
fn change_files(
    request: &mut Request,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Result<()>> {
    let bag = request.files_mut();
    Some(match name {
        "replace" => bag.replace(arguments.array(0)),
        "add" => bag.add(arguments.array(0)),
        "set" => bag.set(&arguments.text(0), arguments.value(1)),
        "remove" => {
            bag.remove(&arguments.text(0));
            Ok(())
        }
        _ => return None,
    })
}

/// The methods that only headers have, and those that differ there.
pub(crate) fn read_headers(
    bag: &HeaderBag,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Result<Value>> {
    let key = arguments.text(0);
    if name == "getdate" {
        let date = bag.get_date(&key, date_argument(&arguments.value(1)));
        return Some(date.map(date_value));
    }
    Some(Ok(match name {
        "__tostring" => Value::String(bag.to_php_string()),
        "all" if arguments.given(0) => header_values(&bag.all_of(&key)),
        "get" => {
            let default = arguments.given(1).then(|| arguments.text(1));
            bag.get(&key, default.as_deref())
                .map_or(Value::Null, Value::String)
        }
        "has" => Value::Bool(bag.has(&key)),
        "contains" => Value::Bool(bag.contains(&key, &arguments.text(1))),
        "hascachecontroldirective" => Value::Bool(bag.has_cache_control_directive(&key)),
        "getcachecontroldirective" => bag.get_cache_control_directive(&key),
        _ => return None,
    }))
}

/// `?\DateTimeImmutable`.
pub(crate) fn date_value(date: Option<datetime::DateTimeImmutable>) -> Value {
    date.map_or(Value::Null, |date| {
        Value::new_object(DateTimeImmutable::from(&date))
    })
}

/// The methods that change the headers.
pub(crate) fn change_headers(
    bag: &mut HeaderBag,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Result<()>> {
    let key = arguments.text(0);
    Some(match name {
        "replace" => bag.replace(arguments.headers(0)),
        "add" => bag.add(arguments.headers(0)),
        "set" => bag.set(
            key.as_bytes(),
            to_header(&arguments.value(1)),
            arguments.flag(2, true),
        ),
        "remove" => {
            bag.remove(&key);
            Ok(())
        }
        "addcachecontroldirective" => bag.add_cache_control_directive(
            &key,
            match arguments.0.get(1) {
                None => Value::Bool(true),
                Some(value) => value.clone(),
            },
        ),
        "removecachecontroldirective" => bag.remove_cache_control_directive(&key),
        _ => return None,
    })
}

/// The values of a header, as an array.
pub(crate) fn header_values(values: &Values) -> Value {
    let values = values
        .iter()
        .map(|value| value.clone().map_or(Value::Null, Value::String));
    Value::Array(PhpArray::list(values))
}

/// `string|string[]|null $values`.
pub(crate) fn to_header(value: &Value) -> HeaderValues {
    match value {
        Value::Array(values) => {
            HeaderValues::Many(values.values().map(Value::to_php_string).collect())
        }
        Value::Null => HeaderValues::One(None),
        value => HeaderValues::One(value.to_php_string()),
    }
}

impl PhpObject for BagObject {
    fn class(&self) -> &str {
        match self.bag {
            Bag::Attributes => PARAMETER_BAG_CLASS,
            Bag::Request | Bag::Query | Bag::Cookies => INPUT_BAG_CLASS,
            Bag::Server => SERVER_BAG_CLASS,
            Bag::Files => FILE_BAG_CLASS,
            Bag::Headers => HEADER_BAG_CLASS,
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let own = if self.bag == Bag::Headers {
            HEADER_METHODS.as_slice()
        } else {
            PARAMETER_METHODS.as_slice()
        };
        let methods = METHODS.iter().chain(own);
        methods.map(|&method| method.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        let arguments = Arguments(arguments);
        if let Some(changed) = self.change(&name, &arguments) {
            let changed = changed.map(|()| Value::Null);
            return Some(changed.map_err(|error| thrown(&error)));
        }
        if self.bag == Bag::Headers {
            if let Some(result) = self.read_header(&name, &arguments) {
                return Some(result.map_err(|error| thrown(&error)));
            }
        } else if let Some(result) = self.read(&name, &arguments) {
            return Some(result.map_err(|error| thrown(&error)));
        }
        Some(Ok(match name.as_str() {
            "all" => Value::Array(self.all()),
            "keys" => {
                let all = self.all();
                let keys = all.keys().map(|key| Value::String(key_string(key)));
                Value::Array(PhpArray::list(keys))
            }
            "count" => Value::Int(i64::try_from(self.all().len()).unwrap_or(i64::MAX)),
            "getiterator" => Value::new_object(ArrayIterator::new(self.all())),
            _ => return None,
        }))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class())
            || self.bag != Bag::Headers && class.eq_ignore_ascii_case(PARAMETER_BAG_CLASS)
            || ["Countable", "IteratorAggregate", "Traversable"]
                .iter()
                .any(|interface| class.eq_ignore_ascii_case(interface))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        (self.bag == Bag::Headers).then(|| {
            self.request
                .with(|request| request.headers().to_php_string())
        })
    }

    fn iterator(&self) -> Option<std::result::Result<Box<dyn PhpIterator>, Thrown>> {
        Some(Ok(Box::new(PairsIterator::new(self.pairs()))))
    }

    fn php_count(&self) -> Option<std::result::Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.all().len()).unwrap_or(i64::MAX)))
    }
}
