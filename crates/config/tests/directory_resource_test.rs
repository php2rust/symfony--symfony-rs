//! DirectoryResourceTest.php at symfony/config v8.2.2. Names and
//! assertions are PHPUnit's. `sys_get_temp_dir()` is a private temporary
//! directory; `usleep(1500000)` is a sleep of 1.5 s.
//!
//! Upstream: symfony/config Tests/Resource/DirectoryResourceTest.php

use common::fs::{
    SourceDateEpoch, TempDir, mkdir, os, remove_directory, text, time, touch, unlink,
};
use common::{TestResult, expect_class};
use php2rs_rustfony_config::Class;
use php2rs_rustfony_config::resource::{
    DirectoryResource, ResourceInterface, SelfCheckingResourceInterface,
};
use symfony_finder::fs::realpath;

use crate::common;

struct SetUp {
    _dir: TempDir,
    directory: Vec<u8>,
}

impl SetUp {
    fn join(&self, suffix: &str) -> Vec<u8> {
        let mut p = self.directory.clone();
        p.extend_from_slice(suffix.as_bytes());
        p
    }
}

fn set_up() -> SetUp {
    let dir = TempDir::new();
    let directory = dir.join("/symfonyDirectoryIterator");
    mkdir(&directory);
    let t = SetUp {
        _dir: dir,
        directory,
    };
    touch(&t.join("/tmp.xml"), None);
    t
}

#[test]
fn testGetResource() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    assert_eq!(
        realpath(&t.directory),
        Some(resource.get_resource().to_vec()),
        "->getResource() returns the path to the resource"
    );
    Ok(())
}

#[test]
fn testGetPattern() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, Some(b"bar"))?;
    assert_eq!(Some(&b"bar"[..]), resource.get_pattern());
    Ok(())
}

#[test]
fn testResourceDoesNotExist() {
    let result = DirectoryResource::new(b"/____foo/foobar123456", None);
    let message = match &result {
        Err(e) => text(e.get_message()),
        Ok(_) => String::new(),
    };
    expect_class(result, Class::InvalidArgument);
    assert!(message.starts_with("The directory \"") && message.ends_with("\" does not exist."));
}

#[test]
fn testIsFresh() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    assert!(
        resource.is_fresh(time() + 10)?,
        "->isFresh() returns true if the resource has not changed"
    );
    assert!(
        !resource.is_fresh(time() - 86400)?,
        "->isFresh() returns false if the resource has been updated"
    );
    Ok(())
}

#[test]
fn testIsFreshForDeletedResources() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    remove_directory(&t.directory);

    assert!(
        !resource.is_fresh(time())?,
        "->isFresh() returns false if the resource does not exist"
    );
    Ok(())
}

#[test]
fn testIsFreshUpdateFile() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    touch(&t.join("/tmp.xml"), Some(time() + 20));
    assert!(
        !resource.is_fresh(time() + 10)?,
        "->isFresh() returns false if an existing file is modified"
    );
    Ok(())
}

#[test]
fn testIsFreshNewFile() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    touch(&t.join("/new.xml"), Some(time() + 20));
    assert!(
        !resource.is_fresh(time() + 10)?,
        "->isFresh() returns false if a new file is added"
    );
    Ok(())
}

#[test]
fn testIsFreshNewFileWithDifferentPattern() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, Some(b"/.xml$/"))?;
    touch(&t.join("/new.yaml"), Some(time() + 20));
    assert!(
        resource.is_fresh(time() + 10)?,
        "->isFresh() returns true if a new file with a non-matching pattern is added"
    );
    Ok(())
}

#[test]
fn testIsFreshDeleteFile() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    let time = time();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    unlink(&t.join("/tmp.xml"));
    assert!(
        !resource.is_fresh(time)?,
        "->isFresh() returns false if an existing file is removed"
    );
    Ok(())
}

#[test]
fn testIsFreshDeleteDirectory() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    remove_directory(&t.directory);
    assert!(
        !resource.is_fresh(time())?,
        "->isFresh() returns false if the whole resource is removed"
    );
    Ok(())
}

