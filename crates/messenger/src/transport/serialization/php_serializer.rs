//! Port of Symfony\Component\Messenger\Transport\Serialization\PhpSerializer.php:
//! envelopes as PHP's `serialize()` writes them.
//!
//! `unserialize()` reads the classes of [`classes`](super::classes): an
//! unknown class throws through the `unserialize_callback_func`, or makes
//! an incomplete message when incomplete classes are accepted. Its
//! warnings become `\ErrorException`s, as PHP's error handler makes them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/PhpSerializer.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::error_handler::{self, E_ALL, ErrorLevel};
use php2rs_compatibility_tools::value::serialize::{self, Unserializer};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, base64};

use super::{MessageTypeAwareSerializerInterface, SerializerInterface, classes};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};
use crate::stamp::{
    BusNameStamp, HandledStamp, MessageDecodingFailedStamp, NON_SENDABLE_STAMP_INTERFACE, Stamp,
    stamp_as,
};

/// The name the `unserialize_callback_func` setting gives.
const CALLBACK: &str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer::handleUnserializeCallback";

/// `PhpSerializer`.
#[derive(Debug, Default)]
pub struct PhpSerializer {
    accept_php_incomplete_class: AtomicBool,
}

impl PhpSerializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer";

    /// `new PhpSerializer()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `acceptPhpIncompleteClass()` (internal).
    pub fn accept_php_incomplete_class(&self) {
        self.accept_php_incomplete_class
            .store(true, Ordering::SeqCst);
    }

    /// `rejectPhpIncompleteClass()` (internal).
    pub fn reject_php_incomplete_class(&self) {
        self.accept_php_incomplete_class
            .store(false, Ordering::SeqCst);
    }

    fn safely_unserialize(
        &self,
        contents: &[u8],
    ) -> std::result::Result<Option<php2rs_compatibility_tools::value::Value>, Thrown> {
        let table = classes::table(None);
        let enums = classes::enums();
        let callback = |class: &str| Err(handle_unserialize_callback(class));
        let mut unserializer = Unserializer::new(&table, &enums)
            .allow_all()
            .autoload(&classes::autoload);
        if !self.accept_php_incomplete_class.load(Ordering::SeqCst) {
            unserializer = unserializer.callback(CALLBACK, &callback);
        }
        error_handler::with_handler(
            E_ALL,
            |error| {
                if error.level == ErrorLevel::Deprecated {
                    return Ok(false);
                }
                Err(Thrown::new("ErrorException", error.message.clone(), 0)
                    .with_property("severity", Value::Int(error.level.constant())))
            },
            || unserializer.unserialize(contents),
        )
    }

    /// The message type that native `unserialize()` reads without loading
    /// a class: `Err(())` where it needed to autoload one.
    fn unserialize_message_type(body: &[u8]) -> std::result::Result<Option<String>, ()> {
        let table = classes::table(Some(&[Envelope::CLASS]));
        let enums = classes::enums();
        let attempted = std::cell::Cell::new(false);
        let guard = |_: &str| {
            attempted.set(true);
            Err(Thrown::new(
                "LogicException",
                "Autoloading is not allowed while reading the message type.",
                0,
            ))
        };
        // An incomplete object stores the name of its class in a property
        // that the payload can set too.
        let body = replace(
            body,
            b"__PHP_Incomplete_Class_Name",
            b"__PHP_Incomplete_Class_Nam_",
        );
        let (result, _) = error_handler::collect(|| {
            Unserializer::new(&table, &enums)
                .autoload(&guard)
                .unserialize(&body)
        });
        let message = match result {
            Ok(Some(Value::Object(object))) => object
                .downcast_ref::<Envelope>()
                .map(|envelope| envelope.get_message().clone()),
            _ => None,
        };
        if attempted.get() {
            return Err(());
        }
        Ok(message.map(|message| {
            if message.class() == "__PHP_Incomplete_Class" {
                match message
                    .properties()
                    .get(&"__PHP_Incomplete_Class_Name".into())
                {
                    Some(Value::String(name)) => name.to_string_lossy().into_owned(),
                    _ => String::new(),
                }
            } else {
                message.class().to_owned()
            }
        }))
    }

    /// The bus names of an envelope that failed to decode: only
    /// `Envelope` and `BusNameStamp` are made.
    fn decode_bus_name_stamps(serialized: &[u8]) -> Vec<Stamp> {
        let table = classes::table(Some(&[Envelope::CLASS, BusNameStamp::CLASS]));
        let enums = classes::enums();
        let (result, _) =
            error_handler::collect(|| Unserializer::new(&table, &enums).unserialize(serialized));
        match result {
            Ok(Some(Value::Object(object))) => {
                object
                    .downcast_ref::<Envelope>()
                    .map_or_else(Vec::new, |envelope| {
                        envelope
                            .all_of(BusNameStamp::CLASS)
                            .iter()
                            .filter(|stamp| stamp_as::<BusNameStamp>(stamp).is_some())
                            .cloned()
                            .collect()
                    })
            }
            _ => Vec::new(),
        }
    }
}

