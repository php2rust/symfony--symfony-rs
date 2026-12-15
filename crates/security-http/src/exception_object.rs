//! A security-core exception as the PHP object a request attribute holds
//! (`SecurityRequestAttributes::ACCESS_DENIED_ERROR`, ...): security-core's
//! `ExceptionObject`, which also serializes as the exception classes do.
//!
//! Upstream: none

pub use symfony_security_core::exception_object::ExceptionObject;
