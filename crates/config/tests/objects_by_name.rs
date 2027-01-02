//! Caches and resources called by name on PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

#![expect(clippy::unwrap_used, reason = "the helpers of the tests")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_config::ConfigCacheObject;
use php2rs_rustfony_config::config_cache_object::CONFIG_CACHE_INTERFACE;
use php2rs_rustfony_config::resource::{ResourceObject, SELF_CHECKING_RESOURCE_INTERFACE};
use rstest::rstest;

const CONTENT: &str = "<content>";

type Case = Result<Value, Thrown>;

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

fn list<const N: usize>(values: [Case; N]) -> Case {
    let values: Result<Vec<Value>, Thrown> = values.into_iter().collect();
    Ok(PhpArray::list(values?).into())
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    outcome(&cases.find(|case| case["name"] == name).unwrap()["outcome"]).unwrap()
}

/// A file of this test that does not exist yet.
fn new_file(name: &str) -> PathBuf {
    let name = format!("objects_by_name_{}_{name}", std::process::id());
    let path = std::env::temp_dir().join(name);
    for suffix in ["", ".meta", ".meta.json"] {
        let _ = fs::remove_file(format!("{}{suffix}", path.display()));
    }
    path
}

/// A file with a text, changed 100 seconds ago.
fn old_file(name: &str) -> PathBuf {
    let path = new_file(name);
    fs::write(&path, "text").unwrap();
    change(&path, SystemTime::now() - Duration::from_secs(100));
    path
}

fn change(path: &PathBuf, time: SystemTime) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

fn text(path: &Path) -> Value {
    path.to_str().unwrap().into()
}

fn a_cache_with_a_resource() -> Case {
    let resource = old_file("with_a_resource.txt");
    let path = new_file("with_a_resource.cache");
    let cache = ConfigCacheObject::construct(&[text(&path), true.into()]);
    let resources = PhpArray::list([ResourceObject::file(&text(&resource))?]);
    let is_path = call(&cache, "getPath", &[])? == text(&path);
    let before = call(&cache, "isFresh", &[]);
    let written = call(&cache, "write", &[CONTENT.into(), resources.into()]);
    let after = call(&cache, "isFresh", &[]);
    let content = fs::read_to_string(&path).unwrap();
    change(&resource, SystemTime::now() + Duration::from_secs(100));
    let object = cache.as_object().unwrap();
    list([
        Ok(is_path.into()),
        before,
        written,
        after,
        Ok(content.as_str().into()),
        call(&cache, "isFresh", &[]),
        Ok(object.instance_of(CONFIG_CACHE_INTERFACE).into()),
    ])
}

fn a_cache_without_debug() -> Case {
    let path = new_file("without_debug.cache");
    let cache = ConfigCacheObject::construct(&[text(&path), false.into()]);
    list([
        call(&cache, "isFresh", &[]),
        call(&cache, "write", &[CONTENT.into()]),
        call(&cache, "isFresh", &[]),
        Ok(path.with_extension("cache.meta").exists().into()),
    ])
}

fn a_file_resource() -> Case {
    ResourceObject::declare();
    let path = old_file("resource.txt");
    let resource = ResourceObject::file(&text(&path))?;
    let (classes, constants) = (Classes::new(), Registry::default());
    let restored = Unserializer::new(&classes, &constants)
        .allow_all()
        .unserialize(serialize(&resource).as_bytes())
        .unwrap()
        .unwrap();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap();
    let now = i64::try_from(now.as_secs()).unwrap();
    let real_path = text(&fs::canonicalize(&path).unwrap());
    let is_path = call(&resource, "__toString", &[])? == real_path;
    let is_same = call(&resource, "getResource", &[])? == call(&restored, "getResource", &[])?;
    let object = resource.as_object().unwrap();
    list([
        Ok(object.class().into()),
        Ok(is_path.into()),
        Ok(is_same.into()),
        Ok(restored.as_object().unwrap().class().into()),
        call(&resource, "isFresh", &[now.into()]),
        call(&resource, "isFresh", &[0.into()]),
        Ok(object.instance_of(SELF_CHECKING_RESOURCE_INTERFACE).into()),
    ])
}

#[rstest]
#[case::a_cache_with_a_resource("a_cache_with_a_resource", a_cache_with_a_resource())]
#[case::a_cache_without_debug("a_cache_without_debug", a_cache_without_debug())]
#[case::a_file_resource("a_file_resource", a_file_resource())]
#[case::a_file_that_is_not_there(
    "a_file_that_is_not_there",
    ResourceObject::file(&"/objects_by_name/not_there".into())
)]
fn a_cache_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}
