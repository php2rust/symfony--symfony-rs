//! The protocol (`Kmip\Kmip`): messages, transport and the format of the
//! ciphertexts. Internal to the bridge upstream.
//!
//! Upstream: none

pub mod aead;
pub mod failure;
pub mod protocol_client;
pub mod protocol_version;
pub mod request_client_interface;
pub mod stream_transport;
pub mod ttlv;

pub use aead::Aead;
pub use failure::OperationFailed;
pub use protocol_client::ProtocolClient;
pub use protocol_version::ProtocolVersion;
pub use request_client_interface::{Fields, RequestClientInterface};
pub use stream_transport::StreamTransport;
pub use ttlv::Item;
