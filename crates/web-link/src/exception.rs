//! Port of Symfony\Component\WebLink\Exception\InvalidArgumentException.php
//! and of the interface it implements: the exception of the serializers
//! and the parsers, as the [`Thrown`] they return.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link Exception/InvalidArgumentException.php
//! Upstream: symfony/web-link Exception/ExceptionInterface.php

use php2rs_compatibility_tools::value::{PhpString, Thrown};

/// `Symfony\Component\WebLink\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\WebLink\\Exception\\ExceptionInterface";

/// `Symfony\Component\WebLink\Exception\InvalidArgumentException`: an
/// `\InvalidArgumentException` that is an [`EXCEPTION_INTERFACE`].
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\WebLink\\Exception\\InvalidArgumentException";

/// `new InvalidArgumentException($message)`.
pub(crate) fn invalid_argument(message: impl Into<PhpString>) -> Thrown {
    Thrown::new(INVALID_ARGUMENT_EXCEPTION, message, 0)
}

/// `new InvalidArgumentException($message, previous: $previous)`.
pub(crate) fn invalid_argument_after(message: impl Into<PhpString>, previous: Thrown) -> Thrown {
    let mut error = invalid_argument(message);
    error.previous = Some(Box::new(previous));
    error
}
