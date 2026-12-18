//! Port of `Symfony\Bridge\PhpUnit\DeprecationErrorHandler\DeprecationGroup`:
//! the deprecations of one group (self, direct, legacy...), counted and
//! keyed by message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phpunit-bridge DeprecationErrorHandler/DeprecationGroup.php

use std::collections::HashMap;

use super::deprecation_notice::DeprecationNotice;

/// The deprecations of one group.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeprecationGroup {
    count: usize,
    /// Each message's notice, in the order PHP's array keeps them (first
    /// occurrence first).
    deprecation_notices: Vec<(String, DeprecationNotice)>,
    /// Where each message is in `deprecation_notices`.
    index: HashMap<String, usize>,
}

impl DeprecationGroup {
    /// `new DeprecationGroup()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addNoticeFromObject($message, $class, $method)`.
    pub fn add_notice_from_object(&mut self, message: &str, class: &str, method: &str) {
        self.deprecation_notice(message)
            .add_object_occurrence(class, method);
        self.add_notice();
    }

    /// `addNoticeFromProceduralCode($message)`.
    pub fn add_notice_from_procedural_code(&mut self, message: &str) {
        self.deprecation_notice(message).add_procedural_occurrence();
        self.add_notice();
    }

    /// `addNotice()`: counts a deprecation without keeping its message
    /// (the legacy group does this).
    pub const fn add_notice(&mut self) {
        self.count += 1;
    }

    fn deprecation_notice(&mut self, message: &str) -> &mut DeprecationNotice {
        let at = if let Some(&at) = self.index.get(message) {
            at
        } else {
            let at = self.deprecation_notices.len();
            self.index.insert(message.to_owned(), at);
            self.deprecation_notices
                .push((message.to_owned(), DeprecationNotice::new()));
            at
        };
        &mut self.deprecation_notices[at].1
    }

    /// `count()`.
    pub const fn count(&self) -> usize {
        self.count
    }

    /// `notices()`: each message and its notice, first message first.
    pub fn notices(&self) -> &[(String, DeprecationNotice)] {
        &self.deprecation_notices
    }
}
