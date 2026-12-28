//! Port of AssetMapperRepositoryTest.php.
//!
//! PHPUnit's `assertEquals()` on string-keyed arrays ignores the key order,
//! so `all()` is compared as sorted pairs.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperRepositoryTest.php

use php2rs_rustfony_asset_mapper::{AssetMapperRepository, RepositoryOptions};
use symfony_finder::{Glob, fs};

use crate::common::{TestResult, fixture, paths, real_fixture, s, tests_dir};

fn sorted_real(all: Vec<(Vec<u8>, Vec<u8>)>) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = all
        .into_iter()
        .map(|(k, v)| (s(&k), s(&fs::realpath(&v).unwrap_or_default())))
        .collect();
    all.sort();
    all
}

fn expected(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = rows
        .iter()
        .map(|(k, p)| ((*k).to_owned(), s(&real_fixture(p))))
        .collect();
    rows.sort();
    rows
}

#[test]
fn testFindWithAbsolutePaths() -> TestResult {
    let repository = AssetMapperRepository::new(
        paths(&[(&fixture("/dir1"), ""), (&fixture("/dir2"), "")]),
        tests_dir(),
    );

    assert_eq!(
        repository.find(b"file1.css")?,
        Some(real_fixture("/dir1/file1.css"))
    );
    assert_eq!(
        repository.find(b"file4.js")?,
        Some(real_fixture("/dir2/file4.js"))
    );
    assert_eq!(
        repository.find(b"subdir/file5.js")?,
        Some(real_fixture("/dir2/subdir/file5.js"))
    );
    assert_eq!(repository.find(b"file5.css")?, None);
    Ok(())
}

#[test]
fn testFindWithRelativePaths() -> TestResult {
    let repository =
        AssetMapperRepository::new(paths(&[(b"dir1", ""), (b"dir2", "")]), fixture(""));

    assert_eq!(
        repository.find(b"file1.css")?,
        Some(real_fixture("/dir1/file1.css"))
    );
    assert_eq!(
        repository.find(b"file4.js")?,
        Some(real_fixture("/dir2/file4.js"))
    );
    assert_eq!(
        repository.find(b"subdir/file5.js")?,
        Some(real_fixture("/dir2/subdir/file5.js"))
    );
    assert_eq!(repository.find(b"file5.css")?, None);
    Ok(())
}

#[test]
fn testFindWithMovingPaths() -> TestResult {
    let dir = [tests_dir().as_slice(), b"/../tests/Fixtures/dir2"].concat();
    let repository = AssetMapperRepository::new(paths(&[(&dir, "")]), tests_dir());

    assert_eq!(
        repository.find(b"file4.js")?,
        Some(real_fixture("/dir2/file4.js"))
    );
    assert_eq!(
        repository.find(b"subdir/../file4.js")?,
        Some(real_fixture("/dir2/file4.js"))
    );
    Ok(())
}

#[test]
fn testFindWithNamespaces() -> TestResult {
    let repository = AssetMapperRepository::new(
        paths(&[(b"dir1", "dir1_namespace"), (b"dir2", "dir2_namespace")]),
        fixture(""),
    );

    assert_eq!(
        repository.find(b"dir1_namespace/file1.css")?,
        Some(real_fixture("/dir1/file1.css"))
    );
    assert_eq!(
        repository.find(b"dir2_namespace/file4.js")?,
        Some(real_fixture("/dir2/file4.js"))
    );
    assert_eq!(
        repository.find(b"dir2_namespace/subdir/file5.js")?,
        Some(real_fixture("/dir2/subdir/file5.js"))
    );
    // non-namespaced path does not work
    assert_eq!(repository.find(b"file4.js")?, None);
    Ok(())
}

#[test]
fn testFindLogicalPath() -> TestResult {
    let repository = AssetMapperRepository::new(
        paths(&[(b"dir", ""), (b"dir1", "some_namespace"), (b"dir2", "")]),
        fixture(""),
    );
    assert_eq!(
        repository.find_logical_path(&fixture("/dir2/subdir/file5.js"))?,
        Some(b"subdir/file5.js".to_vec())
    );
    assert_eq!(
        repository.find_logical_path(&fixture("/dir1/file2.js"))?,
        Some(b"some_namespace/file2.js".to_vec())
    );
    let moving = [tests_dir().as_slice(), b"/../tests/Fixtures/dir1/file2.js"].concat();
    assert_eq!(
        repository.find_logical_path(&moving)?,
        Some(b"some_namespace/file2.js".to_vec())
    );
    Ok(())
}

