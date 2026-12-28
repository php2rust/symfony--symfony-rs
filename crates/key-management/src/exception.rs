//! Port of Symfony\Component\KeyManagement\Exception\*.php.
//!
//! Every method of the component gives PHP's exceptions as
//! [`Thrown`] values, because a client of an application can throw
//! anything. This module makes the component's own ones, and
//! [`is_a`] answers `$e instanceof $class` for them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Exception/ExceptionInterface.php Exception/DataKeyNotFoundException.php Exception/DecryptionFailedException.php Exception/InvalidArgumentException.php Exception/KeyNotFoundException.php Exception/LogicException.php Exception/RuntimeException.php Exception/UnsupportedOperationException.php Exception/UnsupportedSchemeException.php

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpString, Thrown};

use crate::dsn::Dsn;

/// A result of the component: PHP's exception is the error.
pub type Result<T, E = Thrown> = std::result::Result<T, E>;

/// `ExceptionInterface::class`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\ExceptionInterface";
/// `DataKeyNotFoundException::class`.
pub const DATA_KEY_NOT_FOUND: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\DataKeyNotFoundException";
/// `DecryptionFailedException::class`.
pub const DECRYPTION_FAILED: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\DecryptionFailedException";
/// `InvalidArgumentException::class`.
pub const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\InvalidArgumentException";
/// `KeyNotFoundException::class`.
pub const KEY_NOT_FOUND: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\KeyNotFoundException";
/// `LogicException::class`.
pub const LOGIC: &str = "Symfony\\Component\\KeyManagement\\Exception\\LogicException";
/// `RuntimeException::class`.
pub const RUNTIME: &str = "Symfony\\Component\\KeyManagement\\Exception\\RuntimeException";
/// `UnsupportedOperationException::class`.
pub const UNSUPPORTED_OPERATION: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\UnsupportedOperationException";
/// `UnsupportedSchemeException::class`.
pub const UNSUPPORTED_SCHEME: &str =
    "Symfony\\Component\\KeyManagement\\Exception\\UnsupportedSchemeException";

/// The class of a failure that a KMIP server reports. The bridge
/// symfony/kmip-key-management throws it; the name is here because
/// [`is_a`] knows its parent.
pub const OPERATION_FAILED: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\Kmip\\OperationFailed";
/// The class of the KMIP bridge for an item that does not fit in a frame.
pub const FRAME_TOO_LARGE: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\Kmip\\FrameTooLarge";

/// Joins the parts of a message that holds bytes of the caller.
pub fn text(parts: &[&[u8]]) -> PhpString {
    PhpString::from(parts.concat())
}

/// `new $class($message, 0, $previous)`.
fn exception(class: &str, message: impl Into<PhpString>, previous: Option<Thrown>) -> Thrown {
    let mut thrown = Thrown::new(class, message, 0);
    thrown.previous = previous.map(Box::new);
    thrown
}

/// `new RuntimeException($message)`.
pub fn runtime(message: impl Into<PhpString>) -> Thrown {
    exception(RUNTIME, message, None)
}

/// `new RuntimeException($message, 0, $previous)`.
pub fn runtime_from(message: impl Into<PhpString>, previous: Thrown) -> Thrown {
    exception(RUNTIME, message, Some(previous))
}

/// `new LogicException($message)`.
pub fn logic(message: impl Into<PhpString>) -> Thrown {
    exception(LOGIC, message, None)
}

/// `new InvalidArgumentException($message)`.
pub fn invalid_argument(message: impl Into<PhpString>) -> Thrown {
    exception(INVALID_ARGUMENT, message, None)
}

/// `new InvalidArgumentException($message, 0, $previous)`.
pub fn invalid_argument_from(message: impl Into<PhpString>, previous: Thrown) -> Thrown {
    exception(INVALID_ARGUMENT, message, Some(previous))
}

/// `new DecryptionFailedException($previous)`: the message never says why,
/// as an attacker who can tell a wrong key from a wrong AAD or a changed
/// ciphertext has an oracle.
pub fn decryption_failed(previous: Option<Thrown>) -> Thrown {
    exception(DECRYPTION_FAILED, "Decryption failed.", previous)
}

/// `new KeyNotFoundException($keyId, $previous)`: the KMS does not know
/// the master key.
pub fn key_not_found(key_id: &[u8], previous: Option<Thrown>) -> Thrown {
    exception(
        KEY_NOT_FOUND,
        text(&[b"Key \"", key_id, b"\" was not found in the KMS."]),
        previous,
    )
}

/// `new DataKeyNotFoundException($reference, $previous)`: a payload refers
/// to a data key that its store does not hold.
pub fn data_key_not_found(reference: &[u8], previous: Option<Thrown>) -> Thrown {
    exception(
        DATA_KEY_NOT_FOUND,
        text(&[
            b"Data key \"",
            &bin2hex(reference),
            b"\" was not found in the store.",
        ]),
        previous,
    )
}

/// `new UnsupportedOperationException($message)`.
pub fn unsupported_operation(message: impl Into<PhpString>) -> Thrown {
    exception(UNSUPPORTED_OPERATION, message, None)
}

/// `new UnsupportedSchemeException($dsn, $supportedSchemes)`.
pub fn unsupported_scheme(dsn: &Dsn, supported_schemes: &[&str]) -> Thrown {
    let scheme = &dsn.scheme;
    let message = if supported_schemes.is_empty() {
        format!("The \"{scheme}\" scheme is not supported.")
    } else {
        format!(
            "The \"{scheme}\" scheme is not supported; supported schemes are: \"{}\".",
            supported_schemes.join("\", \"")
        )
    };
    exception(UNSUPPORTED_SCHEME, message, None)
}

/// The parent of each class of the component, and of PHP's classes that
/// they extend.
fn parent(class: &str) -> Option<&'static str> {
    Some(match class {
        DATA_KEY_NOT_FOUND
        | DECRYPTION_FAILED
        | KEY_NOT_FOUND
        | UNSUPPORTED_OPERATION
        | OPERATION_FAILED
        | FRAME_TOO_LARGE => RUNTIME,
        UNSUPPORTED_SCHEME => INVALID_ARGUMENT,
        RUNTIME => "RuntimeException",
        INVALID_ARGUMENT => "InvalidArgumentException",
        LOGIC | "InvalidArgumentException" => "LogicException",
        "RuntimeException" | "LogicException" => "Exception",
        _ => return None,
    })
}

/// `$e instanceof $class`.
pub fn is_a(e: &Thrown, class: &str) -> bool {
    let mut current = e.class.as_str();
    loop {
        if current == class
            || (class == EXCEPTION_INTERFACE
                && matches!(current, RUNTIME | INVALID_ARGUMENT | LOGIC))
        {
            return true;
        }
        match parent(current) {
            Some(parent) => current = parent,
            None => {
                return e
                    .object
                    .as_ref()
                    .is_some_and(|object| object.instance_of(class));
            }
        }
    }
}

/// `$e instanceof \Error`: what `catch (\Exception)` lets through.
pub(crate) fn is_error(e: &Thrown) -> bool {
    matches!(
        e.class.as_str(),
        "Error"
            | "ArgumentCountError"
            | "ArithmeticError"
            | "AssertionError"
            | "CompileError"
            | "DivisionByZeroError"
            | "ParseError"
            | "TypeError"
            | "UnhandledMatchError"
            | "ValueError"
    ) || e
        .object
        .as_ref()
        .is_some_and(|object| object.instance_of("Error"))
}
