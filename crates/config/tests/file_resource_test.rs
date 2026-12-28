//! FileResourceTest.php at symfony/config v8.2.2. Names and assertions
//! are PHPUnit's. `sys_get_temp_dir()` is a private temporary directory;
//! `serialize()`/`unserialize()` go through `__serialize()` and
//! `from_serialized()`.
//!
//! Upstream: symfony/config Tests/Resource/FileResourceTest.php

use common::fs::{SourceDateEpoch, TempDir, os, text, time, touch, unlink};
use common::{TestResult, expect_class};
use php2rs_compatibility_tools::value::serialize;
use php2rs_rustfony_config::Class;
use php2rs_rustfony_config::resource::{FileResource, ResourceInterface};
use symfony_finder::fs::realpath;

use crate::common;

struct SetUp {
    _dir: TempDir,
    file: Vec<u8>,
    time: i64,
    resource: FileResource,
}

fn set_up() -> Result<SetUp, php2rs_rustfony_config::Error> {
    let dir = TempDir::new();
    let file = dir.join("/tmp.xml");
    let time = time();
    touch(&file, Some(time));
    let resource = FileResource::new(&file)?;
    Ok(SetUp {
        _dir: dir,
        file,
        time,
        resource,
    })
}

#[test]
fn testGetResource() -> TestResult {
    let t = set_up()?;
    assert_eq!(
        realpath(&t.file),
        Some(t.resource.get_resource().to_vec()),
        "->getResource() returns the path to the resource"
    );
    Ok(())
}

#[test]
fn testGetResourceWithScheme() -> TestResult {
    let t = set_up()?;
    let mut schemed = b"file://".to_vec();
    schemed.extend_from_slice(&t.file);
    let resource = FileResource::new(&schemed)?;
    assert_eq!(
        text(&schemed),
        text(resource.get_resource()),
        "->getResource() returns the path to the schemed resource"
    );
    Ok(())
}

#[test]
fn testToString() -> TestResult {
    let t = set_up()?;
    assert_eq!(realpath(&t.file), Some(t.resource.to_string()));
    Ok(())
}

#[test]
fn testResourceDoesNotExist() {
    let result = FileResource::new(b"/____foo/foobar123456");
    let message = match &result {
        Err(e) => text(e.get_message()),
        Ok(_) => String::new(),
    };
    expect_class(result, Class::InvalidArgument);
    assert!(message.starts_with("The file \"") && message.ends_with("\" does not exist."));
}

#[test]
fn testIsFresh() -> TestResult {
    let _clock = php2rs_compatibility_tools::value::clock::mock(time());
    let t = set_up()?;
    assert!(
        t.resource.is_fresh_at(t.time)?,
        "->isFresh() returns true if the resource has not changed in same second"
    );
    assert!(
        t.resource.is_fresh_at(t.time + 10)?,
        "->isFresh() returns true if the resource has not changed"
    );
    assert!(
        !t.resource.is_fresh_at(t.time - 86400)?,
        "->isFresh() returns false if the resource has been updated"
    );
    Ok(())
}

#[test]
fn testIsFreshForDeletedResources() -> TestResult {
    let t = set_up()?;
    unlink(&t.file);

    assert!(
        !t.resource.is_fresh_at(t.time)?,
        "->isFresh() returns false if the resource does not exist"
    );
    Ok(())
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let t = set_up()?;
    let data = t.resource.serialize()?;
    let _ = serialize::serialize(&php2rs_compatibility_tools::value::Value::Array(
        data.clone(),
    ));
    let _ = FileResource::from_serialized(&data)?;

    assert_eq!(realpath(&t.file), Some(t.resource.get_resource().to_vec()));
    Ok(())
}

trait FreshAt {
    fn is_fresh_at(&self, timestamp: i64) -> Result<bool, php2rs_rustfony_config::Error>;
}

impl<T: ResourceInterface> FreshAt for T {
    fn is_fresh_at(&self, timestamp: i64) -> Result<bool, php2rs_rustfony_config::Error> {
        match self.as_self_checking() {
            Some(r) => r.is_fresh(timestamp),
            None => Ok(false),
        }
    }
}

#[test]
fn testIsFreshWhenModifiedInSameSecondAfterBeingLoaded() -> TestResult {
    let t = set_up()?;
    touch(&t.file, Some(t.time - 10));
    let resource = FileResource::new(&t.file)?;
    let time = t.time + 20;
    touch(&t.file, Some(time));

    assert!(
        !resource.is_fresh_at(time)?,
        "->isFresh() returns false if the resource has been updated in the same second"
    );
    assert!(
        resource.is_fresh_at(time + 1)?,
        "->isFresh() returns true if the resource has not changed since the previous second"
    );
    Ok(())
}

#[test]
fn testIsFreshComparesContentWhenModifiedInSameSecondAsLoaded() -> TestResult {
    let t = set_up()?;
    let time = t.time + 20;
    touch(&t.file, Some(time));
    let resource = FileResource::from_serialized(&FileResource::new(&t.file)?.serialize()?)?;

    assert!(
        resource.is_fresh_at(time)?,
        "->isFresh() returns true if the content has not changed since the resource was loaded"
    );

    std::fs::write(os(&t.file), "changed")?;
    touch(&t.file, Some(time));

    assert!(
        !resource.is_fresh_at(time)?,
        "->isFresh() returns false if the content has changed in the same second"
    );
    Ok(())
}

#[test]
fn testSerializedFormDoesNotDependOnModificationTimeWhenSourceDateEpochIsSet() -> TestResult {
    let t = set_up()?;
    let _epoch = SourceDateEpoch::set();

    touch(&t.file, Some(t.time - 10));
    let serialized = FileResource::new(&t.file)?.serialize()?;
    touch(&t.file, Some(t.time));

    assert_eq!(serialized, FileResource::new(&t.file)?.serialize()?);
    Ok(())
}
