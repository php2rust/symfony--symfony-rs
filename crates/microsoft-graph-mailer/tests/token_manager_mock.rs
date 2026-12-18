//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Tests\TokenManagerMock.php.
//!
//! Upstream: symfony/microsoft-graph-mailer Tests/TokenManagerMock.php

use std::sync::Arc;

use symfony_mailer::exception::Result;
use symfony_microsoft_graph_mailer::{SharedTokenManager, TokenManagerInterface};

/// `class TokenManagerMock extends TokenManager`: always the same token.
#[derive(Debug)]
pub struct TokenManagerMock;

impl TokenManagerMock {
    /// `new TokenManagerMock()`.
    pub fn shared() -> SharedTokenManager {
        Arc::new(Self)
    }
}

impl TokenManagerInterface for TokenManagerMock {
    fn get_token(&self) -> Result<String> {
        Ok("ACCESSTOKEN".to_owned())
    }
}