/// `handleUnserializeCallback($class)` (internal).
pub fn handle_unserialize_callback(class: &str) -> Thrown {
    Thrown::new(
        ExceptionClass::InvalidArgument.fqcn(),
        format!("Message class \"{class}\" not found during decoding."),
        0,
    )
}

/// `MessageDecodingFailedException::wrap($encodedEnvelope, $message, $code, $previous)`.
pub(super) fn wrap(
    encoded: &PhpArray,
    message: impl Into<PhpString>,
    code: i64,
    previous: Option<Throwable>,
) -> Envelope {
    let mut exception = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(encoded.clone()),
        message,
    )
    .with_code(code);
    if let Some(previous) = previous {
        exception = exception.with_previous(previous);
    }
    Envelope::new(Arc::new(exception), Vec::new())
}

const NO_BODY: &str = "Encoded envelope should have at least a \"body\", or maybe you should implement your own serializer.";

impl SerializerInterface for PhpSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        let body = match encoded_envelope.get(&"body".into()) {
            Some(Value::String(body)) if !body.as_bytes().is_empty() => body.as_bytes().to_vec(),
            _ => return Ok(wrap(encoded_envelope, NO_BODY, 0, None)),
        };
        let mut encoded = encoded_envelope.clone();
        // Decoded strictly, as getMessageType() does, so that both read
        // the same bytes.
        let body = if body.ends_with(b"}") {
            body
        } else {
            let Some(decoded) = base64::decode_strict(&body) else {
                return Ok(wrap(
                    encoded_envelope,
                    "Could not decode the envelope body: it is neither a serialized payload nor valid base64.",
                    0,
                    None,
                ));
            };
            encoded.insert("body", Value::String(PhpString::from(decoded.clone())));
            decoded
        };
        let serialized = stripslashes(&body);
        if serialized.is_empty() {
            return Ok(wrap(&encoded, NO_BODY, 0, None));
        }
        let envelope = match self.safely_unserialize(&serialized) {
            Ok(value) => value,
            Err(thrown) => {
                let message = format!(
                    "Could not decode Envelope: {}",
                    thrown.message.to_string_lossy()
                );
                let code = thrown.code;
                return Ok(
                    wrap(&encoded, message, code, Some(Arc::new(thrown) as Throwable))
                        .with(Self::decode_bus_name_stamps(&serialized)),
                );
            }
        };
        let Some(envelope) = (match &envelope {
            Some(Value::Object(object)) => object.downcast_ref::<Envelope>().cloned(),
            _ => None,
        }) else {
            return Ok(wrap(
                &encoded,
                "Could not decode message into an Envelope.",
                0,
                None,
            ));
        };
        // encoding strips these stamps, so they never come from a transport
        let mut envelope = envelope.without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE);
        if envelope.message_class() == "__PHP_Incomplete_Class" {
            // a missing class makes unserialize() throw unless incomplete
            // classes are accepted, so the body itself names this class, and
            // serialize() would write the message back under the class held
            // by its "__PHP_Incomplete_Class_Name" property
            if !self.accept_php_incomplete_class.load(Ordering::SeqCst) {
                let refused = MessengerException::new(
                    ExceptionClass::InvalidArgument,
                    "The message cannot be an instance of \"__PHP_Incomplete_Class\".",
                );
                let message = format!(
                    "Could not decode Envelope: {}",
                    refused.message.to_string_lossy()
                );
                return Ok(
                    wrap(&encoded, message, 0, Some(Arc::new(refused) as Throwable))
                        .with(Self::decode_bus_name_stamps(&serialized)),
                );
            }
            envelope = envelope.with_stamp(MessageDecodingFailedStamp::new());
        }
        Ok(envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut envelope = envelope.without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE);
        // handler results are for synchronous callers: retries only need
        // the names of the handlers that already ran
        let handled: Vec<Stamp> = envelope
            .all_of(HandledStamp::CLASS)
            .iter()
            .filter_map(|stamp| stamp_as::<HandledStamp>(stamp))
            .map(|stamp| {
                Arc::new(HandledStamp::new(Value::Null, stamp.get_handler_name())) as Stamp
            })
            .collect();
        if !handled.is_empty() {
            envelope = envelope.without_all(HandledStamp::CLASS).with(handled);
        }
        let serialized = serialize::serialize(&Value::Object(envelope.into_object()));
        let mut body = addslashes(serialized.as_bytes());
        if std::str::from_utf8(&body).is_err() {
            body = base64::encode(&body).into_bytes();
        }
        let mut encoded = PhpArray::new();
        encoded.insert("body", Value::String(PhpString::from(body)));
        Ok(encoded)
    }

    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        Some(self)
    }
}