#[test]
fn testIsFreshCreateFileInSubdirectory() -> TestResult {
    let t = set_up();
    let subdirectory = t.join("/subdirectory");
    mkdir(&subdirectory);

    let resource = DirectoryResource::new(&t.directory, None)?;
    assert!(
        resource.is_fresh(time() + 10)?,
        "->isFresh() returns true if an unmodified subdirectory exists"
    );

    let mut file = subdirectory;
    file.extend_from_slice(b"/newfile.xml");
    touch(&file, Some(time() + 20));
    assert!(
        !resource.is_fresh(time() + 10)?,
        "->isFresh() returns false if a new file in a subdirectory is added"
    );
    Ok(())
}

#[test]
fn testIsFreshModifySubdirectory() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;

    let subdirectory = t.join("/subdirectory");
    mkdir(&subdirectory);
    touch(&subdirectory, Some(time() + 20));

    assert!(
        !resource.is_fresh(time() + 10)?,
        "->isFresh() returns false if a subdirectory is modified (e.g. a file gets deleted)"
    );
    Ok(())
}

#[test]
fn testFilterRegexListNoMatch() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, Some(br"/\.(foo|xml)$/"))?;

    touch(&t.join("/new.bar"), Some(time() + 20));
    assert!(
        resource.is_fresh(time() + 10)?,
        "->isFresh() returns true if a new file not matching the filter regex is created"
    );
    Ok(())
}

#[test]
fn testFilterRegexListMatch() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, Some(br"/\.(foo|xml)$/"))?;

    touch(&t.join("/new.xml"), Some(time() + 20));
    assert!(
        !resource.is_fresh(time() + 10)?,
        "->isFresh() returns false if an new file matching the filter regex is created "
    );
    Ok(())
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, Some(br"/\.(foo|xml)$/"))?;

    let _ = DirectoryResource::from_serialized(&resource.serialize()?)?;

    assert_eq!(
        realpath(&t.directory),
        Some(resource.get_resource().to_vec())
    );
    assert_eq!(Some(&br"/\.(foo|xml)$/"[..]), resource.get_pattern());
    Ok(())
}

#[test]
fn testResourcesWithDifferentPatternsAreDifferent() -> TestResult {
    let t = set_up();
    let resource_a = DirectoryResource::new(&t.directory, Some(b"/.xml$/"))?;
    let resource_b = DirectoryResource::new(&t.directory, Some(b"/.yaml$/"))?;

    // array_unique() compares the string forms.
    assert_ne!(resource_a.to_string(), resource_b.to_string());
    Ok(())
}

#[test]
fn testIsFreshIgnoresTheParentDirectory() -> TestResult {
    let t = set_up();
    let subdirectory = t.join("/subdirectory");
    mkdir(&subdirectory);
    touch(&t.join("/subdirectory/file.xml"), None);
    touch(&t.directory, Some(time() + 20));

    let resource = DirectoryResource::new(&subdirectory, None)?;
    assert!(
        resource.is_fresh(time() + 10)?,
        "->isFresh() returns true if only the parent directory is modified"
    );
    Ok(())
}

// chmod() cannot make a directory unreadable on Windows.
#[cfg(unix)]
#[test]
fn testIsFreshWithUnreadableSubdirectory() -> TestResult {
    use std::fs::{Permissions, read_dir, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let t = set_up();
    let subdirectory = t.join("/subdirectory");
    mkdir(&subdirectory);
    let resource = DirectoryResource::new(&t.directory, None)?;
    let path = os(&subdirectory);
    set_permissions(&path, Permissions::from_mode(0o0))?;

    // This process can read directories without the read permission.
    let skip = read_dir(&path).is_ok();
    let fresh = resource.is_fresh(time() + 10);
    touch(&subdirectory, Some(time() + 20));
    let stale = resource.is_fresh(time() + 10);
    set_permissions(&path, Permissions::from_mode(0o755))?;

    if !skip {
        assert!(fresh?);
        assert!(!stale?);
    }
    Ok(())
}

/// `unserialize(serialize(new DirectoryResource($directory)))`.
fn unserialized_resource(
    directory: &[u8],
) -> Result<DirectoryResource, php2rs_rustfony_config::Error> {
    DirectoryResource::from_serialized(&DirectoryResource::new(directory, None)?.serialize()?)
}

#[test]
fn testIsFreshUpdateFileInSameSecond() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    std::fs::write(os(&t.join("/tmp.xml")), "changed")?;
    let time = time() + 20;
    touch(&t.join("/tmp.xml"), Some(time));
    assert!(
        !resource.is_fresh(time)?,
        "->isFresh() returns false if an existing file is modified in the same second"
    );
    assert!(
        resource.is_fresh(time + 1)?,
        "->isFresh() returns true if no file is modified since the previous second"
    );
    Ok(())
}

