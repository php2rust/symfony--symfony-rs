//! Port of symfony/microsoft-teams-notifier: the `MicrosoftTeams` chat
//! transport and its `MessageCard` builders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

pub mod action;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod microsoft_teams_options;
pub mod microsoft_teams_transport;
pub mod microsoft_teams_transport_factory;
pub mod section;
pub mod test;

pub use microsoft_teams_options::MicrosoftTeamsOptions;
pub use microsoft_teams_transport::MicrosoftTeamsTransport;
pub use microsoft_teams_transport_factory::MicrosoftTeamsTransportFactory;

/// `$options[$key][] = $value`.
pub(crate) fn append(options: &mut PhpArray, key: &str, value: Value) {
    let list = match options.get(&Key::from(key)) {
        Some(Value::Array(list)) => list.values().cloned().chain([value]).collect::<Vec<_>>(),
        _ => vec![value],
    };
    options.insert(key, Value::Array(PhpArray::list(list)));
}

/// `$options + ['@type' => $type]`.
pub(crate) fn with_type(options: &PhpArray, r#type: &str) -> PhpArray {
    let mut options = options.clone();
    if options.get(&Key::from("@type")).is_none() {
        options.insert("@type", Value::from(r#type));
    }
    options
}
