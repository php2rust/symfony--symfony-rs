//! Port of the exception interfaces of symfony/http-client-contracts.
//!
//! PHP's interface hierarchy is a closed set here: each concrete
//! exception of a client names the most specific interface it
//! implements, and [`ExceptionInterface::is_a`] answers `instanceof` for
//! it and its parents.
//!
//! Upstream: symfony/http-client-contracts Exception/ExceptionInterface.php Exception/TransportExceptionInterface.php Exception/TimeoutExceptionInterface.php Exception/DecodingExceptionInterface.php Exception/HttpExceptionInterface.php Exception/ClientExceptionInterface.php Exception/RedirectionExceptionInterface.php Exception/ServerExceptionInterface.php

/// The most specific contract interface an exception implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExceptionInterface {
    /// `TransportExceptionInterface`: the request could not be sent or the
    /// response could not be read.
    Transport,
    /// `TimeoutExceptionInterface`, a transport exception: the idle
    /// timeout was reached.
    Timeout,
    /// `DecodingExceptionInterface`: the body could not be decoded.
    Decoding,
    /// `ClientExceptionInterface`, an HTTP exception: a 4xx response.
    Client,
    /// `RedirectionExceptionInterface`, an HTTP exception: a 3xx response
    /// that was not followed.
    Redirection,
    /// `ServerExceptionInterface`, an HTTP exception: a 5xx response.
    Server,
}

const NAMESPACE: &str = "Symfony\\Contracts\\HttpClient\\Exception\\";

impl ExceptionInterface {
    /// The interface's short name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Transport => "TransportExceptionInterface",
            Self::Timeout => "TimeoutExceptionInterface",
            Self::Decoding => "DecodingExceptionInterface",
            Self::Client => "ClientExceptionInterface",
            Self::Redirection => "RedirectionExceptionInterface",
            Self::Server => "ServerExceptionInterface",
        }
    }

    /// `HttpExceptionInterface`: the exception carries the response.
    pub const fn is_http(self) -> bool {
        matches!(self, Self::Client | Self::Redirection | Self::Server)
    }

    /// `instanceof $interface`, for a fully qualified interface name of
    /// this package (`ExceptionInterface` and `HttpExceptionInterface`
    /// included) or `Throwable`.
    pub fn is_a(self, interface: &str) -> bool {
        let interface = interface.strip_prefix('\\').unwrap_or(interface);
        if interface == "Throwable" {
            return true;
        }
        let Some(short) = interface.strip_prefix(NAMESPACE) else {
            return false;
        };
        short == "ExceptionInterface"
            || short == self.name()
            || (short == "HttpExceptionInterface" && self.is_http())
            || (short == "TransportExceptionInterface" && self == Self::Timeout)
    }
}
