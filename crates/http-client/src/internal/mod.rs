//! The component's internal classes (`Symfony\Component\HttpClient\Internal`).
//!
//! Upstream: none

pub mod client_state;
pub mod curl_client_state;
pub mod dechunker;
pub mod filter_ip;
pub mod follow_redirects_trait;
pub mod generator;
pub mod httplug_wait_loop;
pub mod native_client_state;
pub mod native_context;
pub mod user_stream;
