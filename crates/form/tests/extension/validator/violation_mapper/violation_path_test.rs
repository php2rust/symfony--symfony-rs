//! Port of ViolationPathTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/ViolationMapper/ViolationPathTest.php

use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::validator::violation_mapper::ViolationPath;

use crate::common::assert_exception;

/// (index, maps form, is index) of each element.
type Entry = (&'static str, bool, bool);

/// `providePaths()`: the path, its entries and its string when it differs.
const PATHS: &[(&str, &[Entry], Option<&str>)] = &[
    ("children[address]", &[("address", true, true)], None),
    (
        "children[address].children[street]",
        &[("address", true, true), ("street", true, true)],
        None,
    ),
    (
        "children[address][street]",
        &[("address", true, true), ("street", true, true)],
        Some("children[address].children[street]"),
    ),
    (
        "children[address].data",
        &[("address", true, true)],
        Some("children[address]"),
    ),
    (
        "children[address].data.street",
        &[("address", true, true), ("street", false, false)],
        None,
    ),
    (
        "children[address].data[street]",
        &[("address", true, true), ("street", false, true)],
        None,
    ),
    (
        "children[address].children[street].data.name",
        &[
            ("address", true, true),
            ("street", true, true),
            ("name", false, false),
        ],
        None,
    ),
    (
        "children[address].children[street].data[name]",
        &[
            ("address", true, true),
            ("street", true, true),
            ("name", false, true),
        ],
        None,
    ),
    ("data.address", &[("address", false, false)], None),
    ("data[address]", &[("address", false, true)], None),
    (
        "data.address.street",
        &[("address", false, false), ("street", false, false)],
        None,
    ),
    (
        "data[address].street",
        &[("address", false, true), ("street", false, false)],
        None,
    ),
    (
        "data.address[street]",
        &[("address", false, false), ("street", false, true)],
        None,
    ),
    (
        "data[address][street]",
        &[("address", false, true), ("street", false, true)],
        None,
    ),
    // A few invalid examples
    ("data", &[], Some("")),
    ("children", &[], Some("")),
    ("children.address", &[], Some("")),
    ("children.address[street]", &[], Some("")),
];

#[test]
fn testCreatePath() -> Result<(), Error> {
    for (string, entries, sliced_path) in PATHS {
        let sliced_path = sliced_path.unwrap_or(string);
        let path = ViolationPath::new(string)?;

        assert_eq!(sliced_path, path.to_string(), "{string}");
        assert_eq!(entries.len(), path.get_elements().len(), "{string}");
        assert_eq!(entries.len(), path.get_length(), "{string}");

        for (index, (element, maps_form, is_index)) in (0_i64..).zip(entries.iter()) {
            assert_eq!(*element, path.get_element(index)?, "{string}");
            assert_eq!(*maps_form, path.maps_form(index)?, "{string}");
            assert_eq!(*is_index, path.is_index(index)?, "{string}");
            assert_eq!(!is_index, path.is_property(index)?, "{string}");
        }
    }
    Ok(())
}

/// `provideParents()`.
const PARENTS: &[(&str, Option<&str>)] = &[
    ("children[address]", None),
    (
        "children[address].children[street]",
        Some("children[address]"),
    ),
    ("children[address].data.street", Some("children[address]")),
    ("children[address].data[street]", Some("children[address]")),
    ("data.address", None),
    ("data.address.street", Some("data.address")),
    ("data.address[street]", Some("data.address")),
    ("data[address].street", Some("data[address]")),
    ("data[address][street]", Some("data[address]")),
];

#[test]
fn testGetParent() -> Result<(), Error> {
    for (violation_path, parent_path) in PARENTS {
        let path = ViolationPath::new(violation_path)?;
        let parent = parent_path.map(ViolationPath::new).transpose()?;

        assert_eq!(parent, path.get_parent(), "{violation_path}");
    }
    Ok(())
}

/// `new ViolationPath('children[address].data[street].name')`.
fn path() -> Result<ViolationPath, Error> {
    ViolationPath::new("children[address].data[street].name")
}

#[test]
fn testGetElement() -> Result<(), Error> {
    let path = path()?;

    assert_eq!("street", path.get_element(1)?);
    Ok(())
}

#[test]
fn testGetElementDoesNotAcceptInvalidIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.get_element(3));
    Ok(())
}

#[test]
fn testGetElementDoesNotAcceptNegativeIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.get_element(-1));
    Ok(())
}

#[test]
fn testIsProperty() -> Result<(), Error> {
    let path = path()?;

    assert!(!path.is_property(1)?);
    assert!(path.is_property(2)?);
    Ok(())
}

#[test]
fn testIsPropertyDoesNotAcceptInvalidIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.is_property(3));
    Ok(())
}

#[test]
fn testIsPropertyDoesNotAcceptNegativeIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.is_property(-1));
    Ok(())
}

#[test]
fn testIsIndex() -> Result<(), Error> {
    let path = path()?;

    assert!(path.is_index(1)?);
    assert!(!path.is_index(2)?);
    Ok(())
}

#[test]
fn testIsIndexDoesNotAcceptInvalidIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.is_index(3));
    Ok(())
}

#[test]
fn testIsIndexDoesNotAcceptNegativeIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.is_index(-1));
    Ok(())
}

#[test]
fn testMapsForm() -> Result<(), Error> {
    let path = path()?;

    assert!(path.maps_form(0)?);
    assert!(!path.maps_form(1)?);
    assert!(!path.maps_form(2)?);
    Ok(())
}

#[test]
fn testMapsFormDoesNotAcceptInvalidIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.maps_form(3));
    Ok(())
}

#[test]
fn testMapsFormDoesNotAcceptNegativeIndices() -> Result<(), Error> {
    assert_exception("\\OutOfBoundsException", path()?.maps_form(-1));
    Ok(())
}
