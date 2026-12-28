//! Port of Symfony\Bridge\Doctrine\Tests\Types\PlatformHelperTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/PlatformHelperTest.php

use php2rs_rustfony_doctrine_bridge::types::platform_helper::has_native_guid_type;
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLServerPlatform,
    SQLitePlatform,
};
use rstest::rstest;

#[rstest]
#[case::postgresql(&PostgreSQLPlatform::new(), true)]
#[case::sqlite(&SQLitePlatform::new(), false)]
#[case::mysql(&MySQLPlatform::new(), false)]
#[case::mariadb(&MariaDBPlatform::new(), false)]
#[case::sqlserver(&SQLServerPlatform::new(), true)]
fn testHasNativeGuidType(#[case] platform: &dyn AbstractPlatform, #[case] expected: bool) {
    assert_eq!(expected, has_native_guid_type(platform).unwrap());
}
