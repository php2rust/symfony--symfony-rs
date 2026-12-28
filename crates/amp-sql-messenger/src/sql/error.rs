//! The errors of `amphp/sql`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface};

/// The class of an [`SqlError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlErrorClass {
    /// `Amp\Sql\SqlException`.
    Sql,
    /// `Amp\Sql\SqlConnectionException`, an `SqlException`.
    Connection,
    /// `Amp\Sql\SqlQueryError`, an `\Error`.
    Query,
    /// `Amp\Sql\SqlTransactionError`, an `\Error`.
    Transaction,
}

impl SqlErrorClass {
    /// The class name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sql => "Amp\\Sql\\SqlException",
            Self::Connection => "Amp\\Sql\\SqlConnectionException",
            Self::Query => "Amp\\Sql\\SqlQueryError",
            Self::Transaction => "Amp\\Sql\\SqlTransactionError",
        }
    }

    const fn parents(self) -> &'static [&'static str] {
        match self {
            Self::Sql => &["Exception"],
            Self::Connection => &["Amp\\Sql\\SqlException", "Exception"],
            Self::Query | Self::Transaction => &["Error"],
        }
    }
}

/// An error of `amphp/sql`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlError {
    class: SqlErrorClass,
    message: PhpString,
    code: i64,
    query: String,
}

impl SqlError {
    /// `new <class>($message, $code)`.
    pub fn new(class: SqlErrorClass, message: impl Into<PhpString>, code: i64) -> Self {
        Self {
            class,
            message: message.into(),
            code,
            query: String::new(),
        }
    }

    /// `new SqlQueryError($message, $query)`.
    pub fn query_error(message: impl Into<PhpString>, query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Self::new(SqlErrorClass::Query, message, 0)
        }
    }

    /// The class of the error.
    #[must_use]
    pub const fn error_class(&self) -> SqlErrorClass {
        self.class
    }

    /// `getQuery()` of an `SqlQueryError`.
    #[must_use]
    pub fn get_query(&self) -> &str {
        &self.query
    }

    /// The error as a messenger [`Throwable`].
    #[must_use]
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

impl FlattenThrowable for SqlError {
    fn class(&self) -> String {
        self.class.name().to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> php2rs_compatibility_tools::value::Value {
        self.code.into()
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        None
    }
}

impl ThrowableInterface for SqlError {
    fn class(&self) -> String {
        FlattenThrowable::class(self)
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> php2rs_compatibility_tools::value::Value {
        self.code.into()
    }

    fn previous(&self) -> Option<Throwable> {
        None
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == self.class.name() || class == "Throwable" || self.class.parents().contains(&class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}
