//! Tests of the normalizers.
//!
//! Upstream: none

mod abstract_normalizer_test;
mod abstract_object_normalizer_test;
mod array_denormalizer_test;
mod backed_enum_normalizer_test;
mod constraint_violation_list_normalizer_test;
mod custom_normalizer_test;
mod data_uri_normalizer_test;
mod date_interval_normalizer_test;
mod date_time_normalizer_test;
mod date_time_zone_normalizer_test;
mod denormalize_array_of_union_types_test;
mod features;
mod form_error_normalizer_test;
mod get_set_method_normalizer_test;
mod json_serializable_normalizer_test;
mod map_denormalization_test;
mod mime_message_normalizer_test;
mod number_normalizer_test;
pub mod object_normalizer_test;
mod object_to_populate_trait_test;
mod problem_normalizer_test;
mod property_normalizer_test;
mod stubs;
pub mod support;
mod translatable_normalizer_test;
mod uid_normalizer_test;
mod unwrapping_denormalizer_test;
