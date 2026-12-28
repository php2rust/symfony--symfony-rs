//! PropertyPathTest.php at symfony/property-access. Names and assertions
//! are PHPUnit's. PHP's copy constructor (`new PropertyPath($path)`) is
//! `clone()`.
//!
//! Upstream: symfony/property-access Tests/PropertyPathTest.php

use php2rs_rustfony_property_access::exception::Class;
use php2rs_rustfony_property_access::{Error, PropertyPath, PropertyPathInterface};
use rstest::rstest;

fn expect_class<T: std::fmt::Debug>(result: Result<T, Error>, class: &Class) {
    match result {
        Err(e) => assert!(e.is_a(&class.name()), "{e} is not a {}", class.name()),
        Ok(v) => panic!("expected {}, got {v:?}", class.name()),
    }
}

fn path(path: &str) -> PropertyPath {
    PropertyPath::new(path).unwrap()
}

#[test]
fn testToString() {
    let path = path("reference.traversable[index].property");

    assert_eq!("reference.traversable[index].property", path.to_string());
}

#[test]
fn testDotIsRequiredBeforeProperty() {
    expect_class(
        PropertyPath::new("[index]property"),
        &Class::InvalidPropertyPath,
    );
}

#[test]
fn testDotCannotBePresentAtTheBeginning() {
    expect_class(PropertyPath::new(".property"), &Class::InvalidPropertyPath);
}

fn provide_paths_containing_unexpected_characters() -> [&'static str; 7] {
    [
        "property.",
        "property.[",
        "property..",
        "property[",
        "property[[",
        "property[.",
        "property[]",
    ]
}

#[test]
fn testUnexpectedCharacters() {
    for path in provide_paths_containing_unexpected_characters() {
        expect_class(PropertyPath::new(path), &Class::InvalidPropertyPath);
    }
}

#[test]
fn testPathCannotBeEmpty() {
    expect_class(PropertyPath::new(""), &Class::InvalidPropertyPath);
}

#[test]
fn testZeroIsValidPropertyPath() {
    let property_path = path("0");

    assert_eq!("0", property_path.to_string());
}

#[test]
fn testGetParentWithDot() {
    let property_path = path("grandpa.parent.child");

    assert_eq!(Some(path("grandpa.parent")), property_path.parent());
}

#[test]
fn testGetElementsWithEscapedDot() {
    let property_path = path(r"grandpa\.parent.child");

    assert_eq!(
        vec!["grandpa.parent", "child"],
        property_path.get_elements()
    );
}

#[test]
fn testGetElementsWithEscapedArray() {
    let property_path = path(r"grandpa\[parent][child]");

    assert_eq!(
        vec!["grandpa[parent]", "child"],
        property_path.get_elements()
    );
}

#[test]
fn testGetElementsWithDoubleEscapedDot() {
    let property_path = path(r"grandpa\\.par\ent.\\child");

    assert_eq!(
        vec![r"grandpa\", r"par\ent", r"\\child"],
        property_path.get_elements()
    );
}

#[test]
fn testGetElementsWithDoubleEscapedArray() {
    let property_path = path(r"grandpa\\[par\ent][\\child]");

    assert_eq!(
        vec![r"grandpa\", r"par\ent", r"\\child"],
        property_path.get_elements()
    );
}

#[test]
fn testGetParentWithIndex() {
    let property_path = path("grandpa.parent[child]");

    assert_eq!(Some(path("grandpa.parent")), property_path.parent());
}

#[test]
fn testGetParentWhenThereIsNoParent() {
    let property_path = path("path");

    assert!(property_path.get_parent().is_none());
}

#[test]
fn testCopyConstructor() {
    let property_path = path("grandpa.parent[child]");
    let copy = property_path.clone();

    assert_eq!(property_path, copy);
}

#[test]
fn testGetElement() {
    let property_path = path("grandpa.parent[child]");

    assert_eq!("child", property_path.get_element(2).unwrap());
}

#[test]
fn testGetElementDoesNotAcceptInvalidIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.get_element(3), &Class::OutOfBounds);
}

#[test]
fn testGetElementDoesNotAcceptNegativeIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.get_element(-1), &Class::OutOfBounds);
}

