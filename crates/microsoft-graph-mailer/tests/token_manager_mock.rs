//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Tests\TokenManagerMock.php.
//!
//! Upstream: symfony/microsoft-graph-mailer Tests/TokenManagerMock.php

use std::sync::Arc;

use php2rs_rustfony_microsoft_graph_mailer::{SharedTokenManager, TokenManagerInterface};
use symfony_mailer::exception::Result;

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
