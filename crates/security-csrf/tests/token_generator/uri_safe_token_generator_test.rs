//! Port of TokenGenerator/UriSafeTokenGeneratorTest.php.
//!
//! Upstream: symfony/security-csrf Tests/TokenGenerator/UriSafeTokenGeneratorTest.php

use php2rs_rustfony_security_csrf::Error;
use php2rs_rustfony_security_csrf::token_generator::{
    TokenGeneratorInterface, UriSafeTokenGenerator,
};

const ENTROPY: i64 = 1000;

/// `setUp()`.
fn generator() -> Result<UriSafeTokenGenerator, Error> {
    UriSafeTokenGenerator::new(ENTROPY)
}

#[test]
fn testGenerateToken() -> Result<(), Error> {
    let token = generator()?.generate_token()?;

    // `ctype_print()`
    assert!(
        !token.is_empty() && token.bytes().all(|b| (0x20..=0x7e).contains(&b)),
        "is printable"
    );
    // `#.+([+/=]).+#`
    let inner = token
        .get(1..token.len().saturating_sub(1))
        .unwrap_or_default();
    assert!(!inner.contains(['+', '/', '=']), "is URI safe");
    Ok(())
}

#[test]
fn testValidLength() -> Result<(), Error> {
    // `validDataProvider()`
    for (entropy, length) in [(24, 4), (20, 3)] {
        let generator = UriSafeTokenGenerator::new(entropy)?;
        let token = generator.generate_token()?;
        assert_eq!(length, token.len(), "{entropy}");
    }
    Ok(())
}

#[test]
fn testInvalidLength() {
    match UriSafeTokenGenerator::new(7) {
        Err(error) => {
            assert!(error.is_a("InvalidArgumentException"));
            assert_eq!("Entropy should be greater than 7.", error.message());
        }
        Ok(generator) => panic!("expected an exception, got {generator:?}"),
    }
}
