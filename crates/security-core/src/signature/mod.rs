//! Port of Symfony\Component\Security\Core\Signature: the hashes of login
//! links and remember-me cookies. Its exceptions are
//! [`Class::ExpiredSignature`](crate::exception::Class::ExpiredSignature)
//! and [`Class::InvalidSignature`](crate::exception::Class::InvalidSignature).
//!
//! Upstream: symfony/security-core Signature/Exception/ExpiredSignatureException.php Signature/Exception/InvalidSignatureException.php

pub mod expired_signature_storage;
pub mod signature_hasher;

pub use expired_signature_storage::ExpiredSignatureStorage;
pub use signature_hasher::SignatureHasher;
