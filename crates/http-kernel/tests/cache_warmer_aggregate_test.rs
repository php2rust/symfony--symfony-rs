//! Port of Symfony\Component\HttpKernel\Tests\CacheWarmer\CacheWarmerAggregateTest.php.
//!
//! PHPUnit's mocks of `CacheWarmerInterface` and `SymfonyStyle` are PHP
//! objects here that answer by method name and count their calls.
//! `testWarmupRecoversFromCorruptedDeprecationLog` runs in a child PHP
//! process upstream only because PHPUnit turns the deprecation collection
//! off; the port collects in debug, so it runs in the test itself.
//!
//! Upstream: symfony/http-kernel Tests/CacheWarmer/CacheWarmerAggregateTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_kernel::cache_warmer::CacheWarmerAggregate;

/// `__DIR__`.
fn dir() -> String {
    format!("{}/tests", env!("CARGO_MANIFEST_DIR").replace('\\', "/"))
}

/// `__FILE__`.
fn file() -> String {
    format!("{}/cache_warmer_aggregate_test.rs", dir())
}

/// `__CLASS__`.
const CLASS: &str = "Symfony\\Component\\HttpKernel\\Tests\\CacheWarmer\\CacheWarmerAggregateTest";

/// A mock object: what each method returns, and the calls it got.
#[derive(Debug, Default)]
struct Mock {
    class: &'static str,
    returns: Vec<(&'static str, Value)>,
    calls: Mutex<Vec<(String, Vec<Value>)>>,
}

impl Mock {
    fn warmer() -> Arc<Self> {
        Arc::new(Self {
            class: "MockObject_CacheWarmerInterface",
            // `warmUp(): array` returns `[]` unless configured.
            returns: vec![("warmUp", Value::Array(PhpArray::new()))],
            ..Self::default()
        })
    }

    fn with(class: &'static str, returns: Vec<(&'static str, Value)>) -> Arc<Self> {
        Arc::new(Self {
            class,
            returns,
            ..Self::default()
        })
    }

    fn calls(&self, method: &str) -> Vec<Vec<Value>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, arguments)| arguments.clone())
            .collect()
    }
}

impl PhpObject for Mock {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((name.to_owned(), arguments.to_vec()));
        let value = self
            .returns
            .iter()
            .find(|(m, _)| *m == name)
            .map_or(Value::Null, |(_, v)| v.clone());
        Some(Ok(value))
    }
}

fn value(mock: &Arc<Mock>) -> Value {
    Value::Object(mock.clone())
}

fn aggregate(warmer: &Arc<Mock>) -> CacheWarmerAggregate {
    CacheWarmerAggregate::new(Value::Array(PhpArray::list([value(warmer)])), false, None)
}

