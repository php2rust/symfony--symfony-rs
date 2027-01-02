//! PropertyPathBuilderTest.php at symfony/property-access. Names and
//! assertions are PHPUnit's; each test builds its own builder (PHPUnit's
//! `setUp()`).
//!
//! Upstream: symfony/property-access Tests/PropertyPathBuilderTest.php

use php2rs_rustfony_property_access::exception::Class;
use php2rs_rustfony_property_access::{
    Error, PathArg, PropertyPath, PropertyPathBuilder, PropertyPathInterface,
};

const PREFIX: &str = "old1[old2].old3[old4][old5].old6";

fn set_up() -> PropertyPathBuilder {
    PropertyPathBuilder::new(Some(PathArg::Path(&path(PREFIX)))).unwrap()
}

fn path(path: &str) -> PropertyPath {
    PropertyPath::new(path).unwrap()
}

fn built(builder: &PropertyPathBuilder) -> Option<PropertyPath> {
    builder.get_property_path().unwrap()
}

fn expect_out_of_bounds(result: Result<(), Error>) {
    match result {
        Err(e) => assert!(e.is_a("OutOfBoundsException"), "{e}"),
        Ok(()) => panic!("expected {}", Class::OutOfBounds.name()),
    }
}

#[test]
fn testCreateEmpty() {
    let builder = PropertyPathBuilder::new(None).unwrap();

    assert!(built(&builder).is_none());
}

#[test]
fn testCreateCopyPath() {
    let builder = set_up();
    assert_eq!(Some(path(PREFIX)), built(&builder));
}

#[test]
fn testAppendIndex() {
    let mut builder = set_up();
    builder.append_index("new1");

    let path = path(&format!("{PREFIX}[new1]"));

    assert_eq!(Some(path), built(&builder));
}

fn builder(path: &str) -> PropertyPathBuilder {
    PropertyPathBuilder::new(Some(PathArg::String(path))).unwrap()
}

#[test]
fn testAppendNullSafeElements() {
    let mut builder = builder("customer?.orders");
    builder
        .append(PathArg::String("[first?].address?.city"), 0, 0)
        .unwrap();

    assert_eq!(
        Some(path("customer?.orders[first?].address?.city")),
        built(&builder)
    );
}

#[test]
fn testReplaceWithNullSafeElements() {
    let mut builder = builder("order.item.name");
    builder
        .replace(1, 1, PathArg::String("root.items?[first?].id"), 1, 2)
        .unwrap();

    assert_eq!(Some(path("order.items?[first?].name")), built(&builder));
}

/// `provideEscapedPaths()`.
const ESCAPED_PATHS: [&str; 5] = [
    r"first\.name.child",
    r"first\[name].child",
    r"first\.name?.child",
    r"parent\\.child",
    r"parent[key].first\.name",
];

#[test]
fn testAppendEscapedElements() {
    for escaped in ESCAPED_PATHS {
        assert_eq!(Some(path(escaped)), built(&builder(escaped)));
    }
}

#[test]
fn testReplaceWithEscapedElements() {
    for escaped in ESCAPED_PATHS {
        let mut builder = builder("root.old");
        builder
            .replace(1, 1, PathArg::String(escaped), 0, 0)
            .unwrap();

        assert_eq!(Some(path(&format!("root.{escaped}"))), built(&builder));
    }
}

