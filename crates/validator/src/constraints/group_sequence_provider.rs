//! Port of Symfony\Component\Validator\Constraints\GroupSequenceProvider.php:
//! the attribute that makes a class its own group sequence provider, or
//! names the class that provides its sequence.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/GroupSequenceProvider.php GroupSequenceProviderInterface.php

/// `GroupSequenceProvider`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupSequenceProvider {
    pub provider: Option<String>,
}

impl GroupSequenceProvider {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Constraints\\GroupSequenceProvider";

    /// `new GroupSequenceProvider($provider)`.
    pub fn new(provider: Option<String>) -> Self {
        Self { provider }
    }
}
