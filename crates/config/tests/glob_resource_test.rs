//! GlobResourceTest.php at symfony/config v8.2.3. Names, `TestWith`
//! cases and assertions are PHPUnit's. Upstream's Tests/Fixtures (which
//! its tests write into) is a private copy per test;
//! `iterator_to_array($resource)` is `get_iterator()`, whose paths are
//! the array's keys. Setting `$globBrace` by reflection is
//! `set_glob_brace()`. testPhar is `n/a` (no phar reader).
//!
//! Upstream: symfony/config Tests/Resource/GlobResourceTest.php

use std::fs::create_dir_all;

use common::TestResult;
use common::fs::{
    SourceDateEpoch, TempDir, mkdir, os, remove_directory, rmdir, text, time, touch, unlink,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_config::resource::glob_resource::CLASS;
use php2rs_rustfony_config::resource::{
    GlobResource, ResourceInterface, SelfCheckingResourceInterface,
};

use crate::common;

fn texts(paths: &[Vec<u8>]) -> Vec<String> {
    paths.iter().map(|p| text(p)).collect()
}

fn excluded(path: &[u8]) -> PhpArray {
    let mut a = PhpArray::new();
    a.insert(Key::from_bytes(path), Value::Bool(true));
    a
}

#[test]
fn testIterator() -> TestResult {
    for pattern in ["/Resource", "/**/Resource", "/**/Resource/"] {
        let fixtures = TempDir::fixtures();
        let dir = fixtures.path();
        let resource = GlobResource::new(&dir, pattern.as_bytes(), true, false, PhpArray::new())?;

        let paths = resource.get_iterator()?;

        let file = fixtures.join("/Resource/ConditionalClass.php");
        assert_eq!(vec![text(&file)], texts(&paths), "pattern {pattern}");
        assert_eq!(text(&dir), text(resource.get_prefix()));
    }
    Ok(())
}

#[test]
fn testIteratorForExclusionDoesntIterateThroughSubfolders() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/Exclude", true, true, PhpArray::new())?;

    let paths = resource.get_iterator()?;

    let file = fixtures.join("/Exclude");
    assert!(paths.contains(&file));
    assert_eq!(1, paths.len());
    Ok(())
}

#[test]
fn testIteratorSkipsFoldersForGivenExcludedPrefixes() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(
        &dir,
        b"/*Exclude*",
        true,
        false,
        excluded(&fixtures.join("/Exclude")),
    )?;

    let paths = resource.get_iterator()?;

    assert!(!paths.contains(&fixtures.join("/Exclude/AnExcludedFile.txt")));
    assert!(!paths.contains(&fixtures.join("/Exclude/ExcludeToo/AnotheExcludedFile.txt")));
    Ok(())
}

#[test]
fn testIteratorSkipsSubfoldersForGivenExcludedPrefixes() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(
        &dir,
        b"/*Exclude/*",
        true,
        false,
        excluded(&fixtures.join("/Exclude")),
    )?;

    let paths = resource.get_iterator()?;

    assert!(!paths.contains(&fixtures.join("/Exclude/AnExcludedFile.txt")));
    assert!(!paths.contains(&fixtures.join("/Exclude/ExcludeToo/AnotheExcludedFile.txt")));
    Ok(())
}

#[test]
fn testIteratorSkipsFoldersWithForwardSlashForGivenExcludedPrefixes() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(
        &dir,
        b"/*Exclude*",
        true,
        false,
        excluded(&fixtures.join("/Exclude")),
    )?;

    let paths = resource.get_iterator()?;

    assert!(!paths.contains(&fixtures.join("/Exclude/AnExcludedFile.txt")));
    assert!(!paths.contains(&fixtures.join("/Exclude/ExcludeToo/AnotheExcludedFile.txt")));
    Ok(())
}

