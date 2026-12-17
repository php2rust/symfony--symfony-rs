//! PHP extension objects that the casters dump: `SQLite3`, `PDO` (feature
//! `sqlite`, the sqlite driver) and the OpenSSL key and CSR objects
//! (feature `openssl`). symfony-http-client has `CurlHandle`. Each has the PHP
//! methods its caster calls, on a Rust library.
//!
//! Upstream: none

#[cfg(feature = "openssl")]
pub mod openssl;
#[cfg(feature = "sqlite")]
pub mod pdo;
#[cfg(feature = "sqlite")]
pub mod sqlite3;
