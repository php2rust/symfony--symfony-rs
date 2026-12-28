//! Messenger's stamp classes as symfony/serializer reads them: their
//! declarations (properties, constructor and getters, in PHP's order,
//! which is the order of the normalized attributes), and the conversion
//! between a stamp and an object of its class.
//!
//! A stamp is encoded as a [`ModelObject`] holding its properties, and a
//! decoded object of a stamp class becomes the stamp's Rust struct again
//! through the class table of `unserialize()`
//! ([`classes::build_stamp`]). An object of a class without a Rust
//! struct (a test's own stamp) stays a [`ModelObject`].
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{MethodInfo, Visibility};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_clock::Clock;

use super::class_model::{ClassModel, ModelObject};
use super::classes;
use crate::stamp::{
    BatchStamp, BusNameStamp, CausationStamp, ChainStamp, ConsumedByWorkerStamp, CorrelationStamp,
    DelayStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp, ErrorDetailsStamp,
    FailedMessageStamp, FlushBatchHandlersStamp, HandledStamp, HandlerArgumentsStamp,
    MessageDecodingFailedStamp, MessageIdStamp, NON_SENDABLE_STAMP_INTERFACE, OutboxStamp,
    PROPAGATED_STAMP_INTERFACE, ReceivedStamp, RedeliveryStamp, RedispatchStamp,
    RouterContextStamp, STAMP_INTERFACE, SentForRetryStamp, SentStamp, SentToFailureTransportStamp,
    SerializedMessageStamp, SerializerStamp, Stamp, TransportMessageIdStamp, TransportNamesStamp,
    TrustStamp, UnverifiedDecodingFailureStamp, ValidationStamp,
};

const PRIVATE: Visibility = Visibility::Private;

/// `FlattenException`.
const FLATTEN_EXCEPTION: &str = "Symfony\\Component\\ErrorHandler\\Exception\\FlattenException";

fn stamp(class: &str) -> ClassModel {
    ClassModel::new(class).implements(STAMP_INTERFACE)
}

/// A stamp with one promoted `$id`.
fn id_stamp(class: &str) -> ClassModel {
    stamp(class)
        .promoted(PRIVATE, "string", "id")
        .getter("getId", "string", "id")
}

