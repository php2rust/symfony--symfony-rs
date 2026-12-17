//! PathTest.php at symfony/filesystem v8.1.9: the tests of the ported
//! methods, with the rows upstream gives when `DIRECTORY_SEPARATOR` is
//! `/`. `setUp()`'s `putenv('HOME=/home/webmozart')` is an [`Env`] passed to
//! the `_in` variants (Rust cannot change its environment safely).
//!
//! Upstream: symfony/filesystem Tests/PathTest.php

use rstest::rstest;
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

#[rstest]
#[case::row_0(b"/webmozart/symfony/style.css", b"/webmozart/symfony")]
#[case::row_1(b"/webmozart/symfony", b"/webmozart")]
#[case::row_2(b"/webmozart", b"/")]
#[case::row_3(b"/", b"/")]
#[case::row_4(b"", b"")]
#[case::row_5(b"phar:///webmozart/symfony/style.css", b"phar:///webmozart/symfony")]
#[case::row_6(b"phar:///webmozart/symfony", b"phar:///webmozart")]
#[case::row_7(b"phar:///webmozart", b"phar:///")]
#[case::row_8(b"phar:///", b"phar:///")]
#[case::row_9(b"webmozart/symfony/style.css", b"webmozart/symfony")]
#[case::row_10(b"webmozart/symfony", b"webmozart")]
#[case::row_11(b"webmozart", b"")]
#[case::row_12(b"/webmozart/./symfony/style.css", b"/webmozart/symfony")]
#[case::row_13(b"/webmozart/../symfony/style.css", b"/symfony")]
#[case::row_14(b"/webmozart/./../symfony/style.css", b"/symfony")]
#[case::row_15(b"/webmozart/.././symfony/style.css", b"/symfony")]
#[case::row_16(b"/webmozart/../../symfony/style.css", b"/symfony")]
#[case::row_17(b"/.", b"/")]
#[case::row_18(b"/..", b"/")]
fn testGetDirectory(#[case] path: &[u8], #[case] directory: &[u8]) -> TestResult {
    assert_eq!(Path::get_directory_in(path, &env())?, directory);
    Ok(())
}

#[rstest]
#[case::row_0(b"/webmozart/symfony/style.css.twig", None, b"style.css")]
#[case::row_1(b"/webmozart/symfony/style.css.", None, b"style.css")]
#[case::row_2(b"/webmozart/symfony/style.css", None, b"style")]
#[case::row_3(b"/webmozart/symfony/.style.css", None, b".style")]
#[case::row_4(b"/webmozart/symfony/", None, b"symfony")]
#[case::row_5(b"/webmozart/symfony", None, b"symfony")]
#[case::row_6(b"/", None, b"")]
#[case::row_7(b"", None, b"")]
#[case::row_8(b"/webmozart/symfony/style.css", Some(b"css".as_slice()), b"style")]
#[case::row_9(b"/webmozart/symfony/style.css", Some(b".css".as_slice()), b"style")]
#[case::row_10(b"/webmozart/symfony/style.css", Some(b"twig".as_slice()), b"style.css")]
#[case::row_11(b"/webmozart/symfony/style.css", Some(b".twig".as_slice()), b"style.css")]
#[case::row_12(b"/webmozart/symfony/style.css", Some(b"".as_slice()), b"style.css")]
#[case::row_13(b"/webmozart/symfony/style.css.", Some(b"".as_slice()), b"style.css")]
#[case::row_14(b"/webmozart/symfony/style.css.", Some(b".".as_slice()), b"style.css")]
#[case::row_15(b"/webmozart/symfony/style.css.", Some(b".css".as_slice()), b"style.css")]
#[case::row_16(b"/webmozart/symfony/.style.css", Some(b"css".as_slice()), b".style")]
#[case::row_17(b"/webmozart/symfony/.style.css", Some(b".css".as_slice()), b".style")]
fn testGetFilenameWithoutExtension(
    #[case] path: &[u8],
    #[case] extension: Option<&[u8]>,
    #[case] filename: &[u8],
) {
    assert_eq!(
        Path::get_filename_without_extension(path, extension),
        filename
    );
}

#[rstest]
#[case::row_0(b"/webmozart/symfony/style.css.twig", false, b"twig")]
#[case::row_1(b"/webmozart/symfony/style.css", false, b"css")]
#[case::row_2(b"/webmozart/symfony/style.css.", false, b"")]
#[case::row_3(b"/webmozart/symfony/", false, b"")]
#[case::row_4(b"/webmozart/symfony", false, b"")]
#[case::row_5(b"/", false, b"")]
#[case::row_6(b"", false, b"")]
#[case::row_7(b"/webmozart/symfony/style.CSS", false, b"CSS")]
#[case::row_8(b"/webmozart/symfony/style.CSS", true, b"css")]
#[case::row_9("/webmozart/symfony/style.ÄÖÜ".as_bytes(), false, "ÄÖÜ".as_bytes())]
#[case::row_10("/webmozart/symfony/style.ÄÖÜ".as_bytes(), true, "äöü".as_bytes())]
fn testGetExtension(#[case] path: &[u8], #[case] force_lower_case: bool, #[case] extension: &[u8]) {
    assert_eq!(Path::get_extension(path, force_lower_case), extension);
}

