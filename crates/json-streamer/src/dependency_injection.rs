//! The `DependencyInjection` namespace (feature `dependency-injection`):
//! the compiler passes `FrameworkBundle` adds, and the run-time
//! constructors of the json-streamer classes a container builds
//! ([`services`]).
//!
//! Upstream: none

pub mod check_type_info_pass;
pub mod deprecate_value_transformer_tag_pass;
pub mod services;
pub mod streamable_pass;
pub mod transformer_pass;

pub use check_type_info_pass::CheckTypeInfoPass;
pub use deprecate_value_transformer_tag_pass::DeprecateValueTransformerTagPass;
pub use streamable_pass::StreamablePass;
pub use transformer_pass::TransformerPass;

/// `PropertyValueTransformerInterface::class`.
pub const PROPERTY_VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\PropertyValueTransformerInterface";

/// `ValueObjectTransformerInterface::class`.
pub const VALUE_OBJECT_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\ValueObjectTransformerInterface";

/// `Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface`.
pub(crate) const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";
