//! Port of Symfony\Component\Messenger\Handler\HandlersLocator.php and
//! HandlersLocatorInterface.php: the handlers of a message, by its class,
//! parents, interfaces and namespace wildcards.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/HandlersLocator.php Handler/HandlersLocatorInterface.php

use php2rs_compatibility_tools::value::Value;

use super::handler_descriptor::HandlerDescriptor;
use crate::Envelope;
use crate::exception::Throwable;
use crate::stamp::ReceivedStamp;

/// `HandlersLocatorInterface`.
pub trait HandlersLocatorInterface: Send + Sync {
    /// `getHandlers($envelope)`.
    ///
    /// # Errors
    ///
    /// What making a handler throws, for a locator that makes its handlers
    /// at their first use.
    fn get_handlers(&self, envelope: &Envelope) -> Result<Vec<HandlerDescriptor>, Throwable>;
}

/// A message class or interface, as PHP's `class_parents()` and
/// `class_implements()` describe it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageClass {
    pub name: String,
    /// The parent classes, the nearest first.
    pub parents: Vec<String>,
    pub interfaces: Vec<String>,
}

impl MessageClass {
    /// The class of a message.
    pub fn of(message: &php2rs_compatibility_tools::value::Object) -> Self {
        let (parents, interfaces) = message.class_info().map_or_else(Default::default, |info| {
            (info.parents.clone(), info.interfaces.clone())
        });
        Self {
            name: message.class().to_owned(),
            parents,
            interfaces,
        }
    }

    /// The class, its parents and its interfaces, each once.
    pub fn hierarchy(&self) -> Vec<String> {
        let mut classes = vec![self.name.clone()];
        for class in self.parents.iter().chain(&self.interfaces) {
            if !classes.contains(class) {
                classes.push(class.clone());
            }
        }
        classes
    }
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

    /// `listTypes($envelope)`: the types of the class of the message.
    pub fn list_types(envelope: &Envelope) -> Vec<String> {
        Self::list_types_for_class(&MessageClass::of(envelope.get_message()))
    }

    /// `listTypesForClass($class)`: the message class, its parents, its
    /// interfaces, its namespace wildcards, then `*`; each once.
    pub fn list_types_for_class(class: &MessageClass) -> Vec<String> {
        let mut types = class.hierarchy();
        types.extend(list_wildcards(&class.name));
        types.push("*".to_owned());
        let mut unique: Vec<String> = Vec::with_capacity(types.len());
        for r#type in types {
            if !unique.contains(&r#type) {
                unique.push(r#type);
            }
        }
        unique
    }

    /// `$message instanceof $type`.
    pub(crate) fn is_instance(
        message: &php2rs_compatibility_tools::value::Object,
        r#type: &str,
    ) -> bool {
        let r#type = r#type.trim_start_matches('\\');
        message.class().eq_ignore_ascii_case(r#type)
            || message.instance_of(r#type)
            || message.class_info().is_some_and(|info| {
                info.parents
                    .iter()
                    .chain(&info.interfaces)
                    .any(|name| name.eq_ignore_ascii_case(r#type))
            })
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
    fn get_handlers(&self, envelope: &Envelope) -> Result<Vec<HandlerDescriptor>, Throwable> {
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
        Ok(handlers)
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
