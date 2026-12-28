//! Port of Symfony\Component\Scheduler\Trigger\MessageProviderInterface.php:
//! what a recurring message gives when it runs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/MessageProviderInterface.php

use std::any::Any;
use std::fmt::{self, Debug};
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use crate::generator::message_context::MessageContext;

/// The `iterable<object>` a provider gives: an array, or a generator that
/// makes the messages one by one.
pub enum Messages {
    /// An array of messages.
    List(Vec<Object>),
    /// A `\Generator`.
    Generator(Box<dyn Iterator<Item = Object> + Send>),
}

impl Messages {
    /// `$messages instanceof \Generator`.
    pub const fn is_generator(&self) -> bool {
        matches!(self, Self::Generator(_))
    }

    /// `[...$messages]`.
    pub fn collect(self) -> Vec<Object> {
        self.into_iter().collect()
    }
}

impl Debug for Messages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::List(list) => f.debug_tuple("List").field(list).finish(),
            Self::Generator(_) => f.write_str("Generator"),
        }
    }
}

impl IntoIterator for Messages {
    type Item = Object;
    type IntoIter = Box<dyn Iterator<Item = Object> + Send>;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Self::List(list) => Box::new(list.into_iter()),
            Self::Generator(generator) => generator,
        }
    }
}

/// `MessageProviderInterface`.
pub trait MessageProviderInterface: Any + Send + Sync + Debug {
    /// `getMessages($context)`.
    fn get_messages(&self, context: &MessageContext) -> Messages;

    /// `getId()`.
    fn get_id(&self) -> String;

    /// `$provider::class`.
    fn class(&self) -> &str;

    /// `(string) $provider` when the provider is `\Stringable`.
    fn to_php_string(&self) -> Option<String> {
        None
    }
}

/// A shared provider.
pub type MessageProvider = Arc<dyn MessageProviderInterface>;

impl dyn MessageProviderInterface {
    /// The provider as a `T`, when it is one.
    pub fn downcast_ref<T: MessageProviderInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref::<T>()
    }
}
