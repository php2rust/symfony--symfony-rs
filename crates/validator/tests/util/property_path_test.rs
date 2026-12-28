//! Port of PropertyPathTest.php.
//!
//! Upstream: symfony/validator Tests/Util/PropertyPathTest.php

use php2rs_rustfony_validator::util::property_path;

#[test]
fn testAppend() {
    let rows = [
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
            "foo",
            "bar",
            "foo.bar",
            "It append the subPath to the basePath",
        ),
        (
            "foo",
            "[bar]",
            "foo[bar]",
            "It does not include the dot separator if subPath uses the array notation",
        ),
        ("0", "bar", "0.bar", "Leading zeros are kept."),
        // `1` is coerced to the string "1" by the string parameter.
        (
            "0",
            "1",
            "0.1",
            "Numeric subpaths do not cause PHP 7.4 errors.",
        ),
    ];
    for (base_path, sub_path, expected, message) in rows {
        assert_eq!(
            property_path::append(base_path, sub_path),
            expected,
            "{message}"
        );
    }
}