#[test]
fn testIsFreshNonRecursiveDetectsNewFile() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/*", false, false, PhpArray::new())?;

    assert!(resource.is_fresh(0)?);

    mkdir(&fixtures.join("/TmpGlob"));
    assert!(resource.is_fresh(0)?);

    rmdir(&fixtures.join("/TmpGlob"));
    assert!(resource.is_fresh(0)?);

    touch(&fixtures.join("/TmpGlob"), None);
    assert!(!resource.is_fresh(0)?);

    unlink(&fixtures.join("/TmpGlob"));
    assert!(resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshNonRecursiveDetectsRemovedFile() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/*", false, false, PhpArray::new())?;

    touch(&fixtures.join("/TmpGlob"), None);
    touch(&fixtures.join("/.TmpGlob"), None);
    assert!(resource.is_fresh(0)?);

    unlink(&fixtures.join("/.TmpGlob"));
    assert!(resource.is_fresh(0)?);

    unlink(&fixtures.join("/TmpGlob"));
    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshRecursiveDetectsRemovedFile() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/*", true, false, PhpArray::new())?;

    touch(&fixtures.join("/Resource/TmpGlob"), None);
    assert!(resource.is_fresh(0)?);

    unlink(&fixtures.join("/Resource/TmpGlob"));
    assert!(!resource.is_fresh(0)?);

    touch(&fixtures.join("/Resource/TmpGlob"), None);
    assert!(resource.is_fresh(0)?);

    unlink(&fixtures.join("/Resource/.hiddenFile"));
    assert!(resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshRecursiveDetectsNewFile() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/*", true, false, PhpArray::new())?;

    assert!(resource.is_fresh(0)?);

    touch(&fixtures.join("/Resource/TmpGlob"), None);
    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testBraceFallback() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let mut resource =
        GlobResource::new(&dir, b"/*{/*/*.txt,.x{m,n}l}", true, false, PhpArray::new())?;

    resource.set_glob_brace(false);

    let expected: Vec<String> = [
        "/Exclude/ExcludeToo/AnotheExcludedFile.txt",
        "/ExcludeTrailingSlash/exclude/baz.txt",
        "/Include/SubDir/ExcludeFile.txt",
        "/Include/SubDir/IncludeFile.txt",
        "/foo.xml",
    ]
    .iter()
    .map(|p| text(&fixtures.join(p)))
    .collect();

    assert_eq!(expected, texts(&resource.get_iterator()?));
    Ok(())
}

#[test]
fn testUnbalancedBraceFallback() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let mut resource =
        GlobResource::new(&dir, b"/*{/*/*.txt,.x{m,nl}", true, false, PhpArray::new())?;

    resource.set_glob_brace(false);

    assert_eq!(Vec::<String>::new(), texts(&resource.get_iterator()?));
    Ok(())
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = GlobResource::new(&dir, b"/Resource", true, false, PhpArray::new())?;

    let new_resource = GlobResource::from_serialized(&resource.serialize()?)?;

    assert_eq!(resource.glob_brace(), new_resource.glob_brace());
    Ok(())
}

#[test]
fn testFilePrefix() -> TestResult {
    let fixtures = TempDir::fixtures();
    let file = fixtures.join("/foo.xml");
    let resource = GlobResource::new(&file, b"/**/", true, false, PhpArray::new())?;
    assert_eq!(Vec::<String>::new(), texts(&resource.get_iterator()?));
    Ok(())
}

#[test]
fn testToStringDependsOnExcludedPrefixes() -> TestResult {
    let fixtures = TempDir::fixtures();
    let dir = fixtures.path();
    let resource = |sub: &str| {
        GlobResource::new(
            &dir,
            b"/*Exclude*",
            true,
            false,
            excluded(&fixtures.join(sub)),
        )
    };

    assert_ne!(
        resource("/Exclude")?.to_string(),
        resource("/Resource")?.to_string()
    );
    Ok(())
}

