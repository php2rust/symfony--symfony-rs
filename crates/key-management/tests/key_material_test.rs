//! No tool that prints an object shows a key.
//!
//! Upstream: symfony/key-management Tests/KeyMaterialTest.php

use php_value::serialize::try_serialize;
use php_value::var_dump::var_dump;
use php_value::{Object, Value};
use rstest::rstest;
use symfony_key_management::exception::LOGIC;
use symfony_key_management::key_loader::InMemoryKeyLoader;
use symfony_key_management::{Ciphertext, DataKey, DataKeyHandle};
use symfony_var_dumper::{CliDumper, ClonerInterface as _, DataDumperInterface as _, VarCloner};

use crate::support::assert_throws_message;

const SECRET: &str = "S3CR3T-KEY-MATERIAL-0123456789ab";

fn data_key() -> DataKey {
    DataKey::new(SECRET, Ciphertext::new("wrapped", "kid"))
}

fn object(name: &str) -> Value {
    match name {
        "data key" => Value::new_object(data_key()),
        "data key handle" => Value::new_object(DataKeyHandle::new("ref", &data_key()).unwrap()),
        _ => Value::new_object(InMemoryKeyLoader::new([("app", SECRET)])),
    }
}

fn assert_no_secret(printed: &[u8]) {
    assert_ne!(b"", printed);
    let found = printed
        .windows(SECRET.len())
        .any(|window| window == SECRET.as_bytes());
    assert!(!found, "{}", String::from_utf8_lossy(printed));
}

/// `var_dump()` and Rust's `{:?}`; `print_r()` and `var_export()` print
/// the same properties.
#[rstest]
#[case::data_key("data key")]
#[case::data_key_handle("data key handle")]
#[case::in_memory_key_loader("in-memory key loader")]
fn testNoPrintingToolShowsTheKey(#[case] name: &str) {
    let object = object(name);
    assert_no_secret(&var_dump(std::slice::from_ref(&object)).unwrap());
    assert_no_secret(format!("{object:?}").as_bytes());
    let object: &Object = object.as_object().unwrap();
    assert_no_secret(format!("{:?} {:?}", object.class(), object.properties()).as_bytes());
}

#[rstest]
#[case::data_key("data key")]
#[case::data_key_handle("data key handle")]
#[case::in_memory_key_loader("in-memory key loader")]
fn testTheVarClonerShowsNoKeyEither(#[case] name: &str) {
    let data = VarCloner::default().clone_var(&object(name));
    let dumped = CliDumper::new(None, None, 0).dump(&data, true);
    assert_no_secret(dumped.unwrap().unwrap().as_bytes());
}

#[rstest]
#[case::data_key("data key")]
#[case::data_key_handle("data key handle")]
#[case::in_memory_key_loader("in-memory key loader")]
fn testSerializingIsRefused(#[case] name: &str) {
    let object = object(name);
    let class = object.as_object().unwrap().class().to_owned();
    assert_throws_message(
        LOGIC,
        &format!("An instance of \"{class}\" cannot be serialized"),
        try_serialize(&object),
    );
}
