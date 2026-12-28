//! The messages and stamps that a container makes: an `Envelope` with its
//! stamps, a `RedispatchMessage`, and the stamps that only hold their
//! constructor arguments. `AddScheduleMessengerPass` declares them for the
//! `stamps` and `transports` options of a scheduled task.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use super::{add, argument, declare_constructor, type_error};
use crate::Envelope;
use crate::redispatch_message::{RedispatchMessage, TransportNames};
use crate::stamp::{
    BusNameStamp, CausationStamp, CorrelationStamp, DelayStamp, DispatchAfterCurrentBusStamp,
    FlushBatchHandlersStamp, HandlerArgumentsStamp, RedispatchStamp, STAMP_INTERFACE,
    SerializerStamp, StampInterface, TransportNamesStamp, ValidationStamp,
};
use crate::transport::serialization::classes;

/// `new Envelope($message, $stamps)`.
fn new_envelope(arguments: &PhpArray) -> Result<Value> {
    const METHOD: &str = "Symfony\\Component\\Messenger\\Envelope::__construct";
    let message = match argument(arguments, 0, "message") {
        Value::Object(message) => message,
        other => return Err(type_error(METHOD, 1, "message", "object", &other)),
    };
    let mut stamps = Vec::new();
    match argument(arguments, 1, "stamps") {
        Value::Null => {}
        Value::Array(given) => {
            for stamp in given.values() {
                let stamp = stamp
                    .as_object()
                    .and_then(classes::to_stamp)
                    .ok_or_else(|| type_error(METHOD, 2, "stamps", STAMP_INTERFACE, stamp))?;
                stamps.push(stamp);
            }
        }
        other => return Err(type_error(METHOD, 2, "stamps", "array", &other)),
    }
    Ok(Value::Object(Envelope::new(message, stamps).into_object()))
}

/// `new RedispatchMessage($envelope, $transportNames)`.
fn new_redispatch_message(arguments: &PhpArray) -> Result<Value> {
    const METHOD: &str = "Symfony\\Component\\Messenger\\Message\\RedispatchMessage::__construct";
    let envelope = match argument(arguments, 0, "envelope") {
        Value::Object(envelope) => envelope,
        other => return Err(type_error(METHOD, 1, "envelope", "object", &other)),
    };
    let transport_names = match argument(arguments, 1, "transportNames") {
        Value::Null => TransportNames::List(Vec::new()),
        Value::String(name) => TransportNames::Name(name.to_string_lossy().into_owned()),
        Value::Array(names) => TransportNames::List(
            names
                .values()
                .filter_map(Value::to_php_string)
                .map(|name| name.to_string_lossy().into_owned())
                .collect(),
        ),
        other => {
            return Err(type_error(
                METHOD,
                2,
                "transportNames",
                "array|string",
                &other,
            ));
        }
    };
    Ok(Value::Object(
        RedispatchMessage::new(envelope, transport_names).into_object(),
    ))
}

/// Declares the stamp `class`, whose constructor only sets the properties
/// `parameters`, in this order.
fn add_stamp<T: StampInterface>(
    registry: &mut ClassRegistry,
    class: &'static str,
    parameters: &'static [&'static str],
    build: fn(&PhpArray) -> std::result::Result<T, Thrown>,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(&[STAMP_INTERFACE]),
            |known| (*known).clone(),
        )
        .with_constructor(move |arguments| {
            let mut properties = PhpArray::new();
            for (position, name) in (0..).zip(parameters) {
                let given = [
                    Key::Int(position),
                    Key::from(*name),
                    Key::from(format!("${name}").as_str()),
                ]
                .into_iter()
                .find_map(|key| arguments.get(&key));
                if let Some(value) = given {
                    let value = match (*name, value) {
                        // `(array) $transportNames`
                        ("transportNames", Value::String(_)) => {
                            Value::Array(PhpArray::list([value.clone()]))
                        }
                        _ => value.clone(),
                    };
                    properties.insert(*name, value);
                }
            }
            let stamp = build(&properties).map_err(|thrown| {
                Error::new(
                    ErrorKind::Other(thrown.class.clone()),
                    thrown.message.to_string_lossy(),
                )
            })?;
            Ok(Value::Object(Arc::new(stamp)))
        });
    registry.add_class(metadata);
    // a scheduled task names the arguments of its stamps
    if !parameters.is_empty() {
        declare_constructor(
            registry,
            class,
            parameters
                .iter()
                .map(|name| ParameterMetadata::new(name, None))
                .collect(),
        );
    }
}

/// Declares to `registry` the constructors of the messages and the stamps.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, Envelope::CLASS, new_envelope);
    add(registry, RedispatchMessage::CLASS, new_redispatch_message);

    macro_rules! stamps {
        ($($stamp:ident($($parameter:literal),*);)*) => {
            $( add_stamp(registry, $stamp::CLASS, &[$($parameter),*], $stamp::from_properties); )*
        };
    }
    stamps! {
        BusNameStamp("busName");
        CausationStamp("id");
        CorrelationStamp("id");
        DelayStamp("delay");
        DispatchAfterCurrentBusStamp();
        FlushBatchHandlersStamp("force");
        HandlerArgumentsStamp("additionalArguments");
        RedispatchStamp();
        SerializerStamp("context");
        TransportNamesStamp("transportNames");
        ValidationStamp("groups");
    }
}
