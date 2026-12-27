//! Port of symfony/po-editor-translation-provider: the provider that reads
//! and writes translations through the `POEditor` API.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod po_editor_http_client;
pub mod po_editor_provider;
pub mod po_editor_provider_factory;

pub use po_editor_http_client::PoEditorHttpClient;
pub use po_editor_provider::PoEditorProvider;
pub use po_editor_provider_factory::PoEditorProviderFactory;
