//! Port of Symfony\Component\Security\Core\Authorization\AccessDecision.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/AccessDecision.php

use super::voter::voter_interface::{ACCESS_DENIED, ACCESS_GRANTED, Vote};

/// `class AccessDecision`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AccessDecision {
    /// `$strategy`.
    pub strategy: Option<String>,
    /// `$isGranted`.
    pub is_granted: bool,
    /// `$votes`.
    pub votes: Vec<Vote>,
}

impl AccessDecision {
    /// `getMessage()`.
    pub fn get_message(&self) -> String {
        let mut message = if self.is_granted {
            "Access Granted."
        } else {
            "Access Denied."
        }
        .to_owned();
        let access = if self.is_granted {
            ACCESS_GRANTED
        } else {
            ACCESS_DENIED
        };

        for vote in &self.votes {
            if vote.result != access {
                continue;
            }
            for reason in &vote.reasons {
                message.push(' ');
                message.push_str(reason);
            }
        }

        message
    }
}