#[test]
fn testAppendProperty() {
    let mut builder = set_up();
    builder.append_property("new1");

    let path = path(&format!("{PREFIX}.new1"));

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testAppend() {
    let mut builder = set_up();
    builder
        .append(PathArg::Path(&path("new1[new2]")), 0, 0)
        .unwrap();

    let path = path(&format!("{PREFIX}.new1[new2]"));

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testAppendUsingString() {
    let mut builder = set_up();
    builder.append(PathArg::String("new1[new2]"), 0, 0).unwrap();

    let path = path(&format!("{PREFIX}.new1[new2]"));

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testAppendWithOffset() {
    let mut builder = set_up();
    builder
        .append(PathArg::Path(&path("new1[new2].new3")), 1, 0)
        .unwrap();

    let path = path(&format!("{PREFIX}[new2].new3"));

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testAppendWithOffsetAndLength() {
    let mut builder = set_up();
    builder
        .append(PathArg::Path(&path("new1[new2].new3")), 1, 1)
        .unwrap();

    let path = path(&format!("{PREFIX}[new2]"));

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceByIndex() {
    let mut builder = set_up();
    builder.replace_by_index(1, Some("new1")).unwrap();

    let path = path("old1[new1].old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceByIndexWithoutName() {
    let mut builder = set_up();
    builder.replace_by_index(0, None).unwrap();

    let path = path("[old1][old2].old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceByIndexDoesNotAllowInvalidOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.replace_by_index(6, Some("new1")));
}

#[test]
fn testReplaceByIndexDoesNotAllowNegativeOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.replace_by_index(-1, Some("new1")));
}

#[test]
fn testReplaceByProperty() {
    let mut builder = set_up();
    builder.replace_by_property(1, Some("new1")).unwrap();

    let path = path("old1.new1.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceByPropertyEscapesIndexName() {
    let mut builder = builder("data[unit.price]");
    builder.replace_by_property(1, None).unwrap();

    let path = built(&builder).unwrap();
    assert_eq!(["data", "unit.price"], *path.get_elements().as_slice());
    assert!(!path.is_index(1).unwrap());
}

#[test]
fn testReplaceByPropertyWithEscapedName() {
    let mut builder = builder("data[old]");
    builder
        .replace_by_property(1, Some(r"unit\.price"))
        .unwrap();

    assert_eq!(
        ["data", "unit.price"],
        *built(&builder).unwrap().get_elements().as_slice()
    );
}

#[test]
fn testReplaceByPropertyWithoutName() {
    let mut builder = set_up();
    builder.replace_by_property(1, None).unwrap();

    let path = path("old1.old2.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceByPropertyDoesNotAllowInvalidOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.replace_by_property(6, Some("new1")));
}

#[test]
fn testReplaceByPropertyDoesNotAllowNegativeOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.replace_by_property(-1, Some("new1")));
}

#[test]
fn testReplace() {
    let mut builder = set_up();
    builder
        .replace(1, 1, PathArg::Path(&path("new1[new2].new3")), 0, 0)
        .unwrap();

    let path = path("old1.new1[new2].new3.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceUsingString() {
    let mut builder = set_up();
    builder
        .replace(1, 1, PathArg::String("new1[new2].new3"), 0, 0)
        .unwrap();

    let path = path("old1.new1[new2].new3.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceNegative() {
    let mut builder = set_up();
    builder
        .replace(-1, 1, PathArg::Path(&path("new1[new2].new3")), 0, 0)
        .unwrap();

    let path = path("old1[old2].old3[old4][old5].new1[new2].new3");

    assert_eq!(Some(path), built(&builder));
}

fn provide_invalid_offsets() -> [i64; 2] {
    [6, -7]
}

#[test]
fn testReplaceDoesNotAllowInvalidOffsets() {
    for offset in provide_invalid_offsets() {
        let mut builder = set_up();
        expect_out_of_bounds(builder.replace(
            offset,
            1,
            PathArg::Path(&path("new1[new2].new3")),
            0,
            0,
        ));
    }
}

#[test]
fn testReplaceWithLengthGreaterOne() {
    let mut builder = set_up();
    builder
        .replace(0, 2, PathArg::Path(&path("new1[new2].new3")), 0, 0)
        .unwrap();

    let path = path("new1[new2].new3.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceSubstring() {
    let mut builder = set_up();
    builder
        .replace(
            1,
            1,
            PathArg::Path(&path("new1[new2].new3.new4[new5]")),
            1,
            3,
        )
        .unwrap();

    let path = path("old1[new2].new3.new4.old3[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testReplaceSubstringWithLengthGreaterOne() {
    let mut builder = set_up();
    builder
        .replace(
            1,
            2,
            PathArg::Path(&path("new1[new2].new3.new4[new5]")),
            1,
            3,
        )
        .unwrap();

    let path = path("old1[new2].new3.new4[old4][old5].old6");

    assert_eq!(Some(path), built(&builder));
}

// https://github.com/symfony/symfony/issues/5605
#[test]
fn testReplaceWithLongerPath() {
    // error occurs when path contains at least two more elements
    // than the builder
    let path_ = path("new1.new2.new3");

    let mut builder = PropertyPathBuilder::new(Some(PathArg::Path(&path("old1")))).unwrap();
    builder.replace(0, 1, PathArg::Path(&path_), 0, 0).unwrap();

    assert_eq!(Some(path_), built(&builder));
}

#[test]
fn testReplaceWithLongerPathKeepsOrder() {
    let path_ = path("new1.new2.new3");
    let expected = path("new1.new2.new3.old2");

    let mut builder = PropertyPathBuilder::new(Some(PathArg::Path(&path("old1.old2")))).unwrap();
    builder.replace(0, 1, PathArg::Path(&path_), 0, 0).unwrap();

    assert_eq!(Some(expected), built(&builder));
}

#[test]
fn testRemoveAfterReplaceWithLongerPath() {
    let mut builder = builder("old1.old2[old3]");
    builder
        .replace(1, 1, PathArg::Path(&path("new1.new2.new3.new4")), 0, 0)
        .unwrap();
    builder.remove(0, 1).unwrap();

    assert_eq!(Some(path("new1.new2.new3.new4[old3]")), built(&builder));
}

#[test]
fn testRemove() {
    let mut builder = set_up();
    builder.remove(3, 1).unwrap();

    let path = path("old1[old2].old3[old5].old6");

    assert_eq!(Some(path), built(&builder));
}

#[test]
fn testRemoveDoesNotAllowInvalidOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.remove(6, 1));
}

#[test]
fn testRemoveDoesNotAllowNegativeOffsets() {
    let mut builder = set_up();
    expect_out_of_bounds(builder.remove(-1, 1));
}

#[test]
fn testRemoveAndAppendAtTheEnd() {
    let mut builder = set_up();
    let last = |b: &PropertyPathBuilder| i64::try_from(b.get_length()).unwrap() - 1;
    builder.remove(last(&builder), 1).unwrap();

    let p = path("old1[old2].old3[old4][old5]");

    assert_eq!(Some(p), built(&builder));

    builder.append_property("old7");

    let p = path("old1[old2].old3[old4][old5].old7");

    assert_eq!(Some(p), built(&builder));

    builder.remove(last(&builder), 1).unwrap();

    let p = path("old1[old2].old3[old4][old5]");

    assert_eq!(Some(p), built(&builder));
}