impl MessageTypeAwareSerializerInterface for PhpSerializer {
    fn get_message_type(
        &self,
        encoded_envelope: &PhpArray,
        trigger_deprecation: bool,
    ) -> Option<String> {
        if trigger_deprecation {
            super::message_type_deprecation(&format!("{}::getMessageType", Self::CLASS));
        }

        let body = match encoded_envelope.get(&"body".into()) {
            Some(Value::String(body)) if !body.as_bytes().is_empty() => body.as_bytes().to_vec(),
            _ => return None,
        };
        let body = if body.ends_with(b"}") {
            body
        } else {
            base64::decode_strict(&body)?
        };
        let body = stripslashes(&body);

        // Fast path: no Serializable (`C:`) payload, no `S:` string: native
        // unserialize() with only Envelope allowed, autoloading refused.
        if !contains(&body, b"C:")
            && !contains(&body, b"S:")
            && let Ok(message_type) = Self::unserialize_message_type(&body)
        {
            return message_type;
        }

        // The enum cases replaced by incomplete objects of their class,
        // unless the body really carries a Serializable payload.
        if let Some(without_enum_cases) = replace_enum_cases(&body) {
            return Self::unserialize_message_type(&without_enum_cases)
                .ok()
                .flatten()
                .filter(|message_type| !message_type.is_empty());
        }

        scan_message_type(&body)
    }
}

