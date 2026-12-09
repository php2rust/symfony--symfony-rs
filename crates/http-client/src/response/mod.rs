//! The component's responses (`Symfony\Component\HttpClient\Response`).
//!
//! Upstream: none

pub mod json_mock_response;
pub mod mock_response;
pub mod native_response;
pub mod stream_wrapper;
pub mod transport;

pub use json_mock_response::JsonMockResponse;
pub use mock_response::{MockBody, MockResponse};
pub use native_response::NativeResponse;
pub use stream_wrapper::{ResponseResource, StreamWrapper};
