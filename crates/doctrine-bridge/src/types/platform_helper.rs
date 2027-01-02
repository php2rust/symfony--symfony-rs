//! Port of Symfony\Bridge\Doctrine\Types\PlatformHelper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/PlatformHelper.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rust_doctrine_dbal::exception::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_persistence::php_reflection;

/// `PlatformHelper::hasNativeGuidType($platform)`: the platform's GUID
/// declaration is not its `CHAR(36)` string declaration.
///
/// # Errors
///
/// What the platform's declarations throw.
pub fn has_native_guid_type(platform: &dyn AbstractPlatform) -> Result<bool, Exception> {
    let string = php_array!["fixed" => true, "length" => 36_i64];
    Ok(platform.get_guid_type_declaration_sql(&PhpArray::new())?
        != platform.get_string_type_declaration_sql(&string)?)
}

/// `$platform instanceof PostgreSQLPlatform`.
pub(crate) fn is_postgresql(platform: &dyn AbstractPlatform) -> bool {
    let class = platform.class();
    [
        "Doctrine\\DBAL\\Platforms\\PostgreSQLPlatform",
        "Doctrine\\DBAL\\Platforms\\PostgreSQL120Platform",
    ]
    .iter()
    .any(|known| class.eq_ignore_ascii_case(known) || php_reflection::is_a(class, known))
}