#[test]
fn testIsFreshWithGlobstarDetectsNewNestedFile() -> TestResult {
    let workspace = TempDir::new();
    let dir = workspace.join("/src");
    for sub in ["Module/Domain", "Module/Controller/Admin"] {
        create_dir_all(os(&dir).join(sub))?;
    }
    touch(&workspace.join("/src/Module/Domain/Model.php"), None);
    touch(
        &workspace.join("/src/Module/Controller/Admin/FooController.php"),
        None,
    );

    let resource = GlobResource::new(
        &dir,
        b"/**/Controller/**/*Controller.php",
        false,
        false,
        PhpArray::new(),
    )?;
    let slashes = |path: &[u8]| text(path).replace('\\', "/");
    let paths: Vec<_> = resource
        .get_iterator()?
        .iter()
        .map(|p| slashes(p))
        .collect();

    assert_eq!(
        vec![slashes(resource.get_prefix()) + "/Module/Controller/Admin/FooController.php"],
        paths
    );
    assert!(resource.is_fresh(0)?);

    touch(&workspace.join("/src/Module/Domain/OtherModel.php"), None);
    assert!(resource.is_fresh(0)?);

    mkdir(&workspace.join("/src/Module/Domain/Controller"));
    touch(
        &workspace.join("/src/Module/Domain/Controller/BarController.php"),
        None,
    );
    assert!(!resource.is_fresh(0)?);
    Ok(())
}

// Symlinks to directories need the "Create symbolic links" privilege on
// Windows.
#[cfg(unix)]
#[test]
fn testGlobstarFollowsSymlinkedDirectories() -> TestResult {
    let workspace = TempDir::new();
    create_dir_all(os(&workspace.join("/src/Module")))?;
    create_dir_all(os(&workspace.join("/Linked/Controller")))?;
    touch(
        &workspace.join("/Linked/Controller/FooController.php"),
        None,
    );
    std::os::unix::fs::symlink(
        os(&workspace.join("/Linked")),
        os(&workspace.join("/src/Module/Linked")),
    )?;

    let resource = GlobResource::new(
        &workspace.join("/src"),
        b"/**/Controller/**/*Controller.php",
        false,
        false,
        PhpArray::new(),
    )?;

    assert_eq!(
        vec![text(resource.get_prefix()) + "/Module/Linked/Controller/FooController.php"],
        texts(&resource.get_iterator()?)
    );
    Ok(())
}

const PROPERTIES: [&str; 7] = [
    "prefix",
    "pattern",
    "recursive",
    "hash",
    "forExclusion",
    "excludedPrefixes",
    "directories",
];

/// `new GlobResource(__DIR__, '/*.php', true, true, [__DIR__.'/excluded' => true])`.
fn resource_with_exclusion(dir: &TempDir) -> Result<GlobResource, php2rs_rustfony_config::Error> {
    let excluded = excluded(&dir.join("/excluded"));
    GlobResource::new(&dir.path(), b"/*.php", true, true, excluded)
}

#[test]
fn testUnserializePreservesValueOrder() -> TestResult {
    let names = || PROPERTIES.map(Key::from).to_vec();
    for (keys, with_directories) in [
        (names(), true),
        ((0..7).map(Key::Int).collect(), true),
        ((1..8).map(|i| Key::Int(2 * i)).collect(), true),
        (names()[..6].to_vec(), false),
    ] {
        let fixtures = TempDir::fixtures();
        let mut expected = resource_with_exclusion(&fixtures)?.serialize()?;
        let mut data = PhpArray::new();
        for (key, value) in keys.into_iter().zip(expected.values()) {
            data.insert(key, value.clone());
        }
        if with_directories {
            data.insert("extra", Value::from("ignored"));
        } else {
            expected.insert("directories", Value::Null);
        }

        let restored = GlobResource::from_serialized(&data)?;

        assert_eq!(expected, restored.serialize()?);
    }
    Ok(())
}

