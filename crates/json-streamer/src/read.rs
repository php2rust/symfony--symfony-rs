//! The Read namespace of symfony/json-streamer.
//!
//! Upstream: none

pub mod decoder;
pub mod instantiator;
pub mod lazy_instantiator;
pub mod lexer;
pub mod php_generator;
pub mod splitter;
pub(crate) mod stream_reader;
pub mod stream_reader_generator;
pub(crate) mod type_check;

pub use instantiator::Instantiator;
pub use lazy_instantiator::LazyInstantiator;
pub use stream_reader_generator::StreamReaderGenerator;