#[test]
fn testIsProperty() {
    let property_path = path("grandpa.parent[child]");

    assert!(property_path.is_property(1).unwrap());
    assert!(!property_path.is_property(2).unwrap());
}

#[test]
fn testIsPropertyDoesNotAcceptInvalidIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.is_property(3), &Class::OutOfBounds);
}

#[test]
fn testIsPropertyDoesNotAcceptNegativeIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.is_property(-1), &Class::OutOfBounds);
}

#[test]
fn testIsIndex() {
    let property_path = path("grandpa.parent[child]");

    assert!(!property_path.is_index(1).unwrap());
    assert!(property_path.is_index(2).unwrap());
}

#[test]
fn testIsIndexDoesNotAcceptInvalidIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.is_index(3), &Class::OutOfBounds);
}

#[test]
fn testIsIndexDoesNotAcceptNegativeIndices() {
    let property_path = path("grandpa.parent[child]");

    expect_class(property_path.is_index(-1), &Class::OutOfBounds);
}

fn provide_append_paths() -> [(&'static str, &'static str, &'static str, &'static str); 11] {
    [
        (
            "foo",
            "",
            "foo",
            "It returns the basePath if subPath is empty",
        ),
        (
            "",
            "bar",
            "bar",
            "It returns the subPath if basePath is empty",
        ),
        (
            "",
            "",
            "",
            "It returns an empty string when both paths are empty",
        ),
        (
            "foo",
            "bar",
            "foo.bar",
            "It appends the subPath to the basePath",
        ),
        (
            "foo",
            "[bar]",
            "foo[bar]",
            "It does not include the dot separator if subPath uses the array notation",
        ),
        (
            "",
            "[bar]",
            "[bar]",
            "It returns the bracketed subPath when basePath is empty",
        ),
        (
            "foo[0]",
            "[1]",
            "foo[0][1]",
            "It chains bracketed segments without a dot separator",
        ),
        (
            "foo[0]",
            "bar",
            "foo[0].bar",
            "It joins a property after a bracketed segment with a dot",
        ),
        (
            "foo",
            r"\[bar]",
            r"foo.\[bar]",
            "It treats an escaped opening bracket as a property and uses the dot separator",
        ),
        ("0", "bar", "0.bar", "Leading zeros are kept."),
        ("0", "1", "0.1", "Leading zeros are kept on subPath too."),
    ]
}

#[test]
fn testAppend() {
    for (base_path, sub_path, expected_path, message) in provide_append_paths() {
        assert_eq!(
            expected_path,
            PropertyPath::append(base_path, sub_path),
            "{message}"
        );
    }
}

#[test]
fn testUnexpectedTokenPosition() {
    let error = PropertyPath::new("foo.bar[baz]qux").unwrap_err();
    assert!(error.is_a(&Class::InvalidPropertyPath.name()));
    assert_eq!(
        "Could not parse property path \"foo.bar[baz]qux\". Unexpected token \"q\" at position 12.",
        error.message
    );
}

#[test]
fn testLineFeedsAreParsedLikeOtherCharacters() {
    assert_eq!(
        vec!["foo", "bar\nbaz", "qux\nquux"],
        path("foo.bar\nbaz[qux\nquux]").get_elements()
    );
}

#[rstest]
#[case(r"root.first\.name", "root")]
#[case(r"root.first\[name]", "root")]
#[case(r"root[first\.name]", "root")]
#[case(r"root[first\[name]", "root")]
#[case(r"root?.child[first\.name?]", "root?.child")]
#[case(r"root[first\.name].child\.name", r"root[first\.name]")]
#[case(r"[root][first\.name]", "[root]")]
/// Upstream also asks a copy, which is a `clone()` here.
fn testGetParentWithEscapedElements(#[case] property_path: &str, #[case] parent: &str) {
    let property_path = path(property_path);

    assert_eq!(Some(path(parent)), property_path.parent());
}

#[test]
fn testGetParentOfParentWithEscapedElements() {
    let property_path = path(r"root[first\.name].child\[name]");

    assert_eq!(
        Some(path("root")),
        property_path.parent().and_then(|parent| parent.parent())
    );
}
