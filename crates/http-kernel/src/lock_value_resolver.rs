//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\LockValueResolver.php:
//! gives the controller the lock that its `#[Lock]` attribute acquired.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/LockValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::{ArgumentMetadata, MetadataObject};
use crate::event::ControllerArgumentsEvent;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;
use crate::lock_attribute_listener::{LockAttributeListener, argument_error, contains};
use crate::request_lock::{LOCK_INTERFACE, LockObject, SHARED_LOCK_INTERFACE};
use crate::weak_map::WeakMap;

/// The arguments of a request that a listener replaces.
type Pending = WeakMap<Request, Vec<Value>>;

/// `resolve()`: the metadata itself, which [`replace_pending`] finds.
pub(crate) fn pending(
    arguments: &Pending,
    request: &RequestHandle,
    argument: &ArgumentMetadata,
) -> Vec<Value> {
    let argument = Value::new_object(MetadataObject(argument.clone()));
    arguments.push(request, argument.clone());
    vec![argument]
}

/// `onKernelControllerArguments($event)`: replaces the metadata that
/// [`pending`] gave with the value that `value` gives for it.
pub(crate) fn replace_pending(
    pending: &Pending,
    event: &ControllerArgumentsEvent,
    value: impl Fn(&RequestHandle, &ArgumentMetadata) -> Result<Value, Throwable>,
) -> Result<(), Throwable> {
    let request = event.get_request();
    let Some(pending) = pending.take(&request) else {
        return Ok(());
    };
    let mut arguments = event.get_arguments();
    for argument in &mut arguments {
        if !contains(Some(pending.clone()), argument) {
            continue;
        }
        let replaced = match argument
            .as_object()
            .and_then(|o| o.downcast_ref::<MetadataObject>())
        {
            Some(MetadataObject(metadata)) => value(&request, metadata)?,
            None => continue,
        };
        *argument = replaced;
    }
    event.set_arguments(arguments);
    Ok(())
}

/// The subscription of both resolvers.
pub(crate) fn subscribed_events() -> Vec<(&'static str, Subscription)> {
    vec![(
        KernelEvents::CONTROLLER_ARGUMENTS,
        Subscription::Keyed(SubscribedMethod {
            method: "onKernelControllerArguments",
            priority: Some(-10100),
            after: vec![crate::controller_attributes_listener::CLASS],
            ..SubscribedMethod::default()
        }),
    )]
}

/// The `call()` of both resolvers.
pub(crate) fn call(
    class: &'static str,
    method: &str,
    event: &mut dyn EventObject,
    listener: impl FnOnce(&ControllerArgumentsEvent) -> Result<(), Throwable>,
) -> Result<(), symfony_event_dispatcher::Throwable> {
    if method != "onKernelControllerArguments" {
        return Err(UndefinedMethod::error(class, method));
    }
    event
        .downcast_ref::<ControllerArgumentsEvent>()
        .ok_or_else(|| argument_error(class, method, ControllerArgumentsEvent::CLASS))
        .and_then(listener)
        .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
}

/// `\LogicException` for an argument without a value.
pub(crate) fn cannot_resolve(argument: &ArgumentMetadata, why: &str) -> Throwable {
    PhpException::new(
        PhpClass::LogicException,
        format!(
            "Cannot resolve the \"${}\" argument of \"{}()\": {why}",
            argument.get_name(),
            argument.get_controller_name()
        ),
    )
    .throwable()
}

/// `LockValueResolver`. Clones share their state.
#[derive(Clone)]
pub struct LockValueResolver {
    lock_attribute_listener: LockAttributeListener,
    lock_arguments: Arc<Pending>,
}

impl std::fmt::Debug for LockValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LockValueResolver").finish_non_exhaustive()
    }
}

impl LockValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\LockValueResolver";

    /// `new LockValueResolver($lockAttributeListener)`.
    pub fn new(lock_attribute_listener: LockAttributeListener) -> Self {
        Self {
            lock_attribute_listener,
            lock_arguments: Arc::default(),
        }
    }

    /// `onKernelControllerArguments($event)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when the request acquired several locks, or none
    /// for an argument that is not nullable.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        replace_pending(&self.lock_arguments, event, |request, argument| {
            self.get_lock(request, argument)
        })
    }

    fn get_lock(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Value, Throwable> {
        let mut locks = self.lock_attribute_listener.get_acquired_locks(request);
        if locks.len() > 1 {
            return Err(cannot_resolve(
                argument,
                "several locks are acquired by the request.",
            ));
        }
        match locks.pop() {
            Some(lock) => Ok(LockObject::value(lock)),
            None if argument.is_nullable() => Ok(Value::Null),
            None => Err(cannot_resolve(
                argument,
                "no lock is acquired by the request, either because no \"#[Lock]\" attribute applies to its method, or because the lock is held by a parent request. Make the argument nullable if this is expected.",
            )),
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        subscribed_events()
    }
}

impl ValueResolverInterface for LockValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        if ![Some(LOCK_INTERFACE), Some(SHARED_LOCK_INTERFACE)].contains(&argument.get_type()) {
            return Ok(Vec::new());
        }
        Ok(pending(&self.lock_arguments, request, argument))
    }
}

impl Callable for LockValueResolver {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        call(Self::CLASS, method, event, |event| {
            self.on_kernel_controller_arguments(event)
        })
    }
}

impl EventSubscriber for LockValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
