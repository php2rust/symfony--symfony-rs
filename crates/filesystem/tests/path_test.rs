//! PathTest.php at symfony/filesystem v8.1.9: the tests of the ported
//! methods, with the rows upstream gives when `DIRECTORY_SEPARATOR` is
//! `/`. `setUp()`'s `putenv('HOME=/home/webmozart')` is an [`Env`] passed to
//! the `_in` variants (Rust cannot change its environment safely).
//!
//! Upstream: symfony/filesystem Tests/PathTest.php

use symfony_filesystem::{Class, Env, Path};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn env() -> Env {
    Env {
        home: Some(b"/home/webmozart".to_vec()),
        homedrive: Some(Vec::new()),
        homepath: Some(Vec::new()),
    }
}

const CANONICALIZATION: &[(&str, &str)] = &[
    ("css/./style.css", "css/style.css"),
    ("css/../style.css", "style.css"),
    ("css/./../style.css", "style.css"),
    ("css/.././style.css", "style.css"),
    ("css/../../style.css", "../style.css"),
    ("./css/style.css", "css/style.css"),
    ("../css/style.css", "../css/style.css"),
    ("./../css/style.css", "../css/style.css"),
    (".././css/style.css", "../css/style.css"),
    ("../../css/style.css", "../../css/style.css"),
    ("", ""),
    (".", ""),
    ("..", ".."),
    ("./..", ".."),
    ("../.", ".."),
    ("../..", "../.."),
    ("/css/style.css", "/css/style.css"),
    ("/css/./style.css", "/css/style.css"),
    ("/css/../style.css", "/style.css"),
    ("/css/./../style.css", "/style.css"),
    ("/css/.././style.css", "/style.css"),
    ("/./css/style.css", "/css/style.css"),
    ("/../css/style.css", "/css/style.css"),
    ("/./../css/style.css", "/css/style.css"),
    ("/.././css/style.css", "/css/style.css"),
    ("/../../css/style.css", "/css/style.css"),
    ("phar:///css/style.css", "phar:///css/style.css"),
    ("phar:///css/./style.css", "phar:///css/style.css"),
    ("phar:///css/../style.css", "phar:///style.css"),
    ("phar:///css/./../style.css", "phar:///style.css"),
    ("phar:///css/.././style.css", "phar:///style.css"),
    ("phar:///./css/style.css", "phar:///css/style.css"),
    ("phar:///../css/style.css", "phar:///css/style.css"),
    ("phar:///./../css/style.css", "phar:///css/style.css"),
    ("phar:///.././css/style.css", "phar:///css/style.css"),
    ("phar:///../../css/style.css", "phar:///css/style.css"),
    ("~/css/style.css", "/home/webmozart/css/style.css"),
    ("~/css/./style.css", "/home/webmozart/css/style.css"),
    ("~/css/../style.css", "/home/webmozart/style.css"),
    ("~/css/./../style.css", "/home/webmozart/style.css"),
    ("~/css/.././style.css", "/home/webmozart/style.css"),
    ("~/./css/style.css", "/home/webmozart/css/style.css"),
    ("~/../css/style.css", "/home/css/style.css"),
    ("~/./../css/style.css", "/home/css/style.css"),
    ("~/.././css/style.css", "/home/css/style.css"),
    ("~/../../css/style.css", "/css/style.css"),
];

#[test]
fn testCanonicalize() -> TestResult {
    for (path, canonicalized) in CANONICALIZATION {
        assert_eq!(
            Path::canonicalize_in(path.as_bytes(), &env())?,
            canonicalized.as_bytes(),
            "{path}"
        );
    }
    Ok(())
}

const IS_ABSOLUTE: &[(&str, bool)] = &[
    ("/css/style.css", true),
    ("/", true),
    ("/var/lib", true),
    ("css/style.css", false),
    ("var/lib", false),
    ("../var/lib", false),
    ("", false),
    ("phar:///css/style.css", true),
    ("phar:///", true),
    ("http://example.com", true),
    ("ftp://user@server/path", true),
    ("vfs://root/file.txt", true),
];

#[test]
fn testIsAbsolute() {
    for (path, absolute) in IS_ABSOLUTE {
        assert_eq!(Path::is_absolute(path.as_bytes()), *absolute, "{path}");
    }
}

#[test]
fn testIsRelative() {
    for (path, absolute) in IS_ABSOLUTE {
        assert_eq!(Path::is_relative(path.as_bytes()), !*absolute, "{path}");
    }
}

#[test]
fn testGetRoot() {
    for (path, root) in [
        ("/css/style.css", "/"),
        ("/", "/"),
        ("css/style.css", ""),
        ("", ""),
        ("phar:///css/style.css", "phar:///"),
        ("phar:///", "phar:///"),
    ] {
        assert_eq!(Path::get_root(path.as_bytes()), root.as_bytes(), "{path}");
    }
}

