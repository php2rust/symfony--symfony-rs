//! Port of the Metadata namespace of symfony/object-mapper.
//!
//! Upstream: none

pub mod mapping;
pub mod object_mapper_metadata_factory_interface;
pub mod reflection_object_mapper_metadata_factory;
pub mod reverse_class_object_mapper_metadata_factory;

pub use mapping::Mapping;
pub use object_mapper_metadata_factory_interface::ObjectMapperMetadataFactoryInterface;
pub use reflection_object_mapper_metadata_factory::ReflectionObjectMapperMetadataFactory;
pub use reverse_class_object_mapper_metadata_factory::ReverseClassObjectMapperMetadataFactory;
