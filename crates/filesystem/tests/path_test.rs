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

/// `provideGetDirectoryTests()` (the rows for `DIRECTORY_SEPARATOR` `/`).
const GET_DIRECTORY: &[(&str, &str)] = &[
    ("/webmozart/symfony/style.css", "/webmozart/symfony"),
    ("/webmozart/symfony", "/webmozart"),
    ("/webmozart", "/"),
    ("/", "/"),
    ("", ""),
    (
        "phar:///webmozart/symfony/style.css",
        "phar:///webmozart/symfony",
    ),
    ("phar:///webmozart/symfony", "phar:///webmozart"),
    ("phar:///webmozart", "phar:///"),
    ("phar:///", "phar:///"),
    ("webmozart/symfony/style.css", "webmozart/symfony"),
    ("webmozart/symfony", "webmozart"),
    ("webmozart", ""),
    ("/webmozart/./symfony/style.css", "/webmozart/symfony"),
    ("/webmozart/../symfony/style.css", "/symfony"),
    ("/webmozart/./../symfony/style.css", "/symfony"),
    ("/webmozart/.././symfony/style.css", "/symfony"),
    ("/webmozart/../../symfony/style.css", "/symfony"),
    ("/.", "/"),
    ("/..", "/"),
];

#[test]
fn testGetDirectory() -> TestResult {
    for &(path, directory) in GET_DIRECTORY {
        assert_eq!(
            directory.as_bytes(),
            Path::get_directory_in(path.as_bytes(), &env())?,
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn testGetFilenameWithoutExtension() {
    let rows: &[(&str, Option<&str>, &str)] = &[
        ("/webmozart/symfony/style.css.twig", None, "style.css"),
        ("/webmozart/symfony/style.css.", None, "style.css"),
        ("/webmozart/symfony/style.css", None, "style"),
        ("/webmozart/symfony/.style.css", None, ".style"),
        ("/webmozart/symfony/", None, "symfony"),
        ("/webmozart/symfony", None, "symfony"),
        ("/", None, ""),
        ("", None, ""),
        ("/webmozart/symfony/style.css", Some("css"), "style"),
        ("/webmozart/symfony/style.css", Some(".css"), "style"),
        ("/webmozart/symfony/style.css", Some("twig"), "style.css"),
        ("/webmozart/symfony/style.css", Some(".twig"), "style.css"),
        ("/webmozart/symfony/style.css", Some(""), "style.css"),
        ("/webmozart/symfony/style.css.", Some(""), "style.css"),
        ("/webmozart/symfony/style.css.", Some("."), "style.css"),
        ("/webmozart/symfony/style.css.", Some(".css"), "style.css"),
        ("/webmozart/symfony/.style.css", Some("css"), ".style"),
        ("/webmozart/symfony/.style.css", Some(".css"), ".style"),
    ];
    for &(path, extension, filename) in rows {
        assert_eq!(
            filename.as_bytes(),
            Path::get_filename_without_extension(path.as_bytes(), extension.map(str::as_bytes)),
            "{path} {extension:?}"
        );
    }
}

#[test]
fn testGetExtension() {
    let rows: &[(&str, bool, &str)] = &[
        ("/webmozart/symfony/style.css.twig", false, "twig"),
        ("/webmozart/symfony/style.css", false, "css"),
        ("/webmozart/symfony/style.css.", false, ""),
        ("/webmozart/symfony/", false, ""),
        ("/webmozart/symfony", false, ""),
        ("/", false, ""),
        ("", false, ""),
        ("/webmozart/symfony/style.CSS", false, "CSS"),
        ("/webmozart/symfony/style.CSS", true, "css"),
        ("/webmozart/symfony/style.ÄÖÜ", false, "ÄÖÜ"),
        ("/webmozart/symfony/style.ÄÖÜ", true, "äöü"),
    ];
    for &(path, force_lower_case, extension) in rows {
        assert_eq!(
            extension.as_bytes(),
            Path::get_extension(path.as_bytes(), force_lower_case),
            "{path}"
        );
    }
}

#[test]
fn testHasExtension() {
    let rows: &[(bool, &str, Option<&[&str]>, bool)] = &[
        (true, "/webmozart/symfony/style.css.twig", None, false),
        (true, "/webmozart/symfony/style.css", None, false),
        (false, "/webmozart/symfony/style.css.", None, false),
        (false, "/webmozart/symfony/", None, false),
        (false, "/webmozart/symfony", None, false),
        (false, "/", None, false),
        (false, "", None, false),
        (
            true,
            "/webmozart/symfony/style.css.twig",
            Some(&["twig"]),
            false,
        ),
        (
            false,
            "/webmozart/symfony/style.css.twig",
            Some(&["css"]),
            false,
        ),
        (true, "/webmozart/symfony/style.css", Some(&["css"]), false),
        (true, "/webmozart/symfony/style.css", Some(&[".css"]), false),
        (true, "/webmozart/symfony/style.css.", Some(&[""]), false),
        (false, "/webmozart/symfony/", Some(&["ext"]), false),
        (false, "/webmozart/symfony", Some(&["ext"]), false),
        (false, "/", Some(&["ext"]), false),
        (false, "", Some(&["ext"]), false),
        (false, "/webmozart/symfony/style.css", Some(&["CSS"]), false),
        (true, "/webmozart/symfony/style.css", Some(&["CSS"]), true),
        (false, "/webmozart/symfony/style.CSS", Some(&["css"]), false),
        (true, "/webmozart/symfony/style.CSS", Some(&["css"]), true),
        (true, "/webmozart/symfony/style.ÄÖÜ", Some(&["ÄÖÜ"]), false),
        (
            true,
            "/webmozart/symfony/style.css",
            Some(&["ext", "css"]),
            false,
        ),
        (
            true,
            "/webmozart/symfony/style.css",
            Some(&[".ext", ".css"]),
            false,
        ),
        (
            true,
            "/webmozart/symfony/style.css.",
            Some(&["ext", ""]),
            false,
        ),
        (
            false,
            "/webmozart/symfony/style.css",
            Some(&["foo", "bar", ""]),
            false,
        ),
        (
            false,
            "/webmozart/symfony/style.css",
            Some(&[".foo", ".bar", ""]),
            false,
        ),
        // This can only be tested, when mbstring is installed
        (true, "/webmozart/symfony/style.ÄÖÜ", Some(&["äöü"]), true),
        (true, "/webmozart/symfony/style.ÄÖÜ", Some(&["äöü"]), true),
    ];
    for &(has_extension, path, extensions, ignore_case) in rows {
        let extensions: Option<Vec<&[u8]>> =
            extensions.map(|e| e.iter().map(|e| e.as_bytes()).collect());
        assert_eq!(
            has_extension,
            Path::has_extension(path.as_bytes(), extensions.as_deref(), ignore_case),
            "{path} {extensions:?} {ignore_case}"
        );
    }
}

#[test]
fn testChangeExtension() {
    let rows: &[(&str, &str, &str)] = &[
        (
            "/webmozart/symfony/style.css.twig",
            "html",
            "/webmozart/symfony/style.css.html",
        ),
        (
            "/webmozart/symfony/style.css",
            "sass",
            "/webmozart/symfony/style.sass",
        ),
        (
            "/webmozart/symfony/style.css",
            ".sass",
            "/webmozart/symfony/style.sass",
        ),
        (
            "/webmozart/symfony/style.css",
            "",
            "/webmozart/symfony/style.",
        ),
        (
            "/webmozart/symfony/style.css.",
            "twig",
            "/webmozart/symfony/style.css.twig",
        ),
        (
            "/webmozart/symfony/style.css.",
            "",
            "/webmozart/symfony/style.css.",
        ),
        (
            "/webmozart/symfony/style.css",
            "äöü",
            "/webmozart/symfony/style.äöü",
        ),
        (
            "/webmozart/symfony/style.äöü",
            "css",
            "/webmozart/symfony/style.css",
        ),
        ("/webmozart/symfony/", "css", "/webmozart/symfony/"),
        ("/webmozart/symfony", "css", "/webmozart/symfony.css"),
        ("/", "css", "/"),
        ("", "css", ""),
    ];
    for &(path, extension, expected) in rows {
        assert_eq!(
            expected.as_bytes(),
            Path::change_extension(path.as_bytes(), extension.as_bytes()),
            "{path} {extension}"
        );
    }
}

#[test]
fn testIsLocal() {
    for (path, is_local) in [
        ("/bg.png", true),
        ("bg.png", true),
        ("http://example.com/bg.png", false),
        ("http://example.com", false),
        ("", false),
    ] {
        assert_eq!(is_local, Path::is_local(path.as_bytes()), "{path}");
    }
}

/// `provideGetLongestCommonBasePathTests()` (the rows for
/// `DIRECTORY_SEPARATOR` `/`).
const LONGEST_COMMON_BASE_PATH: &[(&[&str], Option<&str>)] = &[
    // same paths
    (&["/base/path", "/base/path"], Some("/base/path")),
    (
        &["phar:///base/path", "phar:///base/path"],
        Some("phar:///base/path"),
    ),
    // trailing slash
    (&["/base/path/", "/base/path"], Some("/base/path")),
    (
        &["phar:///base/path/", "phar:///base/path"],
        Some("phar:///base/path"),
    ),
    (&["/base/path", "/base/path/"], Some("/base/path")),
    (
        &["phar:///base/path", "phar:///base/path/"],
        Some("phar:///base/path"),
    ),
    // first in second
    (&["/base/path/sub", "/base/path"], Some("/base/path")),
    (
        &["phar:///base/path/sub", "phar:///base/path"],
        Some("phar:///base/path"),
    ),
    // second in first
    (&["/base/path", "/base/path/sub"], Some("/base/path")),
    (
        &["phar:///base/path", "phar:///base/path/sub"],
        Some("phar:///base/path"),
    ),
    // first is prefix
    (&["/base/path/di", "/base/path/dir"], Some("/base/path")),
    (
        &["phar:///base/path/di", "phar:///base/path/dir"],
        Some("phar:///base/path"),
    ),
    // second is prefix
    (&["/base/path/dir", "/base/path/di"], Some("/base/path")),
    (
        &["phar:///base/path/dir", "phar:///base/path/di"],
        Some("phar:///base/path"),
    ),
    // root is common base path
    (&["/first", "/second"], Some("/")),
    (&["phar:///first", "phar:///second"], Some("phar:///")),
    // three paths
    (
        &["/base/path/foo", "/base/path", "/base/path/bar"],
        Some("/base/path"),
    ),
    (
        &[
            "phar:///base/path/foo",
            "phar:///base/path",
            "phar:///base/path/bar",
        ],
        Some("phar:///base/path"),
    ),
    // three paths with root
    (&["/base/path/foo", "/", "/base/path/bar"], Some("/")),
    (
        &["phar:///base/path/foo", "phar:///", "phar:///base/path/bar"],
        Some("phar:///"),
    ),
    // only one path
    (&["/base/path"], Some("/base/path")),
    (&["phar:///base/path"], Some("phar:///base/path")),
];

#[test]
fn testGetLongestCommonBasePath() -> TestResult {
    for &(paths, base_path) in LONGEST_COMMON_BASE_PATH {
        let paths: Vec<&[u8]> = paths.iter().map(|p| p.as_bytes()).collect();
        assert_eq!(
            base_path.map(|b| b.as_bytes().to_vec()),
            Path::get_longest_common_base_path_in(&paths, &env())?,
            "{paths:?}"
        );
    }
    Ok(())
}

/// `provideIsBasePathTests()` (the rows for `DIRECTORY_SEPARATOR` `/`).
const IS_BASE_PATH: &[(&str, &str, bool)] = &[
    // same paths
    ("/base/path", "/base/path", true),
    ("phar:///base/path", "phar:///base/path", true),
    // trailing slash
    ("/base/path/", "/base/path", true),
    ("phar:///base/path/", "phar:///base/path", true),
    ("/base/path", "/base/path/", true),
    ("phar:///base/path", "phar:///base/path/", true),
    // first in second
    ("/base/path/sub", "/base/path", false),
    ("phar:///base/path/sub", "phar:///base/path", false),
    // second in first
    ("/base/path", "/base/path/sub", true),
    ("phar:///base/path", "phar:///base/path/sub", true),
    // first is prefix
    ("/base/path/di", "/base/path/dir", false),
    ("phar:///base/path/di", "phar:///base/path/dir", false),
    // second is prefix
    ("/base/path/dir", "/base/path/di", false),
    ("phar:///base/path/dir", "phar:///base/path/di", false),
    // root
    ("/", "/second", true),
    ("phar:///", "phar:///second", true),
    // different schemes
    ("/base/path", "phar:///base/path", false),
];

#[test]
fn testIsBasePath() -> TestResult {
    for &(path, of_path, result) in IS_BASE_PATH {
        assert_eq!(
            result,
            Path::is_base_path_in(path.as_bytes(), of_path.as_bytes(), &env())?,
            "{path} {of_path}"
        );
    }
    Ok(())
}
