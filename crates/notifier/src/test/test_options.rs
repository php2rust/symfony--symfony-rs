//! Port of Symfony\Component\Notifier\Tests\Fixtures\TestOptions.php:
//! options that only carry an array (the bridges' tests use it).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Tests/Fixtures/TestOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::message::MessageOptionsInterface;

/// `final class TestOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct TestOptions {
    options: PhpArray,
}

impl TestOptions {
    /// `TestOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Tests\\Fixtures\\TestOptions";

    /// `new TestOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }
}

impl MessageOptionsInterface for TestOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    /// `$this->options['recipient_id']`.
    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("recipient_id")) {
            None | Some(Value::Null) => None,
            Some(value) => value
                .to_php_string()
                .map(|id| String::from_utf8_lossy(id.as_bytes()).into_owned()),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