const MAKE_ABSOLUTE: &[(&str, &str, &str)] = &[
    (
        "css/style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/css/style.css",
    ),
    (
        "../css/style.css",
        "/webmozart/symfony",
        "/webmozart/css/style.css",
    ),
    (
        "../../css/style.css",
        "/webmozart/symfony",
        "/css/style.css",
    ),
    ("css/style.css", "/", "/css/style.css"),
    (
        "../../symfony/css/style.css",
        "/webmozart/css",
        "/symfony/css/style.css",
    ),
    ("", "/webmozart/symfony", "/webmozart/symfony"),
    ("..", "/webmozart/symfony", "/webmozart"),
    (
        "css/./style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/css/style.css",
    ),
    (
        "css/../style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/style.css",
    ),
    (
        "css/./../style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/style.css",
    ),
    (
        "css/.././style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/style.css",
    ),
    (
        "./css/style.css",
        "/webmozart/symfony",
        "/webmozart/symfony/css/style.css",
    ),
    ("./css/style.css", "/", "/css/style.css"),
    ("../css/style.css", "/", "/css/style.css"),
    ("../css/./style.css", "/", "/css/style.css"),
    ("../css/../style.css", "/", "/style.css"),
    ("../css/./../style.css", "/", "/style.css"),
    ("../css/.././style.css", "/", "/style.css"),
    ("./css/style.css", "phar:///", "phar:///css/style.css"),
    ("../css/style.css", "phar:///", "phar:///css/style.css"),
    ("../css/./style.css", "phar:///", "phar:///css/style.css"),
    ("../css/../style.css", "phar:///", "phar:///style.css"),
    ("../css/./../style.css", "phar:///", "phar:///style.css"),
    ("../css/.././style.css", "phar:///", "phar:///style.css"),
    ("/css/style.css", "/webmozart/symfony", "/css/style.css"),
];

#[test]
fn testMakeAbsolute() -> TestResult {
    for (relative, base, absolute) in MAKE_ABSOLUTE {
        assert_eq!(
            Path::make_absolute_in(relative.as_bytes(), base.as_bytes(), &env())?,
            absolute.as_bytes(),
            "{relative} against {base}"
        );
    }
    Ok(())
}

#[test]
fn testMakeAbsoluteFailsIfBasePathNotAbsolute() {
    let e = Path::make_absolute_in(b"css/style.css", b"webmozart/symfony", &env())
        .expect_err("not absolute");
    assert_eq!(e.class(), Class::InvalidArgument);
    assert!(
        String::from_utf8_lossy(e.message())
            .contains("The base path \"webmozart/symfony\" is not an absolute path.")
    );
}

#[test]
fn testMakeAbsoluteFailsIfBasePathEmpty() {
    let e = Path::make_absolute_in(b"css/style.css", b"", &env()).expect_err("empty");
    assert_eq!(e.class(), Class::InvalidArgument);
    assert!(
        String::from_utf8_lossy(e.message())
            .contains("The base path must be a non-empty string. Got: \"\"")
    );
}

#[test]
fn testMakeAbsoluteDoesNotFailIfDifferentRoot() -> TestResult {
    for (base, absolute) in [
        ("phar:///css/style.css", "/webmozart/symfony"),
        ("/css/style.css", "phar:///webmozart/symfony"),
    ] {
        assert_eq!(
            Path::make_absolute_in(absolute.as_bytes(), base.as_bytes(), &env())?,
            Path::canonicalize_in(absolute.as_bytes(), &env())?
        );
    }
    Ok(())
}

#[test]
fn testGetHomeDirectoryFailsIfNotSupportedOperatingSystem() {
    let env = Env {
        home: Some(Vec::new()),
        ..env()
    };
    let e = Path::get_home_directory_in(&env).expect_err("no home");
    assert_eq!(e.class(), Class::Runtime);
    assert!(
        String::from_utf8_lossy(e.message())
            .contains("Your environment or operating system isn't supported")
    );
}

#[test]
fn testGetHomeDirectoryForUnix() -> TestResult {
    assert_eq!(Path::get_home_directory_in(&env())?, b"/home/webmozart");
    Ok(())
}

#[test]
fn testGetHomeDirectoryForWindows() -> TestResult {
    let env = Env {
        home: Some(Vec::new()),
        homedrive: Some(b"C:".to_vec()),
        homepath: Some(b"/users/webmozart".to_vec()),
    };
    assert_eq!(Path::get_home_directory_in(&env)?, b"C:/users/webmozart");
    Ok(())
}

#[test]
fn testNormalize() {
    assert_eq!(Path::normalize(b"C:\\Foo\\Bar/test"), b"C:\\Foo\\Bar/test");
}