/// The sendable stamps: what a transport carries.
fn sendable() -> Vec<ClassModel> {
    #[cfg_attr(
        not(feature = "lock"),
        expect(unused_mut, reason = "only feature lock adds a model")
    )]
    let mut models = vec![
        stamp(BusNameStamp::CLASS)
            .promoted(PRIVATE, "string", "busName")
            .getter("getBusName", "string", "busName"),
        id_stamp(CausationStamp::CLASS),
        ClassModel::new(CorrelationStamp::CLASS)
            .implements(PROPAGATED_STAMP_INTERFACE)
            .implements(STAMP_INTERFACE)
            .promoted(PRIVATE, "string", "id")
            .getter("getId", "string", "id"),
        stamp(DelayStamp::CLASS)
            .promoted(PRIVATE, "int", "delay")
            .getter("getDelay", "int", "delay"),
        stamp(ErrorDetailsStamp::CLASS)
            .promoted(PRIVATE, "string", "exceptionClass")
            .promoted(PRIVATE, "string|int", "exceptionCode")
            .promoted(PRIVATE, "string", "exceptionMessage")
            .promoted(
                PRIVATE,
                &format!("?{FLATTEN_EXCEPTION}"),
                "flattenException",
            )
            .optional(Value::Null)
            .getter("getExceptionClass", "string", "exceptionClass")
            .getter("getExceptionCode", "string|int", "exceptionCode")
            .getter("getExceptionMessage", "string", "exceptionMessage")
            .getter(
                "getFlattenException",
                &format!("?{FLATTEN_EXCEPTION}"),
                "flattenException",
            ),
        stamp(HandledStamp::CLASS)
            .promoted(PRIVATE, "mixed", "result")
            .promoted(PRIVATE, "string", "handlerName")
            .getter("getResult", "mixed", "result")
            .getter("getHandlerName", "string", "handlerName"),
        stamp(MessageDecodingFailedStamp::CLASS),
        id_stamp(MessageIdStamp::CLASS),
        stamp(OutboxStamp::CLASS)
            .promoted(PRIVATE, "string", "transportName")
            .promoted(PRIVATE, "array", "senderStamps")
            .optional(Value::Array(PhpArray::new()))
            .getter("getTransportName", "string", "transportName")
            .getter("getSenderStamps", "array", "senderStamps"),
        redelivery_stamp(),
        router_context_stamp(),
        stamp(SentToFailureTransportStamp::CLASS)
            .promoted(PRIVATE, "string", "originalReceiverName")
            .getter("getOriginalReceiverName", "string", "originalReceiverName"),
        stamp(SerializerStamp::CLASS)
            .promoted(PRIVATE, "array", "context")
            .getter("getContext", "array", "context"),
        stamp(TransportMessageIdStamp::CLASS)
            .promoted(PRIVATE, "mixed", "id")
            .getter("getId", "mixed", "id"),
        stamp(TransportNamesStamp::CLASS)
            .property(PRIVATE, "array", "transportNames")
            .parameter("array|string", "transportNames", None)
            .method(MethodInfo::new("__construct"), |this, arguments| {
                // (array) $transportNames
                let names = match arguments.first() {
                    Some(Value::Array(names)) => names.clone(),
                    Some(other) => PhpArray::list([other.clone()]),
                    None => PhpArray::new(),
                };
                this.set("transportNames", Value::Array(names));
                Ok(Value::Null)
            })
            .getter("getTransportNames", "array", "transportNames"),
        stamp(ValidationStamp::CLASS)
            .promoted(
                PRIVATE,
                "Symfony\\Component\\Validator\\Constraints\\GroupSequence|array",
                "groups",
            )
            .getter(
                "getGroups",
                "Symfony\\Component\\Validator\\Constraints\\GroupSequence|array",
                "groups",
            ),
    ];
    #[cfg(feature = "lock")]
    models.push(deduplicate_stamp());
    models
}

/// `RedeliveryStamp`: `redeliveredAt` is declared before the promoted
/// `retryCount`, and defaults to the clock's now.
fn redelivery_stamp() -> ClassModel {
    stamp(RedeliveryStamp::CLASS)
        .property(PRIVATE, "DateTimeInterface", "redeliveredAt")
        .promoted(PRIVATE, "int", "retryCount")
        .parameter("?DateTimeInterface", "redeliveredAt", Some(Value::Null))
        .method(MethodInfo::new("__construct"), |this, arguments| {
            this.set(
                "retryCount",
                arguments.first().cloned().unwrap_or(Value::Null),
            );
            let at = match arguments.get(1) {
                Some(Value::Object(at)) => Value::Object(Arc::clone(at)),
                _ => Value::Object(php2rs_compatibility_tools::value::value::new_object(
                    Clock::get().now(),
                )),
            };
            this.set("redeliveredAt", at);
            Ok(Value::Null)
        })
        .getter("getRetryCount", "int", "retryCount")
        .getter("getRedeliveredAt", "DateTimeInterface", "redeliveredAt")
}

fn router_context_stamp() -> ClassModel {
    let fields = [
        ("string", "baseUrl", "getBaseUrl"),
        ("string", "method", "getMethod"),
        ("string", "host", "getHost"),
        ("string", "scheme", "getScheme"),
        ("int", "httpPort", "getHttpPort"),
        ("int", "httpsPort", "getHttpsPort"),
        ("string", "pathInfo", "getPathInfo"),
        ("string", "queryString", "getQueryString"),
    ];
    let mut model = stamp(RouterContextStamp::CLASS).property(PRIVATE, "array", "parameters");
    for (ty, name, _) in fields {
        model = model.promoted(PRIVATE, ty, name);
    }
    model = model
        .parameter("array", "parameters", Some(Value::Array(PhpArray::new())))
        .method(MethodInfo::new("__construct"), move |this, arguments| {
            for ((_, name, _), value) in fields.iter().zip(arguments) {
                this.set(name, value.clone());
            }
            this.set(
                "parameters",
                arguments
                    .get(fields.len())
                    .cloned()
                    .unwrap_or_else(|| Value::Array(PhpArray::new())),
            );
            Ok(Value::Null)
        });
    for (ty, name, getter) in fields {
        model = model.getter(getter, ty, name);
    }
    model.getter("getParameters", "array", "parameters")
}

