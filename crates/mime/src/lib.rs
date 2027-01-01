//! Port of the symfony/mime component, in progress: the MIME type part
//! that `HttpFoundation`'s `File` and `UploadedFile` use (`MimeTypes`, its
//! guesser interface, `FileBinaryMimeTypeGuesser` and
//! `FileinfoMimeTypeGuesser`), `CharacterStream` and the encoders. See
//! README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod address;
pub mod body_renderer_interface;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod character_stream;
pub mod crypto;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod email;
pub mod email_subclass;
pub mod encoder;
pub mod exception;
pub mod file_binary_mime_type_guesser;
pub mod fileinfo_mime_type_guesser;
pub mod group;
pub mod header;
pub mod html_to_text_converter;
mod map;
pub mod message;
pub mod message_converter;
pub mod mime_types;
pub mod objects;
pub mod part;
pub mod php;
pub mod raw_message;
pub mod serialization;
pub mod stream;
pub mod test;

pub use address::Address;
pub use body_renderer_interface::BodyRendererInterface;
pub use email::Email;
pub use email_subclass::EmailSubclass;
pub use exception::{Class, Error, Result};
pub use file_binary_mime_type_guesser::FileBinaryMimeTypeGuesser;
pub use fileinfo_mime_type_guesser::FileinfoMimeTypeGuesser;
pub use group::{AddressListEntry, Group};
pub use message::{AnyMessage, Message};
pub use message_converter::MessageConverter;
pub use mime_types::{MimeTypeGuesser, MimeTypes};
