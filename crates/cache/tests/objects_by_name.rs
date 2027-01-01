//! The cache pools and their items as the code of an application uses them,
//! called by name on PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_cache::adapter::{AdapterInterface, AdapterObject, SharedAdapter};
use php2rs_rustfony_cache::array_adapter::ArrayAdapterObject;
use php2rs_rustfony_cache::chain_adapter::ChainAdapterObject;
use php2rs_rustfony_cache::filesystem_adapter::FilesystemAdapterObject;
use php2rs_rustfony_cache::filesystem_tag_aware_adapter::FilesystemTagAwareAdapterObject;
use php2rs_rustfony_cache::null_adapter::NullAdapterObject;
use php2rs_rustfony_cache::php_array_adapter::PhpArrayAdapterObject;
use php2rs_rustfony_cache::tag_aware_adapter::TagAwareAdapterObject;
use php2rs_rustfony_cache::{
    ArrayAdapter, ChainAdapter, FilesystemAdapter, FilesystemTagAwareAdapter, PhpArrayAdapter,
    ProxyAdapter, TagAwareAdapter, TraceableAdapter,
};
use rstest::rstest;
use tempfile::TempDir;

use crate::filesystem_tag_aware_adapter_test::can_symlink;

type Case = Result<Value, Thrown>;

static RECORDED: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap());