/// `DeduplicateStamp`: `key` is declared before the promoted `ttl` and
/// `onlyDeduplicateInQueue`; the constructor takes `string|Key`.
#[cfg(feature = "lock")]
fn deduplicate_stamp() -> ClassModel {
    use crate::stamp::DeduplicateStamp;
    const KEY: &str = symfony_lock::key::CLASS;
    stamp(DeduplicateStamp::CLASS)
        .property(PRIVATE, KEY, "key")
        .parameter(&format!("{KEY}|string"), "key", None)
        .promoted(PRIVATE, "?float", "ttl")
        .optional(Value::Float(300.0))
        .promoted(PRIVATE, "bool", "onlyDeduplicateInQueue")
        .optional(Value::Bool(false))
        .method(MethodInfo::new("__construct"), |this, arguments| {
            // \is_string($key) ? new Key($key) : $key
            let key = match arguments.first() {
                Some(Value::String(resource)) => {
                    symfony_lock::Key::new(resource.to_string_lossy()).to_value()
                }
                Some(key) => key.clone(),
                None => Value::Null,
            };
            this.set("key", key);
            this.set(
                "ttl",
                arguments.get(1).cloned().unwrap_or(Value::Float(300.0)),
            );
            this.set(
                "onlyDeduplicateInQueue",
                arguments.get(2).cloned().unwrap_or(Value::Bool(false)),
            );
            Ok(Value::Null)
        })
        .getter("onlyDeduplicateInQueue", "bool", "onlyDeduplicateInQueue")
        .getter("getKey", KEY, "key")
        .getter("getTtl", "?float", "ttl")
}

/// The stamps that senders drop: only their interfaces matter.
fn non_sendable() -> Vec<ClassModel> {
    [
        ConsumedByWorkerStamp::CLASS,
        DispatchAfterCurrentBusStamp::CLASS,
        FlushBatchHandlersStamp::CLASS,
        HandlerArgumentsStamp::CLASS,
        ReceivedStamp::CLASS,
        SentForRetryStamp::CLASS,
        SentStamp::CLASS,
        SerializedMessageStamp::CLASS,
        BatchStamp::CLASS,
        RedispatchStamp::CLASS,
        TrustStamp::CLASS,
        UnverifiedDecodingFailureStamp::CLASS,
        "Symfony\\Component\\Messenger\\Stamp\\AckStamp",
        "Symfony\\Component\\Messenger\\Stamp\\NoAutoAckStamp",
    ]
    .into_iter()
    .map(|class| stamp(class).implements(NON_SENDABLE_STAMP_INTERFACE))
    .collect()
}

/// `GroupSequence`, the type of a `ValidationStamp`'s groups.
#[cfg(feature = "validator")]
fn group_sequence() -> ClassModel {
    const CLASS: &str = symfony_validator::constraints::group_sequence::GroupSequence::CLASS;
    ClassModel::new(CLASS)
        .property(Visibility::Public, "array", "groups")
        .property(Visibility::Public, "bool", "cascadeCurrentGroup")
        .parameter("array", "groups", None)
        .parameter("bool", "cascadeCurrentGroup", Some(Value::Bool(false)))
}

