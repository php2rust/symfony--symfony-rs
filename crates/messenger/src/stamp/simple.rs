//! The stamps that only hold their constructor arguments.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/BusNameStamp.php Stamp/CausationStamp.php Stamp/CorrelationStamp.php Stamp/ConsumedByWorkerStamp.php Stamp/DispatchAfterCurrentBusStamp.php Stamp/FlushBatchHandlersStamp.php Stamp/HandlerArgumentsStamp.php Stamp/MessageDecodingFailedStamp.php Stamp/MessageIdStamp.php Stamp/OutboxStamp.php Stamp/ReceivedStamp.php Stamp/RedispatchStamp.php Stamp/RouterContextStamp.php Stamp/SentForRetryStamp.php Stamp/SentStamp.php Stamp/SentToFailureTransportStamp.php Stamp/SerializedMessageStamp.php Stamp/SerializerStamp.php Stamp/TransportMessageIdStamp.php Stamp/TransportNamesStamp.php Stamp/ValidationStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::{PROPAGATED_STAMP_INTERFACE, StampInterface, private_properties, stamp_instance_of};
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

/// A property as a PHP value.
trait ToValue {
    fn to_value(&self) -> Value;
}

impl ToValue for String {
    fn to_value(&self) -> Value {
        Value::from(self.as_str())
    }
}

impl ToValue for i64 {
    fn to_value(&self) -> Value {
        Value::Int(*self)
    }
}

impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl ToValue for PhpArray {
    fn to_value(&self) -> Value {
        Value::Array(self.clone())
    }
}

impl ToValue for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
}

impl ToValue for Option<String> {
    fn to_value(&self) -> Value {
        self.as_deref().map_or(Value::Null, Value::from)
    }
}

impl ToValue for Vec<String> {
    fn to_value(&self) -> Value {
        Value::Array(PhpArray::list(
            self.iter().map(|name| Value::from(name.as_str())),
        ))
    }
}

/// A property from an unserialized PHP value, with its declared type:
/// `None` where PHP's typed property refuses the value.
pub(super) trait FromValue: Sized {
    const TYPE: &'static str;
    fn from_value(value: &Value) -> Option<Self>;
}

impl FromValue for String {
    const TYPE: &'static str = "string";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::String(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }
    }
}

impl FromValue for i64 {
    const TYPE: &'static str = "int";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
}

impl FromValue for bool {
    const TYPE: &'static str = "bool";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

impl FromValue for PhpArray {
    const TYPE: &'static str = "array";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Array(a) => Some(a.clone()),
            _ => None,
        }
    }
}

impl FromValue for Value {
    const TYPE: &'static str = "mixed";

    fn from_value(value: &Value) -> Option<Self> {
        Some(value.clone())
    }
}

impl FromValue for Option<String> {
    const TYPE: &'static str = "?string";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Null => Some(None),
            other => String::from_value(other).map(Some),
        }
    }
}

/// A list of names; an element that is not a string is refused, as the
/// Rust type cannot hold it.
impl FromValue for Vec<String> {
    const TYPE: &'static str = "array";

    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Array(a) => a.iter().map(|(_, v)| String::from_value(v)).collect(),
            _ => None,
        }
    }
}

/// The property `property` of `class`, as `unserialize()` assigns it.
pub(super) fn assign<T: FromValue>(
    class: &str,
    property: &str,
    value: &Value,
) -> Result<T, Thrown> {
    T::from_value(value).ok_or_else(|| type_error(class, property, T::TYPE, value))
}

/// A stamp class: a struct of its private properties, their getters, and
/// its `PhpObject` view.
macro_rules! stamp_class {
    (
        $(#[$meta:meta])*
        $name:ident, non_sendable: $non_sendable:expr, $(implements: $interface:expr,)?
        { $( $(#[$field_meta:meta])* $field:ident: $ty:ty => $php:literal, $getter:ident $(= $default:expr)?; )* }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            $( $(#[$field_meta])* pub(crate) $field: $ty, )*
        }

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Messenger\\Stamp\\", stringify!($name));

            $(
                #[doc = concat!("`", $php, "`.")]
                pub const fn $getter(&self) -> &$ty {
                    &self.$field
                }
            )*
        }

        impl $name {
            /// The stamp `unserialize()` rebuilds from its properties.
            ///
            /// # Errors
            ///
            /// PHP's `TypeError` for a property of another type, and an
            /// `Error` for one the data did not set.
            #[allow(unused_mut, unused_variables, reason = "a stamp without properties")]
            pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
                $( let mut $field: Option<$ty> = None; )*
                for (name, value) in declared(properties, Self::CLASS) {
                    match name.as_str() {
                        $( $php => $field = Some(assign(Self::CLASS, $php, &value)?), )*
                        _ => {}
                    }
                }
                Ok(Self {
                    $( $field: $field $(.or_else(|| Some($default)))? .ok_or_else(|| uninitialized(Self::CLASS, $php))?, )*
                })
            }
        }

        impl PhpObject for $name {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn methods(&self) -> Vec<String> {
                crate::stamp::getter_names(self)
            }

            fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
                crate::stamp::call_getter(self, name)
            }

            fn properties(&self) -> PhpArray {
                private_properties(
                    Self::CLASS,
                    vec![$( ($php, ToValue::to_value(&self.$field)), )*],
                )
            }

            fn instance_of(&self, class: &str) -> bool {
                stamp_instance_of(class, $non_sendable) $(|| class == $interface)?
            }
        }

        impl StampInterface for $name {}
    };
}

