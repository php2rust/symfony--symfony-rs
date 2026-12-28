//! `Symfony\Component\AssetMapper\Command`, behind the `console` feature,
//! and what the commands share: errors as console errors and PHP's
//! `json_encode()`, `ucfirst()` and `implode()` on bytes.
//!
//! `asset-map:compile` dispatches `PreAssetsCompileEvent`
//! (`crate::event`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;

pub mod asset_mapper_compile_command;
pub mod compress_assets_command;
pub mod debug_asset_mapper_command;
pub mod import_map_audit_command;
pub mod import_map_install_command;
pub mod import_map_outdated_command;
pub mod import_map_remove_command;
pub mod import_map_require_command;
pub mod import_map_update_command;
mod version_problem_command_trait;

pub use asset_mapper_compile_command::AssetMapperCompileCommand;
pub use compress_assets_command::CompressAssetsCommand;
pub use debug_asset_mapper_command::DebugAssetMapperCommand;
pub use import_map_audit_command::ImportMapAuditCommand;
pub use import_map_install_command::ImportMapInstallCommand;
pub use import_map_outdated_command::ImportMapOutdatedCommand;
pub use import_map_remove_command::ImportMapRemoveCommand;
pub use import_map_require_command::ImportMapRequireCommand;
pub use import_map_update_command::ImportMapUpdateCommand;

pub(crate) type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// An asset-mapper error thrown out of a command.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(console_error)"
)]
pub(crate) fn console_error(error: crate::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class().name().to_owned(),
        message: error.message_lossy(),
    }
}

/// The text of a value as the output shows it (bytes read as UTF-8).
pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `json_encode($value, $flags)`: `false` is printed as "".
pub(crate) fn json_encode(value: &Value, flags: i64) -> String {
    php2rs_compatibility_tools::value::json::encode(value, flags, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// The strings of an array argument (`$input->getArgument('packages')`).
pub(crate) fn strings(value: &Value) -> Vec<Vec<u8>> {
    match value {
        Value::Array(array) => array
            .values()
            .map(|value| {
                value
                    .to_php_string()
                    .map_or_default(|text| text.as_bytes().to_vec())
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `str_replace($search, $replace, $subject)` on bytes.
pub(crate) fn str_replace(search: &[u8], replace: &[u8], subject: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(at) = rest
        .windows(search.len())
        .position(|window| window == search)
    {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(replace);
        rest = &rest[at + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// `ucfirst($string)`: the first byte in ASCII upper case.
pub(crate) fn ucfirst(string: &str) -> String {
    let mut chars = string.chars();
    match chars.next() {
        Some(first) if first.is_ascii() => {
            let mut out = first.to_ascii_uppercase().to_string();
            out.push_str(chars.as_str());
            out
        }
        _ => string.to_owned(),
    }
}
