//! Port of ImportMap/PackageUpdateInfoTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/PackageUpdateInfoTest.php

use php2rs_rustfony_asset_mapper::import_map::PackageUpdateInfo;

fn bytes(text: Option<&str>) -> Option<&[u8]> {
    text.map(str::as_bytes)
}

#[test]
fn testConstructor() {
    // provideValidConstructorArguments()
    for (import_name, current_version, latest_version, update_type) in [
        (
            "@hotwired/stimulus",
            "5.2.1",
            Some("string"),
            Some("downgrade"),
        ),
        (
            "@hotwired/stimulus",
            "v3.2.1",
            Some("3.2.1"),
            Some("up-to-date"),
        ),
        (
            "@hotwired/stimulus",
            "3.0.0-beta",
            Some("v1.0.0"),
            Some("major"),
        ),
        ("@hotwired/stimulus", "string", None, None),
    ] {
        let package_update_info = PackageUpdateInfo::new(
            import_name,
            current_version,
            bytes(latest_version),
            bytes(update_type),
        );

        assert_eq!(package_update_info.package_name, import_name.as_bytes());
        assert_eq!(
            package_update_info.current_version,
            current_version.as_bytes()
        );
        assert_eq!(
            package_update_info.latest_version.as_deref(),
            bytes(latest_version)
        );
        assert_eq!(
            package_update_info.update_type.as_deref(),
            bytes(update_type)
        );
    }
}

#[test]
fn testHasUpdate() {
    // provideHasUpdateArguments()
    for (update_type, expect_update) in [
        ("downgrade", false),
        ("up-to-date", false),
        ("major", true),
        ("minor", true),
        ("patch", true),
    ] {
        let package_update_info =
            PackageUpdateInfo::new("packageName", "1.0.0", None, Some(update_type.as_bytes()));
        assert_eq!(
            package_update_info.has_update(),
            expect_update,
            "{update_type}"
        );
    }
}