#[rstest]
#[case::row_0(true, b"/webmozart/symfony/style.css.twig", &[], false)]
#[case::row_1(true, b"/webmozart/symfony/style.css", &[], false)]
#[case::row_2(false, b"/webmozart/symfony/style.css.", &[], false)]
#[case::row_3(false, b"/webmozart/symfony/", &[], false)]
#[case::row_4(false, b"/webmozart/symfony", &[], false)]
#[case::row_5(false, b"/", &[], false)]
#[case::row_6(false, b"", &[], false)]
#[case::row_7(true, b"/webmozart/symfony/style.css.twig", &[b"twig".as_slice()], false)]
#[case::row_8(false, b"/webmozart/symfony/style.css.twig", &[b"css".as_slice()], false)]
#[case::row_9(true, b"/webmozart/symfony/style.css", &[b"css".as_slice()], false)]
#[case::row_10(true, b"/webmozart/symfony/style.css", &[b".css".as_slice()], false)]
#[case::row_11(true, b"/webmozart/symfony/style.css.", &[b"".as_slice()], false)]
#[case::row_12(false, b"/webmozart/symfony/", &[b"ext".as_slice()], false)]
#[case::row_13(false, b"/webmozart/symfony", &[b"ext".as_slice()], false)]
#[case::row_14(false, b"/", &[b"ext".as_slice()], false)]
#[case::row_15(false, b"", &[b"ext".as_slice()], false)]
#[case::row_16(false, b"/webmozart/symfony/style.css", &[b"CSS".as_slice()], false)]
#[case::row_17(true, b"/webmozart/symfony/style.css", &[b"CSS".as_slice()], true)]
#[case::row_18(false, b"/webmozart/symfony/style.CSS", &[b"css".as_slice()], false)]
#[case::row_19(true, b"/webmozart/symfony/style.CSS", &[b"css".as_slice()], true)]
#[case::row_20(true, "/webmozart/symfony/style.ÄÖÜ".as_bytes(), &["ÄÖÜ".as_bytes()], false)]
#[case::row_21(true, b"/webmozart/symfony/style.css", &[b"ext".as_slice(), b"css".as_slice()], false)]
#[case::row_22(true, b"/webmozart/symfony/style.css", &[b".ext".as_slice(), b".css".as_slice()], false)]
#[case::row_23(true, b"/webmozart/symfony/style.css.", &[b"ext".as_slice(), b"".as_slice()], false)]
#[case::row_24(false, b"/webmozart/symfony/style.css", &[b"foo".as_slice(), b"bar".as_slice(), b"".as_slice()], false)]
#[case::row_25(false, b"/webmozart/symfony/style.css", &[b".foo".as_slice(), b".bar".as_slice(), b"".as_slice()], false)]
#[case::row_26(true, "/webmozart/symfony/style.ÄÖÜ".as_bytes(), &["äöü".as_bytes()], true)]
#[case::row_27(true, "/webmozart/symfony/style.ÄÖÜ".as_bytes(), &["äöü".as_bytes()], true)]
fn testHasExtension(
    #[case] has_extension: bool,
    #[case] path: &[u8],
    #[case] extensions: &[&[u8]],
    #[case] ignore_case: bool,
) {
    assert_eq!(
        Path::has_extension(path, extensions, ignore_case),
        has_extension
    );
}

#[rstest]
#[case::row_0(
    b"/webmozart/symfony/style.css.twig",
    b"html",
    b"/webmozart/symfony/style.css.html"
)]
#[case::row_1(
    b"/webmozart/symfony/style.css",
    b"sass",
    b"/webmozart/symfony/style.sass"
)]
#[case::row_2(
    b"/webmozart/symfony/style.css",
    b".sass",
    b"/webmozart/symfony/style.sass"
)]
#[case::row_3(b"/webmozart/symfony/style.css", b"", b"/webmozart/symfony/style.")]
#[case::row_4(
    b"/webmozart/symfony/style.css.",
    b"twig",
    b"/webmozart/symfony/style.css.twig"
)]
#[case::row_5(
    b"/webmozart/symfony/style.css.",
    b"",
    b"/webmozart/symfony/style.css."
)]
#[case::row_6(b"/webmozart/symfony/style.css", "äöü".as_bytes(), "/webmozart/symfony/style.äöü".as_bytes())]
#[case::row_7("/webmozart/symfony/style.äöü".as_bytes(), b"css", b"/webmozart/symfony/style.css")]
#[case::row_8(b"/webmozart/symfony/", b"css", b"/webmozart/symfony/")]
#[case::row_9(b"/webmozart/symfony", b"css", b"/webmozart/symfony.css")]
#[case::row_10(b"/", b"css", b"/")]
#[case::row_11(b"", b"css", b"")]
fn testChangeExtension(
    #[case] path: &[u8],
    #[case] extension: &[u8],
    #[case] path_expected: &[u8],
) {
    assert_eq!(Path::change_extension(path, extension), path_expected);
}