stamp_class! {
    /// The name of the bus that dispatched the message.
    #[derive(Eq)]
    BusNameStamp, non_sendable: false, { bus_name: String => "busName", get_bus_name; }
}

impl BusNameStamp {
    /// `new BusNameStamp($busName)`.
    pub fn new(bus_name: impl Into<String>) -> Self {
        Self {
            bus_name: bus_name.into(),
        }
    }
}

stamp_class! {
    /// Marks a message the worker received.
    #[derive(Eq, Default)]
    ConsumedByWorkerStamp, non_sendable: true, {}
}

stamp_class! {
    /// Dispatch the message after the current bus has finished.
    #[derive(Eq, Default)]
    DispatchAfterCurrentBusStamp, non_sendable: true, {}
}

stamp_class! {
    /// Asks batch handlers to flush, with or without `force`.
    #[derive(Eq)]
    FlushBatchHandlersStamp, non_sendable: true, { force: bool => "force", force; }
}

impl FlushBatchHandlersStamp {
    /// `new FlushBatchHandlersStamp($force)`.
    pub const fn new(force: bool) -> Self {
        Self { force }
    }
}

stamp_class! {
    /// More arguments for the handlers, after the message.
    HandlerArgumentsStamp, non_sendable: true, {
        additional_arguments: PhpArray => "additionalArguments", get_additional_arguments;
    }
}

impl HandlerArgumentsStamp {
    /// `new HandlerArgumentsStamp($additionalArguments)`.
    pub const fn new(additional_arguments: PhpArray) -> Self {
        Self {
            additional_arguments,
        }
    }
}

stamp_class! {
    /// Marks a message whose decoding failed.
    #[derive(Eq, Default)]
    MessageDecodingFailedStamp, non_sendable: false, {}
}

stamp_class! {
    /// The transport the message was received from.
    #[derive(Eq)]
    ReceivedStamp, non_sendable: true, { transport_name: String => "transportName", get_transport_name; }
}

impl ReceivedStamp {
    /// `new ReceivedStamp($transportName)`.
    pub fn new(transport_name: impl Into<String>) -> Self {
        Self {
            transport_name: transport_name.into(),
        }
    }
}

stamp_class! {
    /// The router context of the request that dispatched the message.
    RouterContextStamp, non_sendable: false, {
        base_url: String => "baseUrl", get_base_url;
        method: String => "method", get_method;
        host: String => "host", get_host;
        scheme: String => "scheme", get_scheme;
        http_port: i64 => "httpPort", get_http_port;
        https_port: i64 => "httpsPort", get_https_port;
        path_info: String => "pathInfo", get_path_info;
        query_string: String => "queryString", get_query_string;
        /// Stamps serialized before this property existed get an empty array.
        parameters: PhpArray => "parameters", get_parameters = PhpArray::new();
    }
}

impl RouterContextStamp {
    /// `new RouterContextStamp(...)`.
    #[expect(
        clippy::too_many_arguments,
        clippy::similar_names,
        reason = "upstream's constructor"
    )]
    pub fn new(
        base_url: impl Into<String>,
        method: impl Into<String>,
        host: impl Into<String>,
        scheme: impl Into<String>,
        http_port: i64,
        https_port: i64,
        path_info: impl Into<String>,
        query_string: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into(),
            method: method.into(),
            host: host.into(),
            scheme: scheme.into(),
            http_port,
            https_port,
            path_info: path_info.into(),
            query_string: query_string.into(),
            parameters: PhpArray::new(),
        }
    }

    /// The same with `$parameters`.
    #[must_use]
    pub fn with_parameters(mut self, parameters: PhpArray) -> Self {
        self.parameters = parameters;
        self
    }
}

stamp_class! {
    /// Whether the message was sent for retry (`isSent`, public).
    #[derive(Eq)]
    SentForRetryStamp, non_sendable: true, { is_sent: bool => "isSent", is_sent; }
}

impl SentForRetryStamp {
    /// `new SentForRetryStamp($isSent)`.
    pub const fn new(is_sent: bool) -> Self {
        Self { is_sent }
    }
}

stamp_class! {
    /// The sender a message was sent with.
    #[derive(Eq)]
    SentStamp, non_sendable: true, {
        sender_class: String => "senderClass", get_sender_class;
        sender_alias: Option<String> => "senderAlias", get_sender_alias;
    }
}

impl SentStamp {
    /// `new SentStamp($senderClass, $senderAlias)`.
    pub fn new(sender_class: impl Into<String>, sender_alias: Option<String>) -> Self {
        Self {
            sender_class: sender_class.into(),
            sender_alias,
        }
    }
}

