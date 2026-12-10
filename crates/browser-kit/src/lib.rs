//! Port of the symfony/browser-kit component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod abstract_browser;
pub mod cookie;
pub mod cookie_date;
pub mod cookie_jar;
pub mod error;
pub mod history;
pub mod php;
pub mod request;
pub mod response;
pub mod test;

pub use abstract_browser::{AbstractBrowser, Clickable, Client, RequestOptions};
pub use cookie::{Cookie, Expires};
pub use cookie_jar::CookieJar;
pub use error::Error;
pub use history::History;
pub use request::Request;
pub use response::Response;
