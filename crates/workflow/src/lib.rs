//! Port of the symfony/workflow component: workflows and state machines
//! over PHP subjects, their events, marking store, metadata, registry and
//! definition validators. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod arc;
pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "console")]
pub mod command;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod debug;
pub mod definition;
pub mod definition_builder;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod dumper;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod marking;
pub mod marking_store;
pub mod metadata;
mod php;
pub mod php_object;
pub mod registry;
pub mod support_strategy;
pub mod transition;
pub mod transition_blocker;
pub mod transition_blocker_list;
pub mod validator;
pub mod workflow;
pub mod workflow_events;
pub mod workflow_interface;
pub mod workflow_trait;
pub mod workflow_type;

pub use arc::Arc;
pub use definition::{Definition, InitialPlaces};
pub use definition_builder::DefinitionBuilder;
pub use exception::{Class, Error, Result};
pub use marking::Marking;
pub use registry::Registry;
pub use transition::{ArcArg, Transition};
pub use transition_blocker::TransitionBlocker;
pub use transition_blocker_list::TransitionBlockerList;
pub use workflow::Workflow;
pub use workflow_events::WorkflowEvents;
pub use workflow_interface::WorkflowInterface;
pub use workflow_trait::{InjectedWorkflow, WorkflowTrait};
pub use workflow_type::WorkflowType;