#[rstest]
#[case::row_0(b"/bg.png", true)]
#[case::row_1(b"bg.png", true)]
#[case::row_2(b"http://example.com/bg.png", false)]
#[case::row_3(b"http://example.com", false)]
#[case::row_4(b"", false)]
fn testIsLocal(#[case] path: &[u8], #[case] is_local: bool) {
    assert_eq!(Path::is_local(path), is_local);
}

#[rstest]
#[case::row_0(&[b"/base/path".as_slice(), b"/base/path".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_1(&[b"phar:///base/path".as_slice(), b"phar:///base/path".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_2(&[b"/base/path/".as_slice(), b"/base/path".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_3(&[b"phar:///base/path/".as_slice(), b"phar:///base/path".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_4(&[b"/base/path".as_slice(), b"/base/path/".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_5(&[b"phar:///base/path".as_slice(), b"phar:///base/path/".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_6(&[b"/base/path/sub".as_slice(), b"/base/path".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_7(&[b"phar:///base/path/sub".as_slice(), b"phar:///base/path".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_8(&[b"/base/path".as_slice(), b"/base/path/sub".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_9(&[b"phar:///base/path".as_slice(), b"phar:///base/path/sub".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_10(&[b"/base/path/di".as_slice(), b"/base/path/dir".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_11(&[b"phar:///base/path/di".as_slice(), b"phar:///base/path/dir".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_12(&[b"/base/path/dir".as_slice(), b"/base/path/di".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_13(&[b"phar:///base/path/dir".as_slice(), b"phar:///base/path/di".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_14(&[b"/first".as_slice(), b"/second".as_slice()], Some(b"/".as_slice()))]
#[case::row_15(&[b"phar:///first".as_slice(), b"phar:///second".as_slice()], Some(b"phar:///".as_slice()))]
#[case::row_16(&[b"/base/path/foo".as_slice(), b"/base/path".as_slice(), b"/base/path/bar".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_17(&[b"phar:///base/path/foo".as_slice(), b"phar:///base/path".as_slice(), b"phar:///base/path/bar".as_slice()], Some(b"phar:///base/path".as_slice()))]
#[case::row_18(&[b"/base/path/foo".as_slice(), b"/".as_slice(), b"/base/path/bar".as_slice()], Some(b"/".as_slice()))]
#[case::row_19(&[b"phar:///base/path/foo".as_slice(), b"phar:///".as_slice(), b"phar:///base/path/bar".as_slice()], Some(b"phar:///".as_slice()))]
#[case::row_20(&[b"/base/path".as_slice()], Some(b"/base/path".as_slice()))]
#[case::row_21(&[b"phar:///base/path".as_slice()], Some(b"phar:///base/path".as_slice()))]
fn testGetLongestCommonBasePath(
    #[case] paths: &[&[u8]],
    #[case] base_path: Option<&[u8]>,
) -> TestResult {
    assert_eq!(
        Path::get_longest_common_base_path_in(paths, &env())?.as_deref(),
        base_path
    );
    Ok(())
}

#[rstest]
#[case::row_0(b"/base/path", b"/base/path", true)]
#[case::row_1(b"phar:///base/path", b"phar:///base/path", true)]
#[case::row_2(b"/base/path/", b"/base/path", true)]
#[case::row_3(b"phar:///base/path/", b"phar:///base/path", true)]
#[case::row_4(b"/base/path", b"/base/path/", true)]
#[case::row_5(b"phar:///base/path", b"phar:///base/path/", true)]
#[case::row_6(b"/base/path/sub", b"/base/path", false)]
#[case::row_7(b"phar:///base/path/sub", b"phar:///base/path", false)]
#[case::row_8(b"/base/path", b"/base/path/sub", true)]
#[case::row_9(b"phar:///base/path", b"phar:///base/path/sub", true)]
#[case::row_10(b"/base/path/di", b"/base/path/dir", false)]
#[case::row_11(b"phar:///base/path/di", b"phar:///base/path/dir", false)]
#[case::row_12(b"/base/path/dir", b"/base/path/di", false)]
#[case::row_13(b"phar:///base/path/dir", b"phar:///base/path/di", false)]
#[case::row_14(b"/", b"/second", true)]
#[case::row_15(b"phar:///", b"phar:///second", true)]
#[case::row_16(b"/base/path", b"phar:///base/path", false)]
fn testIsBasePath(#[case] path: &[u8], #[case] of_path: &[u8], #[case] result: bool) -> TestResult {
    assert_eq!(Path::is_base_path_in(path, of_path, &env())?, result);
    Ok(())
}
