//! Port of Symfony\Component\Security\Http\Util\TargetPathTrait.php: the
//! URL to go back to after authentication, kept in the session.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Util/TargetPathTrait.php

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::exception::Result;
use symfony_http_foundation::session::session_interface::SessionInterface;

fn key(firewall_name: &str) -> String {
    format!("_security.{firewall_name}.target_path")
}

/// `saveTargetPath($session, $firewallName, $uri)`: sets the target path
/// the user should be redirected to after authentication. Usually, you do
/// not need to set this directly.
///
/// # Errors
///
/// What the session throws.
pub fn save_target_path(
    session: &dyn SessionInterface,
    firewall_name: &str,
    uri: impl Into<PhpString>,
) -> Result<()> {
    session.set(&key(firewall_name), Value::String(uri.into()))
}

/// `getTargetPath($session, $firewallName)`: the URL (if any) the user
/// visited that forced them to log in.
///
/// # Errors
///
/// What the session throws.
pub fn get_target_path(
    session: &dyn SessionInterface,
    firewall_name: &str,
) -> Result<Option<Value>> {
    let value = session.get(&key(firewall_name), Value::Null)?;
    Ok((!value.is_null()).then_some(value))
}

/// `removeTargetPath($session, $firewallName)`.
///
/// # Errors
///
/// What the session throws.
pub fn remove_target_path(session: &dyn SessionInterface, firewall_name: &str) -> Result<()> {
    session.remove(&key(firewall_name)).map(|_| ())
}
