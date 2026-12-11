//! Port of Symfony\Component\Messenger\Handler\HandlersLocator.php and
//! HandlersLocatorInterface.php: the handlers of a message, by its class,
//! parents, interfaces and namespace wildcards.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/HandlersLocator.php Handler/HandlersLocatorInterface.php

use php_value::Value;

use super::handler_descriptor::HandlerDescriptor;
use crate::Envelope;
use crate::stamp::ReceivedStamp;

/// `HandlersLocatorInterface`.
pub trait HandlersLocatorInterface: Send + Sync {
    /// `getHandlers($envelope)`.
    fn get_handlers(&self, envelope: &Envelope) -> Vec<HandlerDescriptor>;
}

/// `HandlersLocator`: handlers by type (a class, an interface, `Ns\*` or
/// `*`).
#[derive(Debug, Clone, Default)]
pub struct HandlersLocator {
    handlers: Vec<(String, Vec<HandlerDescriptor>)>,
}

impl HandlersLocator {
    /// `new HandlersLocator($handlers)`.
    pub fn new(handlers: Vec<(String, Vec<HandlerDescriptor>)>) -> Self {
        Self { handlers }
    }

    /// `listTypes($envelope)`: the message class, its parents, its
    /// interfaces, its namespace wildcards, then `*`; each once.
    pub fn list_types(envelope: &Envelope) -> Vec<String> {
        let message = envelope.get_message();
        let class = message.class().to_owned();
        let mut types = vec![class.clone()];
        if let Some(info) = message.class_info() {
            types.extend(info.parents.iter().cloned());
            types.extend(info.interfaces.iter().cloned());
        }
        types.extend(list_wildcards(&class));
        types.push("*".to_owned());
        let mut unique: Vec<String> = Vec::with_capacity(types.len());
        for r#type in types {
            if !unique.contains(&r#type) {
                unique.push(r#type);
            }
        }
        unique
    }

    /// `shouldHandle()`: a received message goes only to the handlers of
    /// its transport (`from_transport`).
    fn should_handle(envelope: &Envelope, descriptor: &HandlerDescriptor) -> bool {
        let Some(received) = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS) else {
            return true;
        };
        match descriptor.get_option("from_transport") {
            Value::Null => true,
            Value::String(expected) => {
                expected.as_bytes() == received.get_transport_name().as_bytes()
            }
            _ => false,
        }
    }
}

/// `listWildcards()`: `A\B\C` gives `A\B\*`, then `A\*`.
fn list_wildcards(class: &str) -> Vec<String> {
    let mut r#type = format!("{class}\\*");
    let mut wildcards = Vec::new();
    // `strrpos($type, '\\', -3)`: a backslash at most 3 bytes before the
    // end, and not the first byte.
    while let Some(i) = r#type
        .as_bytes()
        .get(..r#type.len().saturating_sub(2))
        .and_then(|head| head.iter().rposition(|&b| b == b'\\'))
        .filter(|&i| i > 0)
    {
        r#type.truncate(i);
        r#type.push_str("\\*");
        wildcards.push(r#type.clone());
    }
    wildcards
}

impl HandlersLocatorInterface for HandlersLocator {
    fn get_handlers(&self, envelope: &Envelope) -> Vec<HandlerDescriptor> {
        let mut seen: Vec<String> = Vec::new();
        let mut handlers = Vec::new();
        for r#type in Self::list_types(envelope) {
            let Some((_, descriptors)) = self.handlers.iter().find(|(t, _)| *t == r#type) else {
                continue;
            };
            for descriptor in descriptors {
                if !Self::should_handle(envelope, descriptor) {
                    continue;
                }
                let name = descriptor.get_name();
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name);
                handlers.push(descriptor.clone());
            }
        }
        handlers
    }
}

#[cfg(test)]
mod tests {
    use super::list_wildcards;

    /// Recorded with PHP 8.4.27 (`listWildcards` copied into a script).
    #[test]
    fn wildcards_match_php() {
        assert_eq!(list_wildcards("App\\Msg\\Foo"), ["App\\Msg\\*", "App\\*"]);
        assert_eq!(list_wildcards("Foo"), Vec::<String>::new());
        assert_eq!(list_wildcards("A\\B"), ["A\\*"]);
        assert_eq!(list_wildcards("\\A\\B"), ["\\A\\*"]);
        assert_eq!(list_wildcards("AB\\\\C"), ["AB\\\\*", "AB\\*"]);
    }
}
