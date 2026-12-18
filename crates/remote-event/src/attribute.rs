//! `#[AsRemoteEventConsumer]`.
//!
//! Upstream: symfony/remote-event Attribute/AsRemoteEventConsumer.php

/// `#[AsRemoteEventConsumer($name)]`: the consumer of the remote events of
/// a webhook type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsRemoteEventConsumer {
    /// `$name`.
    pub name: String,
}

impl AsRemoteEventConsumer {
    /// `AsRemoteEventConsumer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Attribute\\AsRemoteEventConsumer";

    /// `new AsRemoteEventConsumer($name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}