/// The slow path of `getMessageType()`: the envelope's `message`
/// property read without `unserialize()`, so that no Serializable payload
/// is decoded.
fn scan_message_type(body: &[u8]) -> Option<String> {
    let prefix = b"O:36:\"Symfony\\Component\\Messenger\\Envelope\":";
    let rest = body.strip_prefix(&prefix[..])?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 || rest.get(digits..digits + 2) != Some(&b":{"[..]) {
        return None;
    }
    let count = parse_int(&rest[..digits]);
    let mut offset = prefix.len() + digits + 2;

    let message_keys: [&[u8]; 3] = [
        b"\0Symfony\\Component\\Messenger\\Envelope\0message",
        b"\0*\0message",
        b"message",
    ];
    let mut message_type = None;
    for _ in 0..count {
        let mut is_message_key = false;
        if body.get(offset..offset + 2) == Some(&b"s:"[..]) {
            let digits = body[offset + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits > 0 && body.get(offset + 2 + digits..offset + 4 + digits) == Some(&b":\""[..])
            {
                let name_length = parse_int(&body[offset + 2..offset + 2 + digits]);
                let name_offset = offset + 4 + digits;
                if body.get(name_offset + name_length..name_offset + name_length + 2)
                    == Some(&b"\";"[..])
                {
                    let name = &body[name_offset..name_offset + name_length];
                    is_message_key = message_keys.contains(&name);
                }
            }
        }
        if !skip_serialized_value(body, &mut offset, 4096, &mut None) {
            return None;
        }
        if is_message_key {
            // A reference (r: or R:) is not followed.
            let kind = *body.get(offset)?;
            if !matches!(kind, b'O' | b'C' | b'E') || body.get(offset + 1) != Some(&b':') {
                return None;
            }
            let digits = body[offset + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits == 0
                || body.get(offset + 2 + digits..offset + 4 + digits) != Some(&b":\""[..])
            {
                return None;
            }
            let name_length = parse_int(&body[offset + 2..offset + 2 + digits]);
            let name_offset = offset + 4 + digits;
            if name_length == 0
                || body.len() < name_offset + name_length + 1
                || body[name_offset + name_length] != b'"'
            {
                return None;
            }
            let mut name = &body[name_offset..name_offset + name_length];
            if kind == b'E' {
                // "FQCN:CaseName": only the class part matters here.
                let colon = name.iter().position(|&b| b == b':').filter(|&c| c > 0)?;
                name = &name[..colon];
            }
            // last wins, as for duplicate keys in unserialize()
            message_type = Some(String::from_utf8_lossy(name).into_owned());
        }
        if !skip_serialized_value(body, &mut offset, 4096, &mut None) {
            return None;
        }
    }
    if body.get(offset) != Some(&b'}') || body.len() > offset + 1 {
        return None;
    }
    message_type
}

/// `(int)` of ASCII digits, saturated.
fn parse_int(digits: &[u8]) -> usize {
    digits.iter().fold(0usize, |n, &d| {
        n.saturating_mul(10).saturating_add(usize::from(d - b'0'))
    })
}

/// `strspn($body, $chars, $offset)`.
fn strspn(body: &[u8], chars: &[u8], offset: usize) -> usize {
    body.get(offset..).map_or(0, |rest| {
        rest.iter().take_while(|b| chars.contains(b)).count()
    })
}

/// The enum cases of a serialized value replaced by incomplete objects of
/// their class; `None` when it carries a Serializable payload or is not
/// one serialized value.
fn replace_enum_cases(body: &[u8]) -> Option<Vec<u8>> {
    let mut offset = 0;
    let mut found = Some(Vec::new());
    if !skip_serialized_value(body, &mut offset, 4096, &mut found) || offset < body.len() {
        return None;
    }
    let mut replaced = Vec::new();
    let mut offset = 0;
    for (start, end) in found.unwrap_or_default() {
        if body[start] == b'C' {
            return None;
        }
        // E:NN:"<FQCN>:<case>"; becomes O:NN:"<FQCN>":0:{}
        let name_offset = body[start..].iter().position(|&b| b == b'"')? + start + 1;
        let name = body.get(name_offset..end.checked_sub(2)?)?;
        let colon = name.iter().position(|&b| b == b':').filter(|&c| c > 0)?;
        replaced.extend_from_slice(&body[offset..start]);
        replaced.extend_from_slice(format!("O:{colon}:\"").as_bytes());
        replaced.extend_from_slice(&name[..colon]);
        replaced.extend_from_slice(b"\":0:{}");
        offset = end;
    }
    replaced.extend_from_slice(&body[offset..]);
    Some(replaced)
}

#[expect(
    clippy::too_many_lines,
    reason = "one loop over the value kinds, as upstream's skipSerializedValue()"
)]
/// Advances `offset` past one serialized value without making any object,
/// refusing nesting deeper than `max_depth`. `found` receives the start
/// and end of the enum cases (E:) and Serializable payloads (C:).
fn skip_serialized_value(
    body: &[u8],
    offset: &mut usize,
    max_depth: usize,
    found: &mut Option<Vec<(usize, usize)>>,
) -> bool {
    let at = |i: usize| body.get(i).copied();
    // remaining[d] = values still to read at depth d (a pair counts 2)
    let mut remaining: Vec<usize> = vec![1];
    loop {
        // Close completed nesting levels (`}` per level).
        while remaining.last() == Some(&0) {
            if remaining.len() == 1 {
                return true;
            }
            if at(*offset) != Some(b'}') {
                return false;
            }
            *offset += 1;
            remaining.pop();
        }
        if let Some(last) = remaining.last_mut() {
            *last -= 1;
        }
        let Some(kind) = at(*offset) else {
            return false;
        };
        match kind {
            b'N' | b'b' | b'i' | b'd' | b'r' | b'R' => {
                let mut end = *offset + strspn(body, b"0123456789+-.:;NbidrRIFAE", *offset);
                while body[end - 1] != b';' {
                    end -= 1;
                    if end == *offset {
                        return false;
                    }
                }
                #[expect(clippy::naive_bytecount, reason = "short tokens; no new dependency")]
                let semicolons = body[*offset..end].iter().filter(|&&b| b == b';').count();
                // each further `;` is one more value read at this depth
                let Some(last) = remaining.last_mut() else {
                    return false;
                };
                let Some(left) = last.checked_sub(semicolons - 1) else {
                    // PHP's counter goes negative and never reaches 0
                    return false;
                };
                *last = left;
                *offset = end;
            }
            b'a' => {
                if at(*offset + 1) != Some(b':') {
                    return false;
                }
                let d = strspn(body, b"0123456789", *offset + 2);
                if d == 0 || at(*offset + 3 + d) != Some(b'{') || at(*offset + 2 + d) != Some(b':')
                {
                    return false;
                }
                if remaining.len() > max_depth {
                    return false;
                }
                remaining.push(parse_int(&body[*offset + 2..*offset + 2 + d]).saturating_mul(2));
                *offset += 4 + d;
            }
            b's' | b'E' | b'O' | b'C' => {
                let separator = if matches!(kind, b's' | b'E') {
                    b';'
                } else {
                    b':'
                };
                let start = *offset;
                if at(*offset + 1) != Some(b':') {
                    return false;
                }
                let d = strspn(body, b"0123456789", *offset + 2);
                if d == 0 || at(*offset + 3 + d) != Some(b'"') || at(*offset + 2 + d) != Some(b':')
                {
                    return false;
                }
                *offset = (*offset + 4 + d)
                    .saturating_add(parse_int(&body[*offset + 2..*offset + 2 + d]));
                if at(*offset + 1) != Some(separator) || at(*offset) != Some(b'"') {
                    return false;
                }
                *offset += 2;
                if separator == b';' {
                    if kind == b'E'
                        && let Some(found) = found
                    {
                        found.push((start, *offset));
                    }
                    continue;
                }
                let d = strspn(body, b"0123456789", *offset);
                if d == 0 || at(*offset + 1 + d) != Some(b'{') || at(*offset + d) != Some(b':') {
                    return false;
                }
                let count = parse_int(&body[*offset..*offset + d]);
                *offset += 2 + d;
                if kind == b'O' {
                    if remaining.len() > max_depth {
                        return false;
                    }
                    remaining.push(count.saturating_mul(2));
                } else {
                    // C: opaque payload of `count` bytes followed by `}`.
                    *offset = offset.saturating_add(count);
                    if at(*offset) != Some(b'}') {
                        return false;
                    }
                    *offset += 1;
                    if let Some(found) = found {
                        found.push((start, *offset));
                    }
                }
            }
            _ => return false,
        }
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// `str_replace($search, $replace, $subject)`.
fn replace(subject: &[u8], search: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(with);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `addslashes($text)`: a backslash before `'`, `"`, `\` and NUL (as `\0`).
pub fn addslashes(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match b {
            0 => out.extend_from_slice(b"\\0"),
            b'\'' | b'"' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            _ => out.push(b),
        }
    }
    out
}

/// `stripslashes($text)`: `\0` is NUL, `\x` is `x`, a last lone `\` is
/// dropped.
pub fn stripslashes(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.iter();
    while let Some(&b) = bytes.next() {
        if b == b'\\' {
            match bytes.next() {
                Some(b'0') => out.push(0),
                Some(&next) => out.push(next),
                None => {}
            }
        } else {
            out.push(b);
        }
    }
    out
}
