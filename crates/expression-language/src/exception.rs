//! Port of the classes in Symfony\Component\ExpressionLanguage\Exception:
//! each extends the SPL exception (or engine error) of the same name and
//! implements `ExceptionInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language Exception/BadMethodCallException.php Exception/DivisionByZeroError.php Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/TypeError.php

use crate::syntax_error::Class;

/// `Symfony\Component\ExpressionLanguage\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\ExpressionLanguage\\Exception\\ExceptionInterface";

/// An exception class of the component.
#[expect(clippy::enum_variant_names, reason = "the names of the PHP classes")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exception {
    /// `Exception\BadMethodCallException`.
    BadMethodCallException,
    /// `Exception\DivisionByZeroError`.
    DivisionByZeroError,
    /// `Exception\InvalidArgumentException`.
    InvalidArgumentException,
    /// `Exception\LogicException`.
    LogicException,
    /// `Exception\RuntimeException`.
    RuntimeException,
    /// `Exception\TypeError`.
    TypeError,
}

impl Exception {
    /// Every class.
    pub const ALL: [Self; 6] = [
        Self::BadMethodCallException,
        Self::DivisionByZeroError,
        Self::InvalidArgumentException,
        Self::LogicException,
        Self::RuntimeException,
        Self::TypeError,
    ];

    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        self.ancestry()[0]
    }

    /// The classes and interfaces it is an instance of, itself first.
    pub const fn ancestry(self) -> &'static [&'static str] {
        match self {
            Self::BadMethodCallException => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\BadMethodCallException",
                EXCEPTION_INTERFACE,
                "BadMethodCallException",
                "BadFunctionCallException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::DivisionByZeroError => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\DivisionByZeroError",
                EXCEPTION_INTERFACE,
                "DivisionByZeroError",
                "ArithmeticError",
                "Error",
                "Throwable",
            ],
            Self::InvalidArgumentException => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\InvalidArgumentException",
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::LogicException => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\LogicException",
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::RuntimeException => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\RuntimeException",
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::TypeError => &[
                "Symfony\\Component\\ExpressionLanguage\\Exception\\TypeError",
                EXCEPTION_INTERFACE,
                "TypeError",
                "Error",
                "Throwable",
            ],
        }
    }

    /// The class it extends.
    pub(crate) const fn parent(self) -> Class {
        match self {
            Self::BadMethodCallException => Class::BadMethodCallException,
            Self::DivisionByZeroError => Class::DivisionByZeroError,
            Self::InvalidArgumentException => Class::InvalidArgumentException,
            Self::LogicException => Class::LogicException,
            Self::RuntimeException => Class::RuntimeException,
            Self::TypeError => Class::TypeError,
        }
    }
}
