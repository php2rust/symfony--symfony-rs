//! Port of the symfony/event-dispatcher component: `EventDispatcher`,
//! `GenericEvent`, `ImmutableEventDispatcher`, `ScopedEventDispatcher`,
//! `CompiledEventDispatcher` with its listener seam, the interfaces and, with
//! the `debug` feature, the Debug namespace; with the
//! `dependency-injection` feature, the `DependencyInjection` namespace and
//! the `AsEventListener` attribute. See README.md for the
//! contract and what is not ported yet.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

#[cfg(feature = "dependency-injection")]
pub mod attribute;
mod compiled_event_dispatcher;
#[cfg(feature = "debug")]
pub mod debug;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod event_dispatcher;
mod generic_event;
mod immutable_event_dispatcher;
mod interface;
mod listener;
mod listener_introspection_interface;
mod scoped_event_dispatcher;

pub use compiled_event_dispatcher::{
    CompiledEventDispatcher, ListenerMap, ListenerPipeline, ServiceListeners,
};
pub use event_dispatcher::{CallListeners, EventDispatcher, call_listeners};
pub use generic_event::{GenericEvent, InvalidArgumentException};
pub use immutable_event_dispatcher::ImmutableEventDispatcher;
pub use interface::{
    EventDispatcherInterface, EventSubscriber, LogicException, SubscribedMethod, Subscription,
};
pub use listener::{Callable, Closure, Factory, Listener, Object, UndefinedMethod};
pub use listener_introspection_interface::ListenerIntrospectionInterface;
pub use scoped_event_dispatcher::ScopedEventDispatcher;
pub use symfony_event_dispatcher_contracts::{
    Event, EventDispatcherInterface as ContractsEventDispatcherInterface, EventObject, Throwable,
};
