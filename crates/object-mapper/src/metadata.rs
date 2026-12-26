//! Port of the Metadata namespace of symfony/object-mapper.
//!
//! Upstream: none

pub mod cache_class_metadata_factory;
mod cache_key;
pub mod cache_property_metadata_factory;
pub mod cache_property_name_collection_factory;
pub mod class_metadata_factory_interface;
pub mod enum_mapping_metadata_factory;
pub mod mapping;
pub mod metadata_values;
pub mod object_mapper_metadata_factory_interface;
pub mod property_metadata_factory_interface;
pub mod property_name_collection_factory_interface;
pub mod property_readability;
pub mod property_type_mapping_metadata_factory;
pub mod reflection_class_metadata_factory;
pub mod reflection_object_mapper_metadata_factory;
pub mod reflection_property_metadata_factory;
pub mod reflection_property_name_collection_factory;
pub mod reverse_class_object_mapper_metadata_factory;
pub mod shared_class_metadata_factory;
pub mod shared_property_metadata_factory;
pub mod shared_property_name_collection_factory;

pub use cache_class_metadata_factory::CacheClassMetadataFactory;
pub use cache_property_metadata_factory::CachePropertyMetadataFactory;
pub use cache_property_name_collection_factory::CachePropertyNameCollectionFactory;
pub use class_metadata_factory_interface::{
    ClassMetadata, ClassMetadataFactoryInterface, ConstructorParameterMetadata,
};
pub use enum_mapping_metadata_factory::EnumMappingMetadataFactory;
pub use mapping::Mapping;
pub use metadata_values::MetadataPool;
pub use object_mapper_metadata_factory_interface::ObjectMapperMetadataFactoryInterface;
pub use property_metadata_factory_interface::{
    PropertyMapping, PropertyMetadata, PropertyMetadataFactoryInterface,
};
pub use property_name_collection_factory_interface::PropertyNameCollectionFactoryInterface;
pub use property_readability::PropertyReadability;
pub use property_type_mapping_metadata_factory::PropertyTypeMappingMetadataFactory;
pub use reflection_class_metadata_factory::ReflectionClassMetadataFactory;
pub use reflection_object_mapper_metadata_factory::ReflectionObjectMapperMetadataFactory;
pub use reflection_property_metadata_factory::ReflectionPropertyMetadataFactory;
pub use reflection_property_name_collection_factory::ReflectionPropertyNameCollectionFactory;
pub use reverse_class_object_mapper_metadata_factory::ReverseClassObjectMapperMetadataFactory;
pub use shared_class_metadata_factory::SharedClassMetadataFactory;
pub use shared_property_metadata_factory::SharedPropertyMetadataFactory;
pub use shared_property_name_collection_factory::SharedPropertyNameCollectionFactory;
