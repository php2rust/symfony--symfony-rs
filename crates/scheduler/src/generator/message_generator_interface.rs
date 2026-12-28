//! Port of Symfony\Component\Scheduler\Generator\MessageGeneratorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/MessageGeneratorInterface.php

use std::any::Any;

use php2rs_compatibility_tools::value::Object;

use super::message_context::MessageContext;
use crate::exception::Result;

/// `MessageGeneratorInterface`: `getMessages()` gives `context =>
/// message` pairs.
pub trait MessageGeneratorInterface: Any {
    /// `getMessages()`, as an iterator of `(context, message)`; an error
    /// ends it.
    fn messages(&mut self) -> Box<dyn Iterator<Item = Result<(MessageContext, Object)>> + '_>;
}
