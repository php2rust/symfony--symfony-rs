//! The events around the call of one handler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Event/HandlerStartingEvent.php Event/HandlerSuccessEvent.php Event/HandlerFailureEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use crate::Envelope;
use crate::exception::Throwable;
use crate::handler::HandlerDescriptor;

macro_rules! handler_event {
    ($(#[$meta:meta])* $name:ident { $($field:ident: $ty:ty),* }) => {
        $(#[$meta])*
        #[derive(Clone)]
        pub struct $name {
            pub envelope: Envelope,
            pub handler_descriptor: HandlerDescriptor,
            $(pub $field: $ty,)*
        }

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Messenger\\Event\\", stringify!($name));

            /// The event of one envelope and one handler.
            pub const fn new(
                envelope: Envelope,
                handler_descriptor: HandlerDescriptor,
                $($field: $ty,)*
            ) -> Self {
                Self { envelope, handler_descriptor, $($field,)* }
            }
        }

        impl EventObject for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }
        }
    };
}

handler_event! {
    /// `HandlerStartingEvent` (final): before a handler is called.
    HandlerStartingEvent {}
}

handler_event! {
    /// `HandlerSuccessEvent` (final): after a handler succeeded.
    HandlerSuccessEvent {}
}

handler_event! {
    /// `HandlerFailureEvent` (final): after a handler failed.
    HandlerFailureEvent { exception: Throwable }
}