fn recorded(name: &str) -> Outcome {
    let mut cases = RECORDED.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

fn array() -> Arc<dyn AdapterInterface> {
    Arc::new(ArrayAdapter::new())
}

/// The pool `name` of the recorder, with its files in `folder`.
fn pool(name: &str, folder: &TempDir) -> Value {
    let directory = folder.path().to_str().unwrap().as_bytes();
    match name {
        "array" => Value::new_object(ArrayAdapterObject(ArrayAdapter::new())),
        "filesystem" => Value::new_object(FilesystemAdapterObject(Arc::new(
            FilesystemAdapter::create(b"a", 0, Some(directory), None).unwrap(),
        ))),
        "filesystem_tags" => Value::new_object(FilesystemTagAwareAdapterObject(Arc::new(
            FilesystemTagAwareAdapter::create(b"a", 0, Some(directory), None).unwrap(),
        ))),
        "tags" => Value::new_object(TagAwareAdapterObject {
            adapter: Arc::new(TagAwareAdapter::new(array(), None, None)),
            pool: Value::Null,
            tags: Value::Null,
        }),
        "null" => Value::new_object(NullAdapterObject),
        "proxy" => Value::new_object(AdapterObject::new(Arc::new(
            ProxyAdapter::new(array(), b"", 0).unwrap(),
        ))),
        "chain" => Value::new_object(ChainAdapterObject(Arc::new(
            ChainAdapter::new(vec![array(), array()], 0).unwrap(),
        ))),
        "php_array" => Value::new_object(PhpArrayAdapterObject(Arc::new(PhpArrayAdapter::new(
            folder.path().join("none.php").to_str().unwrap(),
            SharedAdapter(array()),
        )))),
        "traceable" => Value::new_object(AdapterObject::new(Arc::new(TraceableAdapter::new(
            array(),
            None,
        )))),
        other => panic!("no pool {other}"),
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| panic!("{} has no method {method}", object.class()))
}

fn constant(value: impl Into<Value>) -> Value {
    let value = value.into();
    Closure::object(move |_| value.clone())
}

/// A callback that calls `$method($argument)` on its item and counts in
/// `$count`.
fn counting(count: &Arc<AtomicI64>, method: &'static str, argument: Value) -> Value {
    let count = Arc::clone(count);
    Closure::throwing_object(move |arguments| {
        call(&arguments[0], method, std::slice::from_ref(&argument))?;
        Ok(Value::Int(count.fetch_add(1, Ordering::Relaxed) + 1))
    })
}

fn get_and_delete(pool: &Value) -> Case {
    let count = AtomicI64::new(0);
    let callback = Closure::throwing_object(move |arguments| {
        let item = &arguments[0];
        Ok(php_array![
            count.fetch_add(1, Ordering::Relaxed) + 1,
            call(item, "getKey", &[])?,
            call(item, "isHit", &[])?,
            arguments[1].clone()
        ]
        .into())
    });
    let get = [Value::from("a"), callback];
    let get_with = |beta: f64| [get[0].clone(), get[1].clone(), Value::Float(beta)];
    Ok(php_array![
        call(pool, "get", &get)?,
        call(pool, "get", &get)?,
        call(pool, "hasItem", &["a".into()])?,
        call(pool, "delete", &["a".into()])?,
        call(pool, "get", &get)?,
        call(pool, "delete", &["none".into()])?,
        call(pool, "get", &get_with(f64::INFINITY))?,
        call(pool, "get", &get_with(0.0))?
    ]
    .into())
}

fn is_same(a: &Value, b: &Value) -> bool {
    Arc::ptr_eq(a.as_object().unwrap(), b.as_object().unwrap())
}

fn items(pool: &Value) -> Case {
    let item = call(pool, "getItem", &["a".into()])?;
    let mut seen = vec![
        call(&item, "getKey", &[])?,
        call(&item, "isHit", &[])?,
        call(&item, "get", &[])?,
        call(&item, "getMetadata", &[])?,
    ];
    let returned = call(&item, "set", &[php_array!["x" => 1].into()])?;
    seen.push(is_same(&returned, &item).into());
    let returned = call(&item, "expiresAfter", &[60.into()])?;
    seen.push(is_same(&returned, &item).into());
    seen.push(call(&item, "get", &[])?);
    seen.push(call(pool, "save", &[item])?);
    let later = call(
        &call(pool, "getItem", &["b".into()])?,
        "set",
        &["later".into()],
    )?;
    seen.push(call(pool, "saveDeferred", &[later])?);
    seen.push(call(pool, "commit", &[])?);
    let found = call(pool, "getItems", &[php_array!["a", "b", "c"].into()])?;
    for (key, item) in found.as_object().unwrap().traverse().unwrap()? {
        seen.push(
            php_array![
                key,
                call(&item, "getKey", &[])?,
                call(&item, "isHit", &[])?,
                call(&item, "get", &[])?
            ]
            .into(),
        );
    }
    seen.push(call(pool, "deleteItem", &["a".into()])?);
    let item = call(pool, "getItem", &["a".into()])?;
    seen.push(call(&item, "isHit", &[])?);
    let mut list = PhpArray::new();
    for value in seen {
        list.push(value).unwrap();
    }
    Ok(list.into())
}

fn an_item_that_expires(pool: &Value) -> Case {
    let date = DateTimeImmutable::new("2100-01-01 00:00:00 UTC", None).unwrap();
    let count = Arc::default();
    let ended = [
        Value::from("a"),
        counting(&count, "expiresAfter", (-10).into()),
    ];
    let later = [
        Value::from("b"),
        counting(&count, "expiresAt", Value::new_object(date)),
    ];
    Ok(php_array![
        call(pool, "get", &ended)?,
        call(pool, "get", &ended)?,
        call(pool, "get", &later)?,
        call(pool, "get", &later)?
    ]
    .into())
}

fn a_callback_that_throws(pool: &Value) -> Case {
    let callback = Closure::throwing_object(|_| {
        Err(Thrown::new("DomainException", "The value is refused.", 7))
    });
    let result = call(pool, "get", &["a".into(), callback]);
    assert_eq!(result.as_ref().unwrap_err().code, 7);
    result
}

fn a_tag(pool: &Value) -> Case {
    let callback = Closure::throwing_object(|arguments| {
        call(&arguments[0], "tag", &[php_array!["x", "y"].into()])?;
        Ok("tagged".into())
    });
    call(pool, "get", &["a".into(), callback])
}

fn a_sub_namespace(pool: &Value) -> Case {
    let sub = call(pool, "withSubNamespace", &["sub".into()])?;
    Ok(php_array![
        call(&sub, "get", &["a".into(), constant(1)])?,
        call(&sub, "hasItem", &["a".into()])?,
        call(pool, "hasItem", &["a".into()])?
    ]
    .into())
}

fn invalidate_tags(pool: &Value) -> Case {
    let get = [
        Value::from("a"),
        counting(&Arc::default(), "tag", "x".into()),
    ];
    Ok(php_array![
        call(pool, "get", &get)?,
        call(pool, "get", &get)?,
        call(pool, "invalidateTags", &[php_array!["y"].into()])?,
        call(pool, "get", &get)?,
        call(pool, "invalidateTags", &[php_array!["x"].into()])?,
        call(pool, "get", &get)?
    ]
    .into())
}

fn run(calls: &str, pool: &Value) -> Case {
    match calls {
        "get_and_delete" => get_and_delete(pool),
        "items" => items(pool),
        "an_item_that_expires" => an_item_that_expires(pool),
        "a_callback_that_throws" => a_callback_that_throws(pool),
        "a_negative_beta" => call(pool, "get", &["a".into(), constant(1), (-1.0).into()]),
        "an_invalid_key" => call(pool, "get", &["a{b}".into(), constant(1)]),
        "an_invalid_key_to_delete" => call(pool, "delete", &["a{b}".into()]),
        "a_wrong_lifetime" => call(
            &call(pool, "getItem", &["a".into()])?,
            "expiresAfter",
            &["soon".into()],
        ),
        "a_tag" => a_tag(pool),
        "a_sub_namespace" => a_sub_namespace(pool),
        "invalidate_tags" => invalidate_tags(pool),
        other => panic!("no calls {other}"),
    }
}

fn check(name: &str, calls: &str) {
    let folder = tempfile::tempdir().unwrap();
    let actual = match run(calls, &pool(name, &folder)) {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(&format!("{name}.{calls}")));
}

#[rstest]
fn a_pool_does_what_php_does(
    #[values(
        "array",
        "filesystem",
        "filesystem_tags",
        "tags",
        "null",
        "proxy",
        "chain",
        "php_array",
        "traceable"
    )]
    name: &str,
    #[values(
        "get_and_delete",
        "items",
        "an_item_that_expires",
        "a_callback_that_throws",
        "a_negative_beta",
        "an_invalid_key",
        "an_invalid_key_to_delete",
        "a_wrong_lifetime",
        "a_tag"
    )]
    calls: &str,
) {
    check(name, calls);
}

#[rstest]
fn a_sub_namespace_does_what_php_does(
    #[values(
        "array",
        "filesystem",
        "filesystem_tags",
        "tags",
        "null",
        "proxy",
        "chain",
        "traceable"
    )]
    name: &str,
) {
    check(name, "a_sub_namespace");
}

#[rstest]
fn tags_do_what_php_does(#[values("filesystem_tags", "tags")] name: &str) {
    // the adapter links each tag to its items, which Windows can refuse
    if name == "filesystem_tags" && !can_symlink() {
        return;
    }
    check(name, "invalidate_tags");
}

#[test]
fn a_callback_must_be_callable() {
    let pool = Value::new_object(ArrayAdapterObject(ArrayAdapter::new()));
    let thrown = call(&pool, "get", &["a".into(), "text".into()]).unwrap_err();
    assert_eq!(thrown.class, "TypeError");
}