#[test]
fn testInjectWarmersUsingConstructor() {
    let warmer = Mock::warmer();
    let aggregate = aggregate(&warmer);
    aggregate.warm_up(&dir(), None, None).unwrap();

    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupDoesCallWarmupOnOptionalWarmersWhenEnableOptionalWarmersIsEnabled() {
    let warmer = Mock::warmer();

    let aggregate = aggregate(&warmer);
    aggregate.enable_optional_warmers();
    aggregate.warm_up(&dir(), None, None).unwrap();

    assert_eq!(0, warmer.calls("isOptional").len());
    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupDoesNotCallWarmupOnOptionalWarmersWhenEnableOptionalWarmersIsNotEnabled() {
    let warmer = Mock::with(
        "MockObject_CacheWarmerInterface",
        vec![("isOptional", Value::Bool(true))],
    );

    let aggregate = aggregate(&warmer);
    aggregate.warm_up(&dir(), None, None).unwrap();

    assert_eq!(1, warmer.calls("isOptional").len());
    assert_eq!(0, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupReturnsFilesOrClasses() {
    let warmer = Mock::with(
        "MockObject_CacheWarmerInterface",
        vec![(
            "warmUp",
            Value::Array(PhpArray::list([Value::from(CLASS), Value::from(file())])),
        )],
    );

    let aggregate = aggregate(&warmer);
    aggregate.enable_optional_warmers();

    assert_eq!(
        vec![CLASS.to_owned(), file()],
        aggregate.warm_up(&dir(), None, None).unwrap()
    );
    assert_eq!(0, warmer.calls("isOptional").len());
    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupChecksInvalidFiles() {
    let warmer = Mock::with(
        "MockObject_CacheWarmerInterface",
        vec![(
            "warmUp",
            Value::Array(PhpArray::list([Value::from(CLASS), Value::from(dir())])),
        )],
    );

    let aggregate = aggregate(&warmer);
    aggregate.enable_optional_warmers();

    let error = aggregate.warm_up(&dir(), None, None).unwrap_err();
    assert_eq!("LogicException", error.class);
    assert_eq!(0, warmer.calls("isOptional").len());
    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupPassBuildDir() {
    let warmer = Mock::warmer();

    let aggregate = aggregate(&warmer);
    aggregate.enable_optional_warmers();
    aggregate
        .warm_up("cache_dir", Some("build_dir"), None)
        .unwrap();

    assert_eq!(
        vec![vec![Value::from("cache_dir"), Value::from("build_dir")]],
        warmer.calls("warmUp")
    );
}

#[test]
fn testWarmupOnOptionalWarmerPassBuildDir() {
    let warmer = Mock::with(
        "MockObject_CacheWarmerInterface",
        vec![
            ("isOptional", Value::Bool(true)),
            ("warmUp", Value::Array(PhpArray::new())),
        ],
    );

    let aggregate = aggregate(&warmer);
    aggregate.enable_only_optional_warmers();
    aggregate
        .warm_up("cache_dir", Some("build_dir"), None)
        .unwrap();

    assert_eq!(1, warmer.calls("isOptional").len());
    assert_eq!(
        vec![vec![Value::from("cache_dir"), Value::from("build_dir")]],
        warmer.calls("warmUp")
    );
}

#[test]
fn testWarmupWhenDebugDisplaysWarmupDuration() {
    let warmer = Mock::warmer();
    let io = Mock::with(
        "MockObject_SymfonyStyle",
        vec![("isDebug", Value::Bool(true))],
    );

    let aggregate = aggregate(&warmer);
    aggregate.warm_up(&dir(), None, Some(&value(&io))).unwrap();

    assert_eq!(1, io.calls("isDebug").len());
    let info = io.calls("info");
    assert_eq!(1, info.len());
    let message = info[0][0]
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let pattern = regex::Regex::new(r#""(.+)" completed in (.+)ms\."#).unwrap();
    assert!(pattern.is_match(&message), "{message}");
    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupWhenNotDebugDoesntDisplayWarmupDuration() {
    let warmer = Mock::warmer();
    let io = Mock::with(
        "MockObject_SymfonyStyle",
        vec![("isDebug", Value::Bool(false))],
    );

    let aggregate = aggregate(&warmer);
    aggregate.warm_up(&dir(), None, Some(&value(&io))).unwrap();

    assert_eq!(1, io.calls("isDebug").len());
    assert_eq!(0, io.calls("info").len());
    assert_eq!(1, warmer.calls("warmUp").len());
}

#[test]
fn testWarmupRecoversFromCorruptedDeprecationLog() {
    let log_file = std::env::temp_dir().join(format!(
        "sf_deprecations_{}_{}",
        std::process::id(),
        line!()
    ));
    std::fs::write(&log_file, "a:0:{}stale-bytes-from-a-torn-write").unwrap();
    let path = log_file.to_string_lossy().replace('\\', "/");

    let result = CacheWarmerAggregate::new(Value::Array(PhpArray::new()), true, Some(path))
        .warm_up(&std::env::temp_dir().to_string_lossy(), None, None);

    let contents = std::fs::read(&log_file).unwrap();
    let _ = std::fs::remove_file(&log_file);
    assert_eq!(Ok(Vec::new()), result.map_err(|e| e.message));
    assert_eq!(
        Some(Value::Array(PhpArray::new())),
        unserialize(&contents, &Classes::default(), &Registry::empty())
    );
}

/// The log's object is read as `__PHP_Incomplete_Class`, which is written
/// back with its own class name.
#[test]
fn testWarmupReadsTheDeprecationLogWithoutInstantiatingObjects() {
    let log_file = std::env::temp_dir().join(format!(
        "sf_deprecations_{}_{}",
        std::process::id(),
        line!()
    ));
    std::fs::write(&log_file, "a:1:{i:1;O:18:\"DeprecationPayload\":0:{}}").unwrap();
    let path = log_file.to_string_lossy().replace('\\', "/");

    let result = CacheWarmerAggregate::new(Value::Array(PhpArray::new()), true, Some(path))
        .warm_up(&std::env::temp_dir().to_string_lossy(), None, None);

    let contents = std::fs::read_to_string(&log_file).unwrap();
    let _ = std::fs::remove_file(&log_file);
    assert_eq!(Ok(Vec::new()), result.map_err(|e| e.message));
    assert_eq!("a:1:{i:0;O:18:\"DeprecationPayload\":0:{}}", contents);
}
