//! `TemplateCacheWarmer::warmUp()` (upstream has no test of its own): a
//! recording `Twig\Environment` stand-in shows the cache swap, the
//! `NullCache` and build-dir early returns, and that only Twig's errors
//! are swallowed.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_twig_bundle::cache_warmer::TemplateCacheWarmer;

/// A cache object of `class`.
#[derive(Debug)]
struct Cache(&'static str);

impl PhpObject for Cache {
    fn class(&self) -> &'static str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn cache(class: &'static str) -> Value {
    Value::Object(Arc::new(Cache(class)))
}

/// The `twig` service: records its calls; `load()` throws `throws` for a
/// template named in it.
#[derive(Debug)]
struct Twig {
    cache: Mutex<Value>,
    calls: Mutex<Vec<String>>,
    throws: Vec<(&'static str, &'static str)>,
}

impl PhpObject for Twig {
    fn class(&self) -> &'static str {
        "Twig\\Environment"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or_default();
        let shown = match &argument {
            Value::Object(o) => o.class().to_owned(),
            other => other
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        };
        self.calls.lock().unwrap().push(format!("{name}({shown})"));
        Some(match name {
            "getCache" => Ok(self.cache.lock().unwrap().clone()),
            "setCache" => {
                *self.cache.lock().unwrap() = argument;
                Ok(Value::Null)
            }
            "load" => match self.throws.iter().find(|(template, _)| *template == shown) {
                Some((_, class)) => Err(Thrown::new(*class, "failed", 0)),
                None => Ok(Value::Null),
            },
            _ => return None,
        })
    }
}

fn twig(original: Value, throws: Vec<(&'static str, &'static str)>) -> Arc<Twig> {
    Arc::new(Twig {
        cache: Mutex::new(original),
        calls: Mutex::new(Vec::new()),
        throws,
    })
}

fn warmer(
    twig: &Arc<Twig>,
    templates: &[&str],
    warmup_cache: Option<Value>,
) -> TemplateCacheWarmer {
    let service: Value = Value::Object(twig.clone());
    let locator = ServiceLocator::new(vec![(
        "twig".to_owned(),
        LocatorEntry::new(move |_| Ok(service.clone())),
    )]);
    TemplateCacheWarmer::new(
        Value::new_object(locator),
        Value::Array(PhpArray::list(templates.iter().map(|t| Value::from(*t)))),
        warmup_cache,
    )
}

#[test]
fn it_loads_each_template_and_swallows_only_twig_errors() {
    let twig = twig(
        cache("Twig\\Cache\\FilesystemCache"),
        vec![("broken.html.twig", "Twig\\Error\\SyntaxError")],
    );
    let warmer = warmer(
        &twig,
        &["a.html.twig", "broken.html.twig", "b.html.twig"],
        None,
    );

    assert_eq!(
        Value::Array(php_array![]),
        warmer.warm_up("/cache", None).unwrap()
    );
    assert_eq!(
        vec![
            "getCache()",
            "load(a.html.twig)",
            "load(broken.html.twig)",
            "load(b.html.twig)",
            "setCache(Twig\\Cache\\FilesystemCache)",
        ],
        *twig.calls.lock().unwrap()
    );
    assert!(TemplateCacheWarmer::is_optional());
}

#[test]
fn another_error_propagates_after_the_cache_is_restored() {
    let twig = twig(
        cache("Twig\\Cache\\FilesystemCache"),
        vec![("a.html.twig", "LogicException")],
    );
    let warmer = warmer(
        &twig,
        &["a.html.twig", "b.html.twig"],
        Some(cache("Twig\\Cache\\ReadOnlyFilesystemCache")),
    );

    let error = warmer.warm_up("/cache", Some("/build")).unwrap_err();
    assert_eq!("LogicException", error.class);
    assert_eq!(
        vec![
            "getCache()",
            "setCache(Twig\\Cache\\ReadOnlyFilesystemCache)",
            "load(a.html.twig)",
            "setCache(Twig\\Cache\\FilesystemCache)",
        ],
        *twig.calls.lock().unwrap()
    );
}

#[test]
fn a_null_cache_or_a_warmup_cache_without_build_dir_warms_nothing() {
    let null = twig(cache("Twig\\Cache\\NullCache"), Vec::new());
    warmer(&null, &["a.html.twig"], None)
        .warm_up("/cache", Some("/build"))
        .unwrap();
    assert_eq!(vec!["getCache()"], *null.calls.lock().unwrap());

    let built = twig(cache("Twig\\Cache\\FilesystemCache"), Vec::new());
    warmer(
        &built,
        &["a.html.twig"],
        Some(cache("Twig\\Cache\\FilesystemCache")),
    )
    .warm_up("/cache", None)
    .unwrap();
    assert_eq!(vec!["getCache()"], *built.calls.lock().unwrap());
}