/// `getPathTests()` as (path, base path, absolute path), then the rows
/// `provideMakeRelativeTests()` adds, as (absolute, base, relative).
const MAKE_RELATIVE: &[(&str, &str, &str)] = &[
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/symfony",
        "css/style.css",
    ),
    (
        "/webmozart/css/style.css",
        "/webmozart/symfony",
        "../css/style.css",
    ),
    (
        "/css/style.css",
        "/webmozart/symfony",
        "../../css/style.css",
    ),
    ("/css/style.css", "/", "css/style.css"),
    (
        "/symfony/css/style.css",
        "/webmozart/css",
        "../../symfony/css/style.css",
    ),
    ("/webmozart/symfony", "/webmozart/symfony", ""),
    ("/webmozart", "/webmozart/symfony", ".."),
    (
        "/webmozart/symfony/./css/style.css",
        "/webmozart/symfony",
        "css/style.css",
    ),
    (
        "/webmozart/symfony/../css/style.css",
        "/webmozart/symfony",
        "../css/style.css",
    ),
    (
        "/webmozart/symfony/.././css/style.css",
        "/webmozart/symfony",
        "../css/style.css",
    ),
    (
        "/webmozart/symfony/./../css/style.css",
        "/webmozart/symfony",
        "../css/style.css",
    ),
    (
        "/webmozart/symfony/../../css/style.css",
        "/webmozart/symfony",
        "../../css/style.css",
    ),
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/./symfony",
        "css/style.css",
    ),
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/../symfony",
        "../webmozart/symfony/css/style.css",
    ),
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/./../symfony",
        "../webmozart/symfony/css/style.css",
    ),
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/.././symfony",
        "../webmozart/symfony/css/style.css",
    ),
    (
        "/webmozart/symfony/css/style.css",
        "/webmozart/../../symfony",
        "../webmozart/symfony/css/style.css",
    ),
    ("/css", "/webmozart/symfony", "../../css"),
    ("/webmozart/symfony", "/css", "../webmozart/symfony"),
    ("/.htaccess", "/", ".htaccess"),
    ("/./.htaccess", "/", ".htaccess"),
    ("./.env", "/", ".env"),
    (".env", "/", ".env"),
    ("../.hidden/.file", "/", ".hidden/.file"),
    ("...", "/", "..."),
    ("..foo", "/", "..foo"),
    (".env", "phar:///", ".env"),
    ("..", "/", ""),
    ("../..", "/", ""),
    ("..", "phar:///", ""),
    (
        "phar:///webmozart/symfony/css/style.css",
        "phar:///webmozart/symfony",
        "css/style.css",
    ),
    (
        "phar:///webmozart/css/style.css",
        "phar:///webmozart/symfony",
        "../css/style.css",
    ),
    (
        "phar:///css/style.css",
        "phar:///webmozart/symfony",
        "../../css/style.css",
    ),
    ("../style.css", "/", "style.css"),
    ("./style.css", "/", "style.css"),
    ("../../style.css", "/", "style.css"),
    ("../style.css", "phar:///", "style.css"),
    ("./style.css", "phar:///", "style.css"),
    ("../../style.css", "phar:///", "style.css"),
    ("css/../style.css", "/", "style.css"),
    ("css/./style.css", "/", "css/style.css"),
    ("css/../style.css", "phar:///", "style.css"),
    ("css/./style.css", "phar:///", "css/style.css"),
    ("css/style.css", "/webmozart/symfony", "css/style.css"),
    ("css/style.css", "webmozart/symfony", "../../css/style.css"),
    ("css/style.css", "", "css/style.css"),
];

#[test]
fn testMakeRelative() -> TestResult {
    for (absolute, base, relative) in MAKE_RELATIVE {
        assert_eq!(
            Path::make_relative_in(absolute.as_bytes(), base.as_bytes(), &env())?,
            relative.as_bytes(),
            "{absolute} relative to {base}"
        );
    }
    Ok(())
}

#[test]
fn testMakeRelativeFailsIfAbsolutePathAndBasePathNotAbsolute() {
    let e = Path::make_relative_in(
        b"/webmozart/symfony/css/style.css",
        b"webmozart/symfony",
        &env(),
    )
    .unwrap_err();
    assert_eq!(e.class(), Class::InvalidArgument);
    assert_eq!(
        e.message(),
        b"The absolute path \"/webmozart/symfony/css/style.css\" cannot be made relative to the relative path \"webmozart/symfony\". You should provide an absolute base path instead."
    );
}