#[test]
fn testUnserializePayloadWrittenBySleep() -> TestResult {
    let fixtures = TempDir::fixtures();
    let mut expected = resource_with_exclusion(&fixtures)?.serialize()?;
    expected.insert("directories", Value::Null);

    let mut data = PhpArray::new();
    for name in &PROPERTIES[..6] {
        let value = expected.get(&Key::from(*name)).cloned();
        data.insert(
            format!("\0{CLASS}\0{name}").as_str(),
            value.unwrap_or(Value::Null),
        );
    }

    let restored = GlobResource::from_serialized(&data)?;

    assert_eq!(expected, restored.serialize()?);
    Ok(())
}

#[test]
fn testUnserializeRejectsStringableExtraValue() -> TestResult {
    let fixtures = TempDir::fixtures();
    let resource = GlobResource::new(&fixtures.path(), b"/*.php", true, false, PhpArray::new())?;
    let mut data = resource.serialize()?;
    data.insert(
        "extra",
        php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
    );

    let error = GlobResource::from_serialized(&data)
        .err()
        .ok_or("no exception")?;
    assert_eq!("BadMethodCallException", error.class().name());
    assert_eq!(
        format!("Cannot unserialize {CLASS}"),
        text(error.get_message())
    );
    Ok(())
}

const TREE_DIRECTORIES: [&str; 5] = ["", "/Foo", "/Foo/Bar", "/Excluded", "/Empty"];

/// `createTree($mtime)`, at "/tree" inside the temporary directory
/// (upstream's `$dir.'-target'` is "/target").
fn create_tree(tmp: &TempDir, mtime: i64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let dir = tmp.join("/tree");
    create_dir_all(os(&tmp.join("/tree/Foo/Bar")))?;
    mkdir(&tmp.join("/tree/Excluded"));
    mkdir(&tmp.join("/tree/Empty"));
    for file in ["/A.php", "/Foo/B.php", "/Foo/Bar/C.php", "/Excluded/D.php"] {
        touch(&at(&dir, file), None);
    }
    for path in TREE_DIRECTORIES {
        touch(&at(&dir, path), Some(mtime));
    }
    Ok(dir)
}

/// `$dir.$path`.
fn at(dir: &[u8], path: &str) -> Vec<u8> {
    [dir, path.as_bytes()].concat()
}

fn rename(from: &[u8], to: &[u8]) -> TestResult {
    Ok(std::fs::rename(os(from), os(to))?)
}

/// `unserialize(serialize(new GlobResource($dir, $pattern, $recursive, false, $excludedPrefixes)))`.
fn unserialized_resource(
    dir: &[u8],
    pattern: &str,
    recursive: bool,
    excluded_prefixes: PhpArray,
) -> Result<GlobResource, php2rs_rustfony_config::Error> {
    let resource = GlobResource::new(dir, pattern.as_bytes(), recursive, false, excluded_prefixes)?;
    GlobResource::from_serialized(&resource.serialize()?)
}

/// `unserializedResource($dir)`.
fn unserialized(dir: &[u8]) -> Result<GlobResource, php2rs_rustfony_config::Error> {
    unserialized_resource(dir, "", true, PhpArray::new())
}

