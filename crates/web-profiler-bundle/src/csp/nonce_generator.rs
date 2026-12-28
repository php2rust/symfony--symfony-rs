//! Port of Symfony\Bundle\WebProfilerBundle\Csp\NonceGenerator.php:
//! makes the `Content-Security-Policy` nonces of the profiler's scripts
//! and styles.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Csp/NonceGenerator.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::Thrown;

/// `NonceGenerator::class`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Csp\\NonceGenerator";

/// What [`super::ContentSecurityPolicyHandler`] asks for each new nonce:
/// a [`NonceGenerator`], or a test's stub.
pub trait NonceGeneratorInterface: Send + Sync {
    /// `generate()`.
    ///
    /// # Errors
    ///
    /// `\Random\RandomException` when the system gives no random bytes.
    fn generate(&self) -> Result<String, Thrown>;
}

/// `new NonceGenerator()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NonceGenerator;

impl NonceGeneratorInterface for NonceGenerator {
    /// `bin2hex(random_bytes(16))`.
    fn generate(&self) -> Result<String, Thrown> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| Thrown::new("Random\\RandomException", e.to_string(), 0))?;
        Ok(bytes.iter().fold(String::with_capacity(32), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        }))
    }
}