#[test]
fn testIsFreshModifyDirectoryInSameSecond() -> TestResult {
    let t = set_up();
    let resource = DirectoryResource::new(&t.directory, None)?;
    touch(&t.join("/new.xml"), None);
    let time = time() + 20;
    touch(&t.directory, Some(time));
    assert!(
        !resource.is_fresh(time)?,
        "->isFresh() returns false if the directory is modified in the same second"
    );
    assert!(
        resource.is_fresh(time + 1)?,
        "->isFresh() returns true if the directory is not modified since the previous second"
    );
    Ok(())
}

#[test]
fn testIsFreshComparesContentWhenModifiedInSameSecondAsLoaded() -> TestResult {
    let t = set_up();
    let file = t.join("/tmp.xml");
    std::fs::write(os(&file), "v1")?;
    let time = time() + 20;
    touch(&file, Some(time));
    let resource = unserialized_resource(&t.directory)?;

    assert!(
        resource.is_fresh(time)?,
        "->isFresh() returns true if no file has changed since the resource was loaded"
    );

    std::fs::write(os(&file), "v2")?;
    touch(&file, Some(time));

    assert!(
        !resource.is_fresh(time)?,
        "->isFresh() returns false if a file has changed in the same second"
    );
    Ok(())
}

#[test]
fn testIsFreshComparesEntriesWhenModifiedInSameSecondAsLoaded() -> TestResult {
    let t = set_up();
    touch(&t.join("/new.xml"), None);
    let time = time() + 20;
    touch(&t.directory, Some(time));
    let resource = unserialized_resource(&t.directory)?;

    assert!(
        resource.is_fresh(time)?,
        "->isFresh() returns true if no entry has been added or removed since the resource was loaded"
    );

    unlink(&t.join("/new.xml"));
    touch(&t.directory, Some(time));

    assert!(
        !resource.is_fresh(time)?,
        "->isFresh() returns false if an entry has been removed in the same second"
    );
    Ok(())
}

#[test]
fn testSerializedFormDoesNotDependOnModificationTimeWhenSourceDateEpochIsSet() -> TestResult {
    let t = set_up();
    let _epoch = SourceDateEpoch::set();

    let serialized = DirectoryResource::new(&t.directory, None)?.serialize()?;
    touch(&t.join("/tmp.xml"), Some(time() - 10));

    assert_eq!(
        serialized,
        DirectoryResource::new(&t.directory, None)?.serialize()?
    );
    Ok(())
}

// chmod() cannot make a directory unreadable on Windows.
#[cfg(unix)]
#[test]
fn testUnreadableSubdirectoryDoesNotPreventLoading() -> TestResult {
    use std::fs::{Permissions, read_dir, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let t = set_up();
    let subdirectory = t.join("/subdirectory");
    mkdir(&subdirectory);
    let path = os(&subdirectory);
    set_permissions(&path, Permissions::from_mode(0o0))?;

    // This process can read directories without the read permission.
    let skip = read_dir(&path).is_ok();
    let resource = DirectoryResource::new(&t.directory, None);
    set_permissions(&path, Permissions::from_mode(0o755))?;

    if !skip {
        assert_eq!(
            realpath(&t.directory),
            Some(resource?.get_resource().to_vec())
        );
    }
    Ok(())
}