#[test]
fn testIsFreshAfterUnserializeIgnoresChangesThatKeepTheSameFiles() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let resource = unserialized_resource(&dir, "", true, excluded(&at(&dir, "/Excluded")))?;

    assert!(resource.is_fresh(0)?);

    std::fs::write(os(&at(&dir, "/Foo/B.php")), "edited")?;
    std::fs::write(os(&at(&dir, "/Foo/B.php.tmp")), "saved with a rename")?;
    rename(&at(&dir, "/Foo/B.php.tmp"), &at(&dir, "/Foo/B.php"))?;
    touch(&at(&dir, "/Foo/Bar/.C.php.swp"), None);
    mkdir(&at(&dir, "/.git"));
    touch(&at(&dir, "/.git/HEAD"), None);
    mkdir(&at(&dir, "/Foo/New"));
    touch(&at(&dir, "/Excluded/E.php"), None);

    assert!(resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsNewFile() -> TestResult {
    for file in ["/E.php", "/Foo/E.php", "/Foo/Bar/E.php", "/Empty/E.php"] {
        let tmp = TempDir::new();
        let dir = create_tree(&tmp, time() - 10)?;
        let resource = unserialized(&dir)?;

        touch(&at(&dir, file), None);

        assert!(!resource.is_fresh(0)?, "{file}");
    }
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsNewFileNextToExcludedPrefix() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let resource = unserialized_resource(&dir, "", true, excluded(&at(&dir, "/Foo/Bar")))?;

    touch(&at(&dir, "/Foo/Bar/E.php"), None);
    assert!(resource.is_fresh(0)?);

    touch(&at(&dir, "/Foo/E.php"), None);
    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsRemovedFile() -> TestResult {
    for file in ["/A.php", "/Foo/B.php", "/Foo/Bar/C.php"] {
        let tmp = TempDir::new();
        let dir = create_tree(&tmp, time() - 10)?;
        let resource = unserialized(&dir)?;

        unlink(&at(&dir, file));

        assert!(!resource.is_fresh(0)?, "{file}");
    }
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsRenamedPath() -> TestResult {
    for (path, renamed) in [
        ("/A.php", "/Renamed"),
        ("/Foo/B.php", "/Foo/Renamed"),
        ("/Foo/Bar/C.php", "/Foo/Bar/Renamed"),
        ("/Foo", "/Renamed"),
        ("/Foo/Bar", "/Foo/Renamed"),
    ] {
        let tmp = TempDir::new();
        let dir = create_tree(&tmp, time() - 10)?;
        let resource = unserialized(&dir)?;

        rename(&at(&dir, path), &at(&dir, renamed))?;

        assert!(!resource.is_fresh(0)?, "{path}");
    }
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsFileInNewDirectory() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let resource = unserialized(&dir)?;

    mkdir(&at(&dir, "/Foo/New"));
    assert!(resource.is_fresh(0)?);

    touch(&at(&dir, "/Foo/New/E.php"), None);
    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsFileReplacedByDirectory() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let resource = unserialized(&dir)?;

    unlink(&at(&dir, "/Foo/B.php"));
    mkdir(&at(&dir, "/Foo/B.php"));

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

// The inode of the directory tells the two apart, which Windows does not
// have.
#[cfg(unix)]
#[test]
fn testIsFreshAfterUnserializeDetectsDirectoryReplacedByAnotherOneWithTheSameMtime() -> TestResult {
    let tmp = TempDir::new();
    let mtime = time() - 10;
    let dir = create_tree(&tmp, mtime)?;
    let target = tmp.join("/target");
    mkdir(&target);
    touch(&at(&target, "/E.php"), None);
    let resource = unserialized(&dir)?;

    rmdir(&at(&dir, "/Empty"));
    rename(&target, &at(&dir, "/Empty"))?;
    touch(&at(&dir, "/Empty"), Some(mtime));

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsRemovedPrefix() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let resource = unserialized(&dir)?;

    remove_directory(&dir);

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsNewMatchOfWildcardInTheMiddle() -> TestResult {
    for (pattern, recursive) in [
        ("/*/Bar/*.php", false),
        ("/*/B*/*.php", false),
        ("/{Foo,Empty}/Bar/*.php", false),
        ("/{Foo,Empty}/Bar/*.php", true),
        ("/**/Bar/*.php", true),
    ] {
        let tmp = TempDir::new();
        let dir = create_tree(&tmp, time() - 10)?;
        let resource = unserialized_resource(&dir, pattern, recursive, PhpArray::new())?;

        touch(&at(&dir, "/Foo/E.php"), None);
        mkdir(&at(&dir, "/Empty/Bar"));
        assert!(resource.is_fresh(0)?, "{pattern}");

        touch(&at(&dir, "/Empty/Bar/E.php"), None);
        assert!(!resource.is_fresh(0)?, "{pattern}");
    }
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeDetectsChangeMadeInTheSameSecondAsTheScan() -> TestResult {
    let now = time();
    let _clock = php2rs_compatibility_tools::value::clock::mock(now);
    for clock_lag in [0, 1] {
        let tmp = TempDir::new();
        let dir = create_tree(&tmp, now - 10)?;
        let mtime = now - clock_lag;
        touch(&at(&dir, "/Foo"), Some(mtime));
        let resource = unserialized(&dir)?;

        touch(&at(&dir, "/Foo/E.php"), None);
        touch(&at(&dir, "/Foo"), Some(mtime));

        assert!(!resource.is_fresh(0)?, "{clock_lag}");
    }
    Ok(())
}

#[test]
fn testIsFreshAfterUnserializeTrustsDirectoryMtimesOlderThanTheScan() -> TestResult {
    let tmp = TempDir::new();
    let mtime = time() - 10;
    let dir = create_tree(&tmp, mtime)?;
    let resource = unserialized(&dir)?;

    touch(&at(&dir, "/Foo/E.php"), None);
    touch(&at(&dir, "/Foo"), Some(mtime));

    assert!(resource.is_fresh(0)?);
    Ok(())
}

// Symlinks need the "Create symbolic links" privilege on Windows.
#[cfg(unix)]
#[test]
fn testIsFreshAfterUnserializeDetectsRemovedSymlinkTarget() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let target = tmp.join("/target");
    mkdir(&target);
    touch(&at(&target, "/T.php"), None);
    std::os::unix::fs::symlink(os(&at(&target, "/T.php")), os(&at(&dir, "/Foo/T.php")))?;
    touch(&at(&dir, "/Foo"), Some(time() - 10));
    let resource = unserialized(&dir)?;

    unlink(&at(&target, "/T.php"));

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn testIsFreshAfterUnserializeDetectsNewFileInSymlinkedDirectory() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let target = tmp.join("/target");
    mkdir(&target);
    std::os::unix::fs::symlink(os(&target), os(&at(&dir, "/Foo/Target")))?;
    touch(&at(&dir, "/Foo"), Some(time() - 10));
    touch(&target, Some(time() - 10));
    let resource = unserialized(&dir)?;

    touch(&at(&target, "/T.php"), None);
    touch(&target, Some(time() - 10));

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testIsFreshWithTheSerializedFormOfPreviousVersions() -> TestResult {
    let tmp = TempDir::new();
    let mtime = time() - 10;
    let dir = create_tree(&tmp, mtime)?;
    let mut data = GlobResource::new(&dir, b"", true, false, PhpArray::new())?.serialize()?;
    data.remove(&Key::from("directories"));
    let resource = GlobResource::from_serialized(&data)?;

    assert!(resource.is_fresh(0)?);

    touch(&at(&dir, "/Foo/E.php"), None);
    touch(&at(&dir, "/Foo"), Some(mtime));

    assert!(!resource.is_fresh(0)?);
    Ok(())
}

#[test]
fn testSerializedFormDoesNotDependOnDirectoryMtimesWhenSourceDateEpochIsSet() -> TestResult {
    let tmp = TempDir::new();
    let dir = create_tree(&tmp, time() - 10)?;
    let serialize = || GlobResource::new(&dir, b"", true, false, PhpArray::new())?.serialize();

    let serialized = {
        let _epoch = SourceDateEpoch::set();
        let serialized = serialize()?;

        for path in TREE_DIRECTORIES {
            touch(&at(&dir, path), Some(time() - 20));
        }

        assert_eq!(serialized, serialize()?);
        serialized
    };

    let resource = GlobResource::from_serialized(&serialized)?;
    touch(&at(&dir, "/Foo/E.php"), None);

    assert!(!resource.is_fresh(0)?);
    Ok(())
}
