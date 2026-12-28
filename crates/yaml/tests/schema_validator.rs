//! `SchemaValidatorTest`, with upstream's names, assertions and provider
//! rows. `NAN` stands for upstream's PHP resource in
//! testUnencodableDataThrowsRuntimeException: data that is not JSON.
//!
//! Upstream: symfony/yaml Tests/Schema/SchemaValidatorTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface, Violation};
use php2rs_rustfony_yaml::{Environment, Flags, Parser, SchemaError};
use serde_json::{Value as Json, json};

type R = Result<(), Box<dyn std::error::Error>>;

const FOO_UNIT_ENUM: &str = r"Symfony\Component\Yaml\Tests\Fixtures\FooUnitEnum";
const FOO_BACKED_ENUM: &str = r"Symfony\Component\Yaml\Tests\Fixtures\FooBackedEnum";

/// A directory of the test's files, deleted at its end.
struct Files(PathBuf);

impl Files {
    fn new(suffix: &str) -> std::io::Result<Self> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("sf-schema-{}-{n}{suffix}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&directory)?;
        Ok(Self(directory))
    }

    fn create(&self, name: &str, content: &Json) -> std::io::Result<String> {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content.to_string())?;
        Ok(path.to_string_lossy().replace('\\', "/"))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `createSchema()`.
fn schema() -> Json {
    object(&json!({
        "name": {"type": "string"},
        "version": {"type": "integer"},
    }))
}

fn object(properties: &Json) -> Json {
    json!({"type": "object", "properties": properties})
}

/// `Yaml::parse($content, $flags)`.
fn parse(content: &str, flags: Flags) -> Result<Value, Box<dyn std::error::Error>> {
    let mut environment = Environment::new();
    environment.constants.define_enum(
        FOO_UNIT_ENUM,
        vec![EnumCase::new(FOO_UNIT_ENUM, "BAR", None)],
    );
    environment.constants.define_enum(
        FOO_BACKED_ENUM,
        vec![EnumCase::new(FOO_BACKED_ENUM, "BAR", Some("bar".into()))],
    );
    Ok(Parser::with_environment(Arc::new(environment)).parse(content.as_bytes(), flags)?)
}

fn validate(content: &str, schema: &str) -> Result<Vec<Violation>, Box<dyn std::error::Error>> {
    let data = parse(content, Flags::NONE)?;
    SchemaValidator::new()
        .validate(&data, &schema.into(), Some(content.as_bytes()))
        .map_err(|e| e.message().to_owned().into())
}

/// The lines of the errors of the content against the schema.
#[track_caller]
fn assert_lines(expected: &[i64], content: &str, schema: &Json) {
    let lines = Files::new("")
        .and_then(|files| {
            files
                .create("schema.json", schema)
                .map(|path| (files, path))
        })
        .map_err(Into::into)
        .and_then(|(_files, path)| validate(content, &path))
        .map(|errors| errors.iter().map(|e| e.line).collect::<Vec<_>>());
    assert!(
        matches!(&lines, Ok(lines) if lines == expected),
        "{lines:?} is not {expected:?}"
    );
}

#[test]
fn testValidDataReturnsNoError() {
    assert_lines(&[], "name: Symfony\nversion: 8", &schema());
}

#[test]
fn testInvalidDataReturnsErrors() {
    assert_lines(&[1], "version: not-an-integer", &schema());
}

#[test]
fn testErrorsHaveNoLineWithoutContent() -> R {
    let files = Files::new("")?;
    let path = files.create("schema.json", &schema())?;
    let data = parse("version: not-an-integer", Flags::NONE)?;

    let errors = SchemaValidator::new()
        .validate(&data, &path.into(), None)
        .map_err(|e| e.message().to_owned())?;

    assert_eq!(Some(0), errors.first().map(|e| e.line));
    Ok(())
}

const DIRECTORY_NAMES: [&str; 5] = [" with space", "#hash", "%percent", "%20", "-é"];

#[test]
fn testSchemaPathIsEncodedAsFileUri() -> R {
    for name in DIRECTORY_NAMES {
        let files = Files::new(name)?;
        let path = files.create(
            "schema.json",
            &object(&json!({"version": {"type": "integer"}})),
        )?;
        let errors = validate("version: not-an-integer", &path)?;

        assert_eq!(1, errors.len(), "{name}");
        assert_eq!(1, errors[0].line, "{name}");
    }
    Ok(())
}

#[test]
fn testRelativeReferenceIsResolvedAgainstTheSchemaFile() -> R {
    for name in DIRECTORY_NAMES {
        let files = Files::new(name)?;
        let path = files.create(
            "schema.json",
            &object(&json!({"version": {"$ref": "version.json"}})),
        )?;
        files.create("version.json", &json!({"type": "integer"}))?;
        let errors = validate("version: not-an-integer", &path)?;

        assert_eq!(1, errors.len(), "{name}");
        assert_eq!(1, errors[0].line, "{name}");
    }
    Ok(())
}

#[test]
fn testRelativeReferenceIsResolvedAgainstAFileUriSchema() -> R {
    for prefix in ["file:///", "file://localhost/", "file://LOCALHOST/"] {
        let files = Files::new("")?;
        files.create("version.json", &json!({"type": "integer"}))?;
        let path = files.create(
            "schema.json",
            &object(&json!({"version": {"$ref": "version.json"}})),
        )?;
        let uri = format!("{prefix}{}", path.trim_start_matches('/'));
        let errors = validate("version: not-an-integer", &uri)?;

        assert_eq!(1, errors.len(), "{prefix}");
        assert_eq!(1, errors[0].line, "{prefix}");
    }
    Ok(())
}

/// The message of the `RuntimeException`.
fn runtime_error(content: &str, schema: &str) -> Result<String, Box<dyn std::error::Error>> {
    let data = parse(content, Flags::NONE)?;
    match SchemaValidator::new().validate(&data, &schema.into(), Some(content.as_bytes())) {
        Err(SchemaError::Runtime(message)) => Ok(message),
        other => Err(format!("expected a RuntimeException, got {other:?}").into()),
    }
}

#[test]
fn testNonLocalReferenceIsNotResolved() -> R {
    for (name, reference) in [
        ("a remote url", "https://example.com/version.json"),
        ("a file uri with a host", "file://example.com%s"),
        ("a stream wrapper behind the file scheme", "file:file://%s"),
    ] {
        let files = Files::new("")?;
        let version = files.create("version.json", &json!({"type": "integer"}))?;
        let reference = reference.replace("%s", &format!("/{}", version.trim_start_matches('/')));
        let path = files.create(
            "schema.json",
            &object(&json!({"version": {"$ref": reference}})),
        )?;

        let message = runtime_error("version: not-an-integer", &path)?;
        assert!(
            message.contains("Unresolved reference"),
            "{name}: {message}"
        );
    }
    Ok(())
}

#[test]
fn testErrorLineIsResolvedFromNestedKey() {
    assert_lines(
        &[2],
        "parent:\n    child: not-an-integer",
        &object(&json!({"parent": object(&json!({"child": {"type": "integer"}}))})),
    );
}

#[test]
fn testErrorLineSkipsSameKeyNestedDeeper() {
    assert_lines(
        &[4],
        "second:\n    other:\n        target: 1\n    target: not-an-integer",
        &object(&json!({
            "second": object(&json!({
                "other": object(&json!({"target": {"type": "integer"}})),
                "target": {"type": "integer"},
            })),
        })),
    );
}

#[test]
fn testErrorLineDoesNotLeaveTheParentBlock() {
    // The invalid value sits in a flow mapping; the same key exists later in another block.
    let target = object(&json!({"target": {"type": "string"}}));
    assert_lines(
        &[1],
        "first: { target: 1 }\nsecond:\n    target: not-an-integer",
        &object(&json!({"first": target, "second": target})),
    );
}

/// A list of objects whose `name` is an integer, under the key.
fn list_of_names(key: &str) -> Json {
    object(&json!({
        key: {"type": "array", "items": object(&json!({"name": {"type": "integer"}}))},
    }))
}

#[test]
fn testErrorLineFollowsSequenceIndices() {
    assert_lines(
        &[3],
        "items:\n    - name: 1\n    - name: not-an-integer\n    - name: 3",
        &list_of_names("items"),
    );
}

#[test]
fn testErrorLineWithSequenceItemsAtTheKeyIndentation() {
    assert_lines(
        &[3],
        "list:\n- name: 1\n- name: not-an-integer",
        &list_of_names("list"),
    );
}

#[test]
fn testErrorLineWithSequenceItemOnItsOwnLine() {
    assert_lines(
        &[3],
        "list:\n    -\n        name: not-an-integer",
        &list_of_names("list"),
    );
}

#[test]
fn testErrorLineFollowsNestedSequences() {
    assert_lines(
        &[3],
        "matrix:\n    - - 1\n      - not-an-integer",
        &object(&json!({
            "matrix": {
                "type": "array",
                "items": {"type": "array", "items": {"type": "integer"}},
            },
        })),
    );
}

#[test]
fn testErrorLineForMissingKeyReportsTheOwningBlock() {
    // "resource" is missing from "router" but present in "session": the line of the
    // node the violation belongs to must be reported, not the one of the other block.
    assert_lines(
        &[1],
        "router:\n    utf8: true\nsession:\n    resource: bar",
        &object(&json!({
            "router": {"type": "object", "required": ["resource"]},
            "session": {"type": "object"},
        })),
    );
}

/// Integers under any name, under the key.
fn map_of_integers(key: &str) -> Json {
    object(&json!({
        key: {"type": "object", "additionalProperties": {"type": "integer"}},
    }))
}

#[test]
fn testErrorLineForDigitMappingKey() {
    assert_lines(
        &[2],
        "codes:\n    404: not-an-integer",
        &map_of_integers("codes"),
    );
}

#[test]
fn testErrorLineForKeyContainingDots() {
    assert_lines(
        &[3],
        "hosts:\n    example.com: 1\n    other.org: not-an-integer",
        &map_of_integers("hosts"),
    );
}

#[test]
fn testPureEnumCasesAndBinaryDataAreValidated() -> R {
    let case = format!("!php/enum {FOO_UNIT_ENUM}::BAR");
    let files = Files::new("")?;
    let path = files.create(
        "schema.json",
        &object(&json!({
            "enum": {"const": case},
            "const": {"const": case},
            "backed": {"const": "bar"},
            "binary": {"const": "8PDw8A=="},
            "list": {"const": [case, "8PDw8A=="]},
        })),
    )?;
    let content = format!(
        "enum: !php/enum {FOO_UNIT_ENUM}::BAR
const: !php/const {FOO_UNIT_ENUM}::BAR
backed: !php/enum {FOO_BACKED_ENUM}::BAR
binary: !!binary 8PDw8A==
list: [!php/enum {FOO_UNIT_ENUM}::BAR, !!binary 8PDw8A==]"
    );

    for flags in [Flags::NONE, Flags::PARSE_OBJECT_FOR_MAP] {
        let data = parse(&content, Flags::PARSE_CONSTANT | flags)?;
        let errors = SchemaValidator::new()
            .validate(&data, &path.as_str().into(), Some(content.as_bytes()))
            .map_err(|e| e.message().to_owned())?;
        assert!(errors.is_empty(), "{errors:?}");
    }
    Ok(())
}

#[test]
fn testUnencodableDataThrowsRuntimeException() -> R {
    // Encoding such a value to JSON fails, and the data must not be silently validated as null.
    let files = Files::new("")?;
    let path = files.create("schema.json", &schema())?;
    let data = Value::Array(php_array!["name" => f64::NAN]);

    match SchemaValidator::new().validate(&data, &path.into(), None) {
        Err(SchemaError::Runtime(message)) => {
            assert!(message.contains("Unable to convert the content to JSON"));
        }
        other => panic!("expected a RuntimeException, got {other:?}"),
    }
    Ok(())
}

#[test]
fn testValueUnderACustomTagIsValidated() -> R {
    let files = Files::new("")?;
    let path = files.create(
        "schema.json",
        &object(&json!({
            "package": {"type": "object"},
            "versions": {"type": "array", "items": {"type": "integer"}},
        })),
    )?;
    let validator = SchemaValidator::new();

    for flags in [Flags::NONE, Flags::PARSE_OBJECT_FOR_MAP] {
        let validate = |content: &str| -> Result<Vec<Violation>, Box<dyn std::error::Error>> {
            let data = parse(content, Flags::PARSE_CUSTOM_TAGS | flags)?;
            validator
                .validate(&data, &path.as_str().into(), Some(content.as_bytes()))
                .map_err(|e| e.message().to_owned().into())
        };

        let errors = validate(
            "package: !package {name: symfony}\nversions: !list\n    - 7\n    - !version 8",
        )?;
        assert!(errors.is_empty(), "{errors:?}");

        let errors = validate(
            "package: !package {name: symfony}\nversions: !list\n    - 7\n    - !version eight",
        )?;
        assert_eq!(1, errors.len());
        assert!(errors[0].message.starts_with("versions.1: "));
        assert_eq!(4, errors[0].line);
    }
    Ok(())
}

#[test]
fn testUnresolvableSchemaThrowsRuntimeException() -> R {
    for schema in ["/nonexistent/schema.json", "a\0b.json"] {
        runtime_error("version: 8", schema)?;
    }
    Ok(())
}

#[test]
fn testAllViolationsAreReported() {
    assert_lines(&[1, 2], "name: 8\nversion: not-an-integer", &schema());
}

#[test]
fn testLocalPathWithASchemeSeparatorIsNotRemote() -> R {
    if cfg!(windows) {
        eprintln!("skipped: A colon is not allowed in a file name on Windows.");
        return Ok(());
    }
    let files = Files::new("")?;
    let path = files.create(
        "foo:/schema.json",
        &object(&json!({"version": {"type": "integer"}})),
    )?;

    // As for editors, only "file:", "http://" and "https://" locations are URLs.
    let errors = validate("version: not-an-integer", &path.replace("foo:/", "foo://"))?;

    assert_eq!(1, errors.len());
    Ok(())
}

#[test]
fn testRemoteSchemaIsRejected() -> R {
    // A remote schema is never fetched over the network while linting.
    let message = runtime_error("version: 8", "https://example.com/schema.json")?;
    assert!(message.contains("only local schema files are supported"));
    Ok(())
}
