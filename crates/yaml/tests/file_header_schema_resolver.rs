//! `FileHeaderSchemaResolverTest`, with upstream's names, assertions and
//! provider rows.
//!
//! Upstream: symfony/yaml Tests/Schema/FileHeaderSchemaResolverTest.php

use php2rs_rustfony_yaml::schema::{FileHeaderSchemaResolver, NONE, SchemaResolverInterface};

const FILE: &str = "/project/config/routes.yaml";

fn resolve(content: &str, file: Option<&str>) -> Option<String> {
    FileHeaderSchemaResolver
        .resolve(content.as_bytes(), file.map(Into::into).as_ref())
        .map(|schema| schema.to_string())
}

/// `resolve('# $schema: '.$schema, '/project/config/routes.yaml')`.
fn resolve_header(schema: &str) -> Option<String> {
    resolve(&format!("# $schema: {schema}"), Some(FILE))
}

#[test]
fn testHeaderIsMatched() {
    for (name, content) in [
        (
            "the language server form",
            "# yaml-language-server: $schema=/schema.json\nversion: 8",
        ),
        (
            "the language server form with a colon",
            "# yaml-language-server: $schema: /schema.json\nversion: 8",
        ),
        ("the short form", "# $schema: /schema.json\nversion: 8"),
        (
            "the short form without a space after the colon",
            "# $schema:/schema.json\nversion: 8",
        ),
        (
            "below another comment",
            "# Some comment\n# $schema: /schema.json\nversion: 8",
        ),
        (
            "below a blank line",
            "\n# $schema: /schema.json\nversion: 8",
        ),
        (
            "an indented header",
            "    # $schema: /schema.json\nversion: 8",
        ),
        (
            "after a byte order mark",
            "\u{FEFF}# $schema: /schema.json\nversion: 8",
        ),
        (
            "before the document start marker",
            "# $schema: /schema.json\n---\nversion: 8",
        ),
        (
            "after the document start marker",
            "---\n# $schema: /schema.json\nversion: 8",
        ),
        (
            "on the document start marker line",
            "--- # $schema: /schema.json\nversion: 8",
        ),
        (
            "after the YAML directive",
            "%YAML 1.2\n---\n# $schema: /schema.json\nversion: 8",
        ),
    ] {
        assert_eq!(
            Some("/schema.json"),
            resolve(content, None).as_deref(),
            "{name}"
        );
    }
}

#[test]
fn testNoHeaderResolvesToNull() {
    for (name, content) in [
        ("no comment at all", "version: 8"),
        ("an unrelated comment", "# Some comment\nversion: 8"),
        // The header only applies at the top of the file, before any YAML content.
        ("below the content", "version: 8\n# $schema: /schema.json"),
        ("an empty document", ""),
        (
            "the short form with an equal sign",
            "# $schema=/schema.json\nversion: 8",
        ),
        (
            "without a space after the hash",
            "#$schema: /schema.json\nversion: 8",
        ),
        (
            "in a second document",
            "---\n---\n# $schema: /schema.json\nversion: 8",
        ),
    ] {
        assert_eq!(None, resolve(content, None), "{name}");
    }
}

#[test]
fn testNoneHeaderTurnsTheValidationOff() {
    for (name, content, file) in [
        (
            "the language server form",
            "# yaml-language-server: $schema=none\nversion: 8",
            Some(FILE),
        ),
        ("the short form", "# $schema: none\nversion: 8", Some(FILE)),
        ("in upper case", "# $schema: NONE\nversion: 8", Some(FILE)),
        ("in mixed case", "# $schema: None\nversion: 8", Some(FILE)),
        ("without a file", "# $schema: none\nversion: 8", None),
    ] {
        assert_eq!(Some(NONE), resolve(content, file).as_deref(), "{name}");
    }
}

#[track_caller]
fn assert_resolved(rows: &[(&str, &str, &str)]) {
    for (name, schema, expected) in rows {
        assert_eq!(Some(*expected), resolve_header(schema).as_deref(), "{name}");
    }
}

#[test]
fn testRelativeHeaderIsResolvedAgainstTheFile() {
    assert_resolved(&[
        ("a name", "schema.json", "/project/config/schema.json"),
        (
            "a parent",
            "../schema.json",
            "/project/config/../schema.json",
        ),
        ("none.json", "none.json", "/project/config/none.json"),
        (
            "http-",
            "http-schema.json",
            "/project/config/http-schema.json",
        ),
        ("C:", "C:schema.json", "/project/config/C:schema.json"),
    ]);
}

