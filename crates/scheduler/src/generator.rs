//! Port of Symfony\Component\Scheduler\Generator: the messages a schedule
//! gives when it is due, and the checkpoint that remembers the last run.
//!
//! Upstream: none

pub mod checkpoint;
pub mod checkpoint_interface;
pub mod message_context;
pub mod message_generator;
pub mod message_generator_interface;
pub mod trigger_heap;

pub use checkpoint::{Checkpoint, StateCache};
pub use checkpoint_interface::CheckpointInterface;
pub use message_context::MessageContext;
pub use message_generator::{GeneratedMessages, MessageGenerator};
pub use message_generator_interface::MessageGeneratorInterface;
pub use trigger_heap::TriggerHeap;
