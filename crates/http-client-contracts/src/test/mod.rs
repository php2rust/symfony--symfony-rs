//! Port of the `Symfony\Contracts\HttpClient\Test` namespace: the test
//! HTTP server that the client tests run against.
//!
//! PHP runs `php -S` (the CLI web server) on a router script; here the
//! server is [`server::Server`], a small HTTP/1 server that answers as the
//! CLI server does (recorded: `tests/data/test_server.json`), and the
//! router is Rust code ([`web`] ports the contracts' `index.php`).
//!
//! Upstream: none

pub mod server;
pub mod test_http_server;
pub mod web;

pub use server::{Output, Request, Router};
pub use test_http_server::{Process, TestHttpServer};