#[test]
fn testPercentEncodedHeaderIsDecoded() {
    assert_resolved(&[
        (
            "a relative path with spaces",
            "schema%20with%20space.json",
            "/project/config/schema with space.json",
        ),
        (
            "a relative path with a hash",
            "schema%23with%23hash.json",
            "/project/config/schema#with#hash.json",
        ),
        (
            "a relative path with a percent sign",
            "schema%25with%25percent.json",
            "/project/config/schema%with%percent.json",
        ),
        (
            "a relative path with a plus sign",
            "schema+with+plus.json",
            "/project/config/schema+with+plus.json",
        ),
        (
            "a relative path with non-ASCII characters",
            "sch%C3%A9ma.json",
            "/project/config/schéma.json",
        ),
        (
            "an absolute unix path with spaces",
            "/schema%20with%20space.json",
            "/schema with space.json",
        ),
        (
            "a url is left encoded",
            "https://example.com/schema%20with%20space.json",
            "https://example.com/schema%20with%20space.json",
        ),
    ]);
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn testHeaderIsResolvedLikeYamlLanguageServer() {
    assert_resolved(&[
        (
            "a file uri is a decoded path",
            "file:///project/schema%20with%20space.json",
            "/project/schema with space.json",
        ),
        (
            "a file uri on localhost",
            "file://localhost/project/schema.json",
            "/project/schema.json",
        ),
        (
            "a file uri with an encoded \"#\"",
            "file:///project/schema%23hash.json",
            "/project/schema#hash.json",
        ),
        (
            "a file uri with a drive letter",
            "file:///C:/project/schema.json",
            "c:/project/schema.json",
        ),
        (
            "a file uri with a relative path",
            "file:schema.json",
            "/schema.json",
        ),
        (
            "a file uri with an empty fragment",
            "file:///project/schema.json#",
            "/project/schema.json",
        ),
        (
            "a file uri with a fragment is kept as is",
            "file:///project/schema%20a.json#/definitions/a%20b",
            "file:///project/schema%20a.json#/definitions/a%20b",
        ),
        (
            "a file uri on another host is kept as is",
            "file://example.com/schema.json",
            "file://example.com/schema.json",
        ),
        (
            "a file uri is never a unc path",
            "file:////server/share/schema.json",
            "/server/share/schema.json",
        ),
        (
            "another scheme is a relative path",
            "foo://bar.json",
            "/project/config/foo://bar.json",
        ),
        (
            "a stream wrapper is a relative path",
            "phar://archive.phar/schema.json",
            "/project/config/phar://archive.phar/schema.json",
        ),
        (
            "a \"#\" starts a fragment",
            "schema.json#/definitions/foo",
            "file:///project/config/schema.json#/definitions/foo",
        ),
        (
            "a fragment after an absolute path",
            "/schema.json#/definitions/foo",
            "file:///schema.json#/definitions/foo",
        ),
        (
            "a fragment is not decoded",
            "schema%20with%20space.json#/definitions/a%20b",
            "file:///project/config/schema%20with%20space.json#/definitions/a%20b",
        ),
        (
            "an encoded \"#\" before a fragment stays in the file name",
            "schema%23hash.json#/definitions/foo",
            "file:///project/config/schema%23hash.json#/definitions/foo",
        ),
        (
            "an empty fragment is dropped",
            "schema.json#",
            "/project/config/schema.json",
        ),
        (
            "a \"#\" as first character is part of the file name",
            "#schema.json",
            "/project/config/#schema.json",
        ),
        (
            "a \"#\" as first character disables the fragment",
            "#schema.json#/definitions/a%20b",
            "/project/config/#schema.json#/definitions/a b",
        ),
        (
            "what follows a second \"#\" is dropped",
            "schema.json#/definitions/foo#bar",
            "file:///project/config/schema.json#/definitions/foo",
        ),
        (
            "an encoded leading slash is a relative path",
            "%2Fschema.json",
            "/project/config//schema.json",
        ),
    ]);
}

#[test]
fn testFragmentAfterAWindowsAbsolutePath() {
    let expected = if cfg!(windows) {
        "file:///C:/project/schema%20a.json#/definitions/foo"
    } else {
        "file:///project/config/C%3A/project/schema%20a.json#/definitions/foo"
    };
    assert_resolved(&[(
        "a drive letter",
        "C:/project/schema%20a.json#/definitions/foo",
        expected,
    )]);
}

#[test]
fn testFragmentOfARelativePathIsResolvedAgainstTheWorkingDirectory()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::current_dir()?;
    let name = directory.file_name().ok_or("no name")?.to_string_lossy();
    let cwd = String::from_utf8(php2rs_compatibility_tools::value::url::rawurlencode(
        name.as_bytes(),
    ))?;

    for (file, end) in [
        (None, "/schema.json#/definitions/foo"),
        (
            Some("config/routes.yaml"),
            "/config/schema.json#/definitions/foo",
        ),
    ] {
        let uri = resolve("# $schema: schema.json#/definitions/foo", file).ok_or("no schema")?;
        assert!(uri.starts_with("file:///"), "{uri}");
        assert!(uri.ends_with(&format!("/{cwd}{end}")), "{uri}");
    }
    Ok(())
}

#[test]
fn testWindowsAbsolutePathIsAbsoluteOnlyOnWindows() {
    for (name, schema, path) in [
        (
            "a drive letter and a slash",
            "C:/project/schema.json",
            "C:/project/schema.json",
        ),
        (
            "a drive letter and a backslash",
            r"C:\project\schema.json",
            r"C:\project\schema.json",
        ),
        (
            "a lowercase drive letter",
            "c:/project/schema.json",
            "c:/project/schema.json",
        ),
        (
            "a leading backslash",
            r"\project\schema.json",
            r"\project\schema.json",
        ),
        (
            "a drive letter and an encoded space",
            "C:/schema%20with%20space.json",
            "C:/schema with space.json",
        ),
    ] {
        let expected = if cfg!(windows) {
            path.to_owned()
        } else {
            format!("/project/config/{path}")
        };
        assert_eq!(Some(expected), resolve_header(schema), "{name}");
    }
}

#[test]
fn testNonRelativeHeaderIsKeptAsIs() {
    for (name, schema) in [
        ("a unix absolute path", "/schema.json"),
        ("a url", "https://example.com/schema.json"),
        ("a http url", "http://example.com/schema.json"),
    ] {
        assert_resolved(&[(name, schema, schema)]);
    }
}

#[test]
fn testHeaderIsNotResolvedWithoutAFile() {
    assert_eq!(
        Some("schema.json"),
        resolve("# $schema: schema.json", None).as_deref()
    );
}