#[test]
fn testAll() -> TestResult {
    let repository = AssetMapperRepository::new(
        paths(&[(b"dir1", ""), (b"dir2", ""), (b"dir3", "")]),
        fixture(""),
    );

    let actual_all_assets = repository.all()?;
    assert_eq!(actual_all_assets.len(), 8);

    let expected_all_assets = expected(&[
        ("file1.css", "/dir1/file1.css"),
        ("file2.js", "/dir1/file2.js"),
        (
            "already-abcdefVWXYZ0123456789.digested.css",
            "/dir2/already-abcdefVWXYZ0123456789.digested.css",
        ),
        ("file3.css", "/dir2/file3.css"),
        ("file4.js", "/dir2/file4.js"),
        ("subdir/file5.js", "/dir2/subdir/file5.js"),
        ("subdir/file6.js", "/dir2/subdir/file6.js"),
        ("test.gif.foo", "/dir3/test.gif.foo"),
    ]);
    assert_eq!(sorted_real(actual_all_assets), expected_all_assets);
    Ok(())
}

#[test]
fn testAllWithNamespaces() -> TestResult {
    let repository = AssetMapperRepository::new(
        paths(&[
            (b"dir1", "dir1_namespace"),
            (b"dir2", "dir2_namespace"),
            (b"dir3", "dir3_namespace"),
        ]),
        fixture(""),
    );

    let expected_all_assets = expected(&[
        ("dir1_namespace/file1.css", "/dir1/file1.css"),
        ("dir1_namespace/file2.js", "/dir1/file2.js"),
        (
            "dir2_namespace/already-abcdefVWXYZ0123456789.digested.css",
            "/dir2/already-abcdefVWXYZ0123456789.digested.css",
        ),
        ("dir2_namespace/file3.css", "/dir2/file3.css"),
        ("dir2_namespace/file4.js", "/dir2/file4.js"),
        ("dir2_namespace/subdir/file5.js", "/dir2/subdir/file5.js"),
        ("dir2_namespace/subdir/file6.js", "/dir2/subdir/file6.js"),
        ("dir3_namespace/test.gif.foo", "/dir3/test.gif.foo"),
    ]);
    assert_eq!(sorted_real(repository.all()?), expected_all_assets);
    Ok(())
}

#[test]
fn testExcludedPaths() -> TestResult {
    let excluded_patterns: [&[u8]; 3] = [b"*/subdir/*", b"*/*3.css", b"*/*.digested.*"];
    // globbed equally in FrameworkExtension
    let excluded_globs = excluded_patterns
        .iter()
        .map(|p| Glob::to_regex(p, true, false, Some(b'#')))
        .collect();
    let repository = AssetMapperRepository::with_options(
        paths(&[(b"dir1", ""), (b"dir2", ""), (b"dir3", "")]),
        fixture(""),
        RepositoryOptions {
            excluded_path_patterns: excluded_globs,
            ..RepositoryOptions::default()
        },
    );

    let mut actual_assets: Vec<String> =
        repository.all()?.into_iter().map(|(k, _)| s(&k)).collect();
    actual_assets.sort();
    assert_eq!(
        actual_assets,
        ["file1.css", "file2.js", "file4.js", "test.gif.foo"]
    );

    assert_eq!(repository.find(b"file3.css")?, None);
    assert_eq!(
        repository.find_logical_path(&fixture("/dir2/file3.css"))?,
        None
    );
    Ok(())
}

fn dot_file_assets(
    exclude_dot_files: bool,
) -> Result<Vec<String>, php2rs_rustfony_asset_mapper::Error> {
    let repository = AssetMapperRepository::with_options(
        paths(&[(b"dot_file", "")]),
        fixture(""),
        RepositoryOptions {
            exclude_dot_files,
            ..RepositoryOptions::default()
        },
    );
    Ok(repository.all()?.into_iter().map(|(k, _)| s(&k)).collect())
}

#[test]
fn testDotFilesExcluded() -> TestResult {
    assert_eq!(dot_file_assets(true)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn testDotFilesNotExcluded() -> TestResult {
    assert_eq!(dot_file_assets(false)?, [".dotfile"]);
    Ok(())
}
