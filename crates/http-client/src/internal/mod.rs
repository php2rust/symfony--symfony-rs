//! The component's internal classes (`Symfony\Component\HttpClient\Internal`).
//!
//! Upstream: none

pub mod array_body_caster;
pub mod client_state;
pub mod curl_client_state;
pub mod dechunker;
pub mod filter_ip;
pub mod follow_redirects_trait;
pub mod generator;
pub mod http_date_trait;
pub mod http_wrapper;
pub mod httplug_wait_loop;
pub mod native_client_state;
pub mod plain_fopen;
pub mod user_stream;
