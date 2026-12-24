//! A `LazyString` as a PHP object value: `instanceof` `\Stringable` and
//! `\JsonSerializable`, `(string)` and `__toString()` run the callback
//! once, and what the callback throws comes back as a PHP exception.
//!
//! Upstream: none

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_rustfony_string::lazy_string::{Callable, LazyString, Returned, Thrown};

#[test]
fn a_lazy_string_object_casts_once() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let lazy = LazyString::from_callable(
        Callable::new("callback", move |_: &[Value]| {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Returned::from("value"))
        }),
        Vec::new(),
    );
    let object: &dyn PhpObject = &lazy;

    assert!(object.instance_of("Stringable"));
    assert!(object.instance_of("\\JsonSerializable"));
    assert!(object.is_stringable());
    assert_eq!(object.to_php_string().unwrap().to_string_lossy(), "value");
    assert_eq!(
        object.call_method("__toString", &[]).unwrap().unwrap(),
        Value::from("value")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_lazy_string_object_throws_what_the_callback_throws() {
    let lazy = LazyString::from_callable(
        Callable::new("callback", |_: &[Value]| {
            Err(Thrown::TypeError("bad".to_owned()))
        }),
        Vec::new(),
    );

    let thrown = lazy.call_method("__toString", &[]).unwrap().unwrap_err();

    assert_eq!(thrown.class, "TypeError");
    assert_eq!(thrown.message.to_string_lossy(), "bad");
}