stamp_class! {
    /// The receiver a message came from before it went to the failure
    /// transport.
    #[derive(Eq)]
    SentToFailureTransportStamp, non_sendable: false, {
        original_receiver_name: String => "originalReceiverName", get_original_receiver_name;
    }
}

impl SentToFailureTransportStamp {
    /// `new SentToFailureTransportStamp($originalReceiverName)`.
    pub fn new(original_receiver_name: impl Into<String>) -> Self {
        Self {
            original_receiver_name: original_receiver_name.into(),
        }
    }
}

stamp_class! {
    /// The message as its transport serialized it.
    #[derive(Eq)]
    SerializedMessageStamp, non_sendable: true, {
        serialized_message: String => "serializedMessage", get_serialized_message;
    }
}

impl SerializedMessageStamp {
    /// `new SerializedMessageStamp($serializedMessage)`.
    pub fn new(serialized_message: impl Into<String>) -> Self {
        Self {
            serialized_message: serialized_message.into(),
        }
    }
}

stamp_class! {
    /// The serializer context for the message.
    SerializerStamp, non_sendable: false, { context: PhpArray => "context", get_context; }
}

impl SerializerStamp {
    /// `new SerializerStamp($context)`.
    pub const fn new(context: PhpArray) -> Self {
        Self { context }
    }
}

stamp_class! {
    /// The id the transport gave the message.
    TransportMessageIdStamp, non_sendable: false, { id: Value => "id", get_id; }
}

impl TransportMessageIdStamp {
    /// `new TransportMessageIdStamp($id)`.
    pub const fn new(id: Value) -> Self {
        Self { id }
    }
}

stamp_class! {
    /// The transports to send the message to, instead of the routing.
    #[derive(Eq)]
    TransportNamesStamp, non_sendable: false, {
        transport_names: Vec<String> => "transportNames", get_transport_names;
    }
}

impl TransportNamesStamp {
    /// `new TransportNamesStamp($transportNames)`: one name or a list
    /// (`(array)`).
    pub fn new(transport_names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            transport_names: transport_names.into_iter().map(Into::into).collect(),
        }
    }
}

stamp_class! {
    /// The validation groups (an array, or a `GroupSequence` object).
    ValidationStamp, non_sendable: false, { groups: Value => "groups", get_groups; }
}

impl ValidationStamp {
    /// `new ValidationStamp($groups)`.
    pub const fn new(groups: Value) -> Self {
        Self { groups }
    }
}

stamp_class! {
    /// The id of the message whose handling caused this one to be
    /// dispatched.
    #[derive(Eq)]
    CausationStamp, non_sendable: false, { id: String => "id", get_id; }
}

impl CausationStamp {
    /// `new CausationStamp($id)`.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

stamp_class! {
    /// Ties together the messages of one flow, whatever the buses and
    /// transports they travel through: every message dispatched while the
    /// message that carries it is handled gets it too.
    #[derive(Eq)]
    CorrelationStamp, non_sendable: false, implements: PROPAGATED_STAMP_INTERFACE, {
        id: String => "id", get_id;
    }
}

impl CorrelationStamp {
    /// `new CorrelationStamp($id)`.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

stamp_class! {
    /// The id of the message itself, which stays the same across retries
    /// and transports ([`TransportMessageIdStamp`] is one delivery in one
    /// transport).
    #[derive(Eq)]
    MessageIdStamp, non_sendable: false, { id: String => "id", get_id; }
}

impl MessageIdStamp {
    /// `new MessageIdStamp($id)`.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

stamp_class! {
    /// The transport that a message stored in an outbox must be forwarded
    /// to, and its sender stamps (`serialize()`, base64) by class.
    OutboxStamp, non_sendable: false, {
        transport_name: String => "transportName", get_transport_name;
        sender_stamps: PhpArray => "senderStamps", get_sender_stamps;
    }
}

impl OutboxStamp {
    /// `new OutboxStamp($transportName, $senderStamps)`.
    pub fn new(transport_name: impl Into<String>, sender_stamps: PhpArray) -> Self {
        Self {
            transport_name: transport_name.into(),
            sender_stamps,
        }
    }
}

stamp_class! {
    /// Makes a worker send the message it received to its senders instead
    /// of handling it. A transport that yields messages created in this
    /// process adds it with [`TrustStamp::trusted()`](super::TrustStamp).
    #[derive(Eq, Default)]
    RedispatchStamp, non_sendable: true, {}
}

impl RedispatchStamp {
    /// `new RedispatchStamp()`.
    pub const fn new() -> Self {
        Self {}
    }
}

impl ConsumedByWorkerStamp {
    /// `new ConsumedByWorkerStamp()`.
    pub const fn new() -> Self {
        Self {}
    }
}

impl DispatchAfterCurrentBusStamp {
    /// `new DispatchAfterCurrentBusStamp()`.
    pub const fn new() -> Self {
        Self {}
    }
}

impl MessageDecodingFailedStamp {
    /// `new MessageDecodingFailedStamp()`.
    pub const fn new() -> Self {
        Self {}
    }
}