/// Declares messenger's stamp classes (once).
pub fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for model in sendable().into_iter().chain(non_sendable()) {
            model.declare();
        }
        // MessageStampNormalizer reads the messages of these stamps, which
        // are no models
        for class in [
            ChainStamp::CLASS,
            DispatchOnFailureStamp::CLASS,
            FailedMessageStamp::CLASS,
        ] {
            let info = php2rs_compatibility_tools::value::reflection::ClassInfo::new(class)
                .implements(STAMP_INTERFACE);
            classes::register_class_info(&info);
            symfony_type_info::class_table::declare_class(info);
        }
        #[cfg(feature = "validator")]
        group_sequence().declare();
        // the type of DeduplicateStamp::$key, which LockKeyNormalizer
        // creates
        #[cfg(feature = "lock")]
        if !symfony_type_info::class_table::class_exists(symfony_lock::key::CLASS) {
            symfony_type_info::class_table::declare_class(
                php2rs_compatibility_tools::value::reflection::ClassInfo::new(
                    symfony_lock::key::CLASS,
                )
                .implements("Stringable"),
            );
        }
        // the type of ErrorDetailsStamp::$flattenException, which
        // FlattenExceptionNormalizer creates
        if !symfony_type_info::class_table::class_exists(FLATTEN_EXCEPTION) {
            symfony_type_info::class_table::declare_class(
                php2rs_compatibility_tools::value::reflection::ClassInfo::new(FLATTEN_EXCEPTION),
            );
        }
    });
}

/// The models of the sendable stamps (and of `GroupSequence`), for a
/// check against PHP's reflection.
pub fn sendable_models() -> Vec<ClassModel> {
    #[cfg_attr(
        not(feature = "validator"),
        expect(unused_mut, reason = "only feature validator adds a model")
    )]
    let mut models = sendable();
    #[cfg(feature = "validator")]
    models.push(group_sequence());
    models
}

/// A stamp as the object the serializer normalizes.
pub fn to_object(stamp: &Stamp) -> Object {
    if (&**stamp as &dyn PhpObject)
        .downcast_ref::<ModelObject>()
        .is_none()
        && let Some(model) = ClassModel::of(stamp.class())
    {
        let properties = to_models(&stamp.properties());
        return Arc::new(ModelObject::with_properties(model, &properties));
    }
    Arc::clone(stamp) as Object
}

/// A denormalized object of a stamp class as the stamp.
///
/// # Errors
///
/// What rebuilding the stamp's struct throws (a property of another
/// type).
pub fn from_object(object: &Object) -> Result<Option<Stamp>, Thrown> {
    if let Some(model) = object.downcast_ref::<ModelObject>() {
        let values = from_models(&model.values())?;
        if let Some(stamp) = classes::build_stamp(model.model().class(), &values) {
            return stamp.map(Some);
        }
        return Ok(object_stamp(object));
    }
    Ok(classes::to_stamp(object))
}

/// A [`ModelObject`] as a stamp.
fn object_stamp(object: &Object) -> Option<Stamp> {
    let model = object.downcast_ref::<ModelObject>()?;
    let copy = ModelObject::with_properties(Arc::clone(model.model()), &model.values());
    Some(Arc::new(copy))
}

/// The objects among `properties` that the serializer reads with
/// reflection (a `GroupSequence`), as [`ModelObject`]s.
fn to_models(properties: &PhpArray) -> PhpArray {
    let mut converted = PhpArray::new();
    for (key, value) in properties.iter() {
        let value = match value {
            Value::Object(object)
                if object.downcast_ref::<ModelObject>().is_none()
                    && object.class_info().is_none() =>
            {
                ClassModel::of(object.class()).map_or_else(
                    || value.clone(),
                    |model| {
                        Value::Object(Arc::new(ModelObject::with_properties(
                            model,
                            &object.properties(),
                        )))
                    },
                )
            }
            _ => value.clone(),
        };
        converted.insert(key.clone(), value);
    }
    converted
}

/// The [`ModelObject`]s among `properties` whose class `unserialize()`
/// rebuilds (a `GroupSequence`), as those objects.
fn from_models(properties: &PhpArray) -> Result<PhpArray, Thrown> {
    let mut converted = PhpArray::new();
    for (key, value) in properties.iter() {
        let value = match value {
            Value::Object(object) => match object.downcast_ref::<ModelObject>() {
                Some(model) => {
                    match classes::build_object(model.model().class(), &model.values()) {
                        Some(rebuilt) => Value::Object(rebuilt?),
                        None => value.clone(),
                    }
                }
                None => value.clone(),
            },
            _ => value.clone(),
        };
        converted.insert(key.clone(), value);
    }
    Ok(converted)
}