#[test]
fn testMakeRelativeFailsIfAbsolutePathAndBasePathEmpty() {
    let e = Path::make_relative_in(b"/webmozart/symfony/css/style.css", b"", &env()).unwrap_err();
    assert_eq!(
        e.message(),
        b"The absolute path \"/webmozart/symfony/css/style.css\" cannot be made relative to the relative path \"\". You should provide an absolute base path instead."
    );
}

/// `provideAbsolutePathsWithDifferentRoots()` (the rows for `/`).
const DIFFERENT_ROOTS: &[(&str, &str)] = &[
    ("phar:///css/style.css", "/webmozart/symfony"),
    ("/css/style.css", "phar:///webmozart/symfony"),
];

#[test]
fn testMakeRelativeFailsIfDifferentRoot() {
    for (absolute, base) in DIFFERENT_ROOTS {
        let e = Path::make_relative_in(absolute.as_bytes(), base.as_bytes(), &env()).unwrap_err();
        assert_eq!(
            e.class(),
            Class::InvalidArgument,
            "{absolute} relative to {base}"
        );
    }
}

/// `provideJoinTests()` (the rows for `/` as `DIRECTORY_SEPARATOR`).
const JOIN: &[(&[&str], &str)] = &[
    (&["", ""], ""),
    (&["/path/to/test", ""], "/path/to/test"),
    (&["/path/to//test", ""], "/path/to/test"),
    (&["", "/path/to/test"], "/path/to/test"),
    (&["", "/path/to//test"], "/path/to/test"),
    (&["/path/to/test", "subdir"], "/path/to/test/subdir"),
    (&["/path/to/test/", "subdir"], "/path/to/test/subdir"),
    (&["/path/to/test", "/subdir"], "/path/to/test/subdir"),
    (&["/path/to/test/", "/subdir"], "/path/to/test/subdir"),
    (&["/path/to/test", "./subdir"], "/path/to/test/subdir"),
    (&["/path/to/test/", "./subdir"], "/path/to/test/subdir"),
    (&["/path/to/test/", "../parentdir"], "/path/to/parentdir"),
    (&["/path/to/test", "../parentdir"], "/path/to/parentdir"),
    (&["path/to/test/", "/subdir"], "path/to/test/subdir"),
    (&["path/to/test", "/subdir"], "path/to/test/subdir"),
    (&["../path/to/test", "/subdir"], "../path/to/test/subdir"),
    (&["path", "../../subdir"], "../subdir"),
    (&["/path", "../../subdir"], "/subdir"),
    (&["../path", "../../subdir"], "../../subdir"),
    (&["/path/to/test", "subdir", ""], "/path/to/test/subdir"),
    (&["/path/to/test", "/subdir", ""], "/path/to/test/subdir"),
    (&["/path/to/test/", "subdir", ""], "/path/to/test/subdir"),
    (&["/path/to/test/", "/subdir", ""], "/path/to/test/subdir"),
    (&["/path", ""], "/path"),
    (&["/path", "to", "/test", ""], "/path/to/test"),
    (&["/path", "", "/test", ""], "/path/test"),
    (&["path", "to", "test", ""], "path/to/test"),
    (&[], ""),
    (&["base/path", "to/test"], "base/path/to/test"),
    (&["/", "subdir"], "/subdir"),
    (&["/", "/subdir"], "/subdir"),
    (&["phar://", "/path/to/test"], "phar:///path/to/test"),
    (&["phar:///", "/path/to/test"], "phar:///path/to/test"),
    (
        &["phar:///path/to/test", "subdir"],
        "phar:///path/to/test/subdir",
    ),
    (
        &["phar:///path/to/test", "subdir/"],
        "phar:///path/to/test/subdir",
    ),
    (
        &["phar:///path/to/test", "/subdir"],
        "phar:///path/to/test/subdir",
    ),
    (
        &["phar:///path/to/test/", "subdir"],
        "phar:///path/to/test/subdir",
    ),
    (
        &["phar:///path/to/test/", "/subdir"],
        "phar:///path/to/test/subdir",
    ),
];

fn join(paths: &[&str]) -> Result<Vec<u8>, symfony_filesystem::Error> {
    let paths: Vec<&[u8]> = paths.iter().map(|p| p.as_bytes()).collect();
    Path::join_in(&paths, &env())
}

#[test]
fn testJoin() -> TestResult {
    for (paths, result) in JOIN {
        assert_eq!(join(paths)?, result.as_bytes(), "{paths:?}");
    }
    Ok(())
}

#[test]
fn testJoinVarArgs() -> TestResult {
    assert_eq!(join(&["/path"])?, b"/path");
    assert_eq!(join(&["/path", "to"])?, b"/path/to");
    assert_eq!(join(&["/path", "to", "/test"])?, b"/path/to/test");
    assert_eq!(
        join(&["/path", "to", "/test", "subdir/"])?,
        b"/path/to/test/subdir"
    );
    Ok(())
}
