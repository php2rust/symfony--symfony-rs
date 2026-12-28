//! Port of Symfony\Bridge\Doctrine\Types\PlatformHelper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/PlatformHelper.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rust_doctrine_dbal::exception::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;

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
