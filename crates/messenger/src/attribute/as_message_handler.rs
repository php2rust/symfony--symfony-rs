//! Port of Symfony\Component\Messenger\Attribute\AsMessageHandler: the
//! `#[AsMessageHandler]` attribute, read from the arguments of its
//! reflected attribute (`AttributeMetadata`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Attribute/AsMessageHandler.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::AttributeMetadata;

/// `#[AsMessageHandler(bus, fromTransport, handles, method, priority,
/// sign)]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsMessageHandler {
    /// The bus the handler receives messages from; all buses when `None`.
    pub bus: Option<String>,
    /// The transport the handler receives messages from; all when `None`.
    pub from_transport: Option<String>,
    /// The message class, when the type of the argument does not give it.
    pub handles: Option<String>,
    /// The method that handles the message (a class attribute only).
    pub method: Option<String>,
    /// The priority among the handlers of one message.
    pub priority: Option<i64>,
    /// Whether the messages are signed when sent on a transport.
    pub sign: bool,
    /// Name of the transport to route the handled messages to.
    pub transport: Option<String>,
    /// Handlers this one runs before: `null`, a string or a list of strings.
    pub before: Value,
    /// Handlers this one runs after: `null`, a string or a list of strings.
    pub after: Value,
}

/// The constructor's parameters, in order.
const PARAMETERS: [&str; 9] = [
    "bus",
    "fromTransport",
    "handles",
    "method",
    "priority",
    "sign",
    "transport",
    "before",
    "after",
];

impl AsMessageHandler {
    /// `AsMessageHandler::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Attribute\\AsMessageHandler";

    /// `$reflectionAttribute->newInstance()`: positional arguments in the
    /// constructor's order, then named ones.
    pub fn from_metadata(attribute: &AttributeMetadata) -> Self {
        let mut handler = Self::default();
        for (key, value) in attribute.arguments.iter() {
            let name = match key {
                Key::Int(i) => usize::try_from(*i)
                    .ok()
                    .and_then(|i| PARAMETERS.get(i).copied()),
                Key::Str(s) => PARAMETERS
                    .iter()
                    .copied()
                    .find(|p| p.as_bytes() == s.as_bytes()),
            };
            let string = || {
                value
                    .to_php_string()
                    .filter(|_| !value.is_null())
                    .map(|s| s.to_string_lossy().into_owned())
            };
            match name {
                Some("bus") => handler.bus = string(),
                Some("fromTransport") => handler.from_transport = string(),
                Some("handles") => handler.handles = string(),
                Some("method") => handler.method = string(),
                Some("priority") => {
                    handler.priority = (!value.is_null())
                        .then(|| php2rs_compatibility_tools::value::ops::to_int(value));
                }
                Some("sign") => handler.sign = value.is_truthy(),
                Some("transport") => handler.transport = string(),
                Some("before") => handler.before = value.clone(),
                Some("after") => handler.after = value.clone(),
                _ => {}
            }
        }
        handler
    }

    /// `get_object_vars($attribute)`: the public properties in declared
    /// order.
    pub fn object_vars(&self) -> PhpArray {
        let string = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
        let mut vars = PhpArray::new();
        vars.insert(Key::from("bus"), string(&self.bus));
        vars.insert(Key::from("fromTransport"), string(&self.from_transport));
        vars.insert(Key::from("handles"), string(&self.handles));
        vars.insert(Key::from("method"), string(&self.method));
        vars.insert(
            Key::from("priority"),
            self.priority.map_or(Value::Null, Value::Int),
        );
        vars.insert(Key::from("sign"), Value::Bool(self.sign));
        vars.insert(Key::from("transport"), string(&self.transport));
        vars.insert(Key::from("before"), self.before.clone());
        vars.insert(Key::from("after"), self.after.clone());
        vars
    }
}
