//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ReflectionPropertyMetadataFactory.php:
//! the property metadata by reflection, kept for each source and target
//! class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ReflectionPropertyMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
#[cfg(feature = "property-access")]
use symfony_property_access::property_accessor::{MAGIC_CALL, MAGIC_GET, MAGIC_SET};
#[cfg(feature = "property-access")]
use symfony_property_info::{
    Context, PropertyReadInfoExtractor, PropertyWriteInfoExtractor, ReadType, WriteType,
};

use crate::class_hierarchy::{get_property_class, get_property_from_hierarchy};
#[cfg(feature = "property-access")]
use crate::exception::Error;
use crate::exception::Result;
use crate::metadata::{
    ClassMetadataFactoryInterface, Mapping, ObjectMapperMetadataFactoryInterface, PropertyMapping,
    PropertyMetadata, PropertyMetadataFactoryInterface, PropertyReadability,
};
#[cfg(feature = "property-access")]
use crate::object_mapper::{PropertyAccessor, accessor_error};
use crate::php;

/// `final class ReflectionPropertyMetadataFactory`.
pub struct ReflectionPropertyMetadataFactory {
    metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    #[cfg(feature = "property-access")]
    property_accessor: Option<PropertyAccessor>,
    #[cfg(feature = "property-access")]
    read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
    #[cfg(feature = "property-access")]
    write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
    metadata: Mutex<HashMap<[String; 3], Arc<PropertyMetadata>>>,
}

impl ReflectionPropertyMetadataFactory {
    /// `new ReflectionPropertyMetadataFactory($metadataFactory,
    /// $classMetadataFactory)`: no property accessor.
    pub fn new(
        metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
        class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    ) -> Self {
        Self {
            metadata_factory,
            class_metadata_factory,
            #[cfg(feature = "property-access")]
            property_accessor: None,
            #[cfg(feature = "property-access")]
            read_info_extractor: None,
            #[cfg(feature = "property-access")]
            write_info_extractor: None,
            metadata: Mutex::default(),
        }
    }

    /// The factory with `$propertyAccessor`, and with the extractors that
    /// the accessor uses to read and to write.
    #[cfg(feature = "property-access")]
    #[must_use]
    pub fn with_property_accessor(
        mut self,
        property_accessor: Option<PropertyAccessor>,
        read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
        write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
    ) -> Self {
        // the extractors describe what the accessor does only when it is not
        // decorated or extended
        let is_property_accessor = property_accessor
            .as_ref()
            .is_some_and(|accessor| accessor.is_property_accessor());
        self.property_accessor = property_accessor;
        self.read_info_extractor = read_info_extractor.filter(|_| is_property_accessor);
        self.write_info_extractor = write_info_extractor.filter(|_| is_property_accessor);
        self
    }

    fn do_create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<PropertyMetadata> {
        let source_refl = php::object_info(source);
        let target_refl = php::object_info(target);
        let read_metadata_from_target = self
            .class_metadata_factory
            .create(source, target)?
            .read_metadata_from_target;
        let iterated_refl = if read_metadata_from_target {
            &target_refl
        } else {
            &source_refl
        };
        let has_magic_get = php::method_exists(source, "__get");
        let mappings = self.property_mappings(
            (source, &source_refl),
            (target, &target_refl),
            property,
            read_metadata_from_target,
        )?;

        let target_has_property = get_property_from_hierarchy(&target_refl, property).is_some();
        let declared = get_property_from_hierarchy(&source_refl, property);
        let iterated_property = if read_metadata_from_target {
            get_property_from_hierarchy(&target_refl, property)
        } else {
            declared.clone()
        };
        let readability = self.get_readability(
            &source_refl,
            &source_refl,
            property,
            declared.as_ref(),
            has_magic_get,
        )?;
        let target_writable = self.is_writable(&target_refl, property)?;

        Ok(PropertyMetadata {
            name: property.to_owned(),
            source_declared: declared.is_some(),
            readability,
            merge_readability: if !mappings.is_empty() || target_has_property {
                readability
            } else {
                self.get_readability(
                    &source_refl,
                    iterated_refl,
                    property,
                    declared.as_ref(),
                    has_magic_get,
                )?
            },
            mappings,
            target_has_property,
            initialized_key: iterated_property
                .filter(|property| {
                    php::instance_of(source, &iterated_refl.name) && !property.is_virtual()
                })
                .map(|property| get_array_cast_key(&property)),
            same_name_mapping: if target_has_property && !read_metadata_from_target {
                self.get_same_name_target_mapping(target, property)?
            } else {
                None
            },
            target_property_class: get_property_class(&target_refl, property),
            target_writable,
            target_accessor_writable: if target_writable {
                None
            } else {
                self.is_writable_by_accessor(target, property)?
            },
            target_setter: if target_writable {
                None
            } else {
                self.get_setter(&target_refl, property)
            },
        })
    }

    fn property_mappings(
        &self,
        (source, source_refl): (&Object, &ClassInfo),
        (target, target_refl): (&Object, &ClassInfo),
        property: &str,
        read_metadata_from_target: bool,
    ) -> Result<Vec<PropertyMapping>> {
        let has_magic_get = php::method_exists(source, "__get");
        let mut context = PhpArray::new();
        context.insert("source", source.class().into());
        context.insert("target", target_refl.name.as_str().into());
        let metadata_object = if read_metadata_from_target {
            target
        } else {
            source
        };
        let mut mappings = Vec::new();
        for mapping in self
            .metadata_factory
            .create(metadata_object, Some(property), &context)?
        {
            let target_class = mapping.for_target_class();
            if target_class.is_some_and(|class| !php::is_a(&target_refl.name, class)) {
                continue;
            }
            let target_property = mapping.target.as_deref().unwrap_or(property).to_owned();
            if read_metadata_from_target && mapping.source.is_none() && target_property != property
            {
                continue;
            }

            // when metadata is read from the source, $mapping->source
            // describes the reverse mapping and must not be resolved
            // against $source, unless the mapping comes from a target class
            let source_property = if read_metadata_from_target || target_class.is_some() {
                mapping.source.as_deref().unwrap_or(property)
            } else {
                property
            }
            .to_owned();
            let declared = get_property_from_hierarchy(source_refl, &source_property);
            let target_writable = self.is_writable(target_refl, &target_property)?;
            mappings.push(PropertyMapping {
                source_readability: self.get_readability(
                    source_refl,
                    source_refl,
                    &source_property,
                    declared.as_ref(),
                    has_magic_get,
                )?,
                source_declared: declared.is_some(),
                target_property_class: get_property_class(target_refl, &target_property),
                target_writable,
                target_setter: if target_writable {
                    None
                } else {
                    self.get_setter(target_refl, &target_property)
                },
                mapping: with_property_names(mapping, &source_property, &target_property),
                source_property,
                target_property,
            });
        }
        Ok(mappings)
    }

    /// What `property_exists()` and `ReflectionClass::hasProperty()` would
    /// answer for an instance of the source class, the latter being asked
    /// on `lookup_refl` as the mapper does when it iterates the target's
    /// properties.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn get_readability(
        &self,
        source_refl: &ClassInfo,
        lookup_refl: &ClassInfo,
        property: &str,
        declared: Option<&PropertyInfo>,
        has_magic_get: bool,
    ) -> Result<PropertyReadability> {
        #[cfg(feature = "property-access")]
        if self.property_accessor.is_some() {
            return Ok(if self.is_read_directly(source_refl, property)? {
                PropertyReadability::Initialized
            } else {
                PropertyReadability::Accessor
            });
        }
        let magic = if has_magic_get {
            PropertyReadability::Always
        } else {
            PropertyReadability::Never
        };

        // only a private property declared by a parent class is invisible to
        // property_exists()
        let visible = declared.filter(|property| {
            property.visibility != Visibility::Private
                || property.class.eq_ignore_ascii_case(&source_refl.name)
        });
        let Some(declared) = visible else {
            return Ok(
                if get_property_from_hierarchy(lookup_refl, property).is_none() {
                    PropertyReadability::Dynamic
                } else if has_magic_get || declared.is_some() {
                    magic
                } else {
                    PropertyReadability::Dynamic
                },
            );
        };

        let Some(looked_up) = php::property(lookup_refl, property) else {
            return Ok(PropertyReadability::Always);
        };
        if !php::is_public(&looked_up) || declared.is_static() {
            return Ok(magic);
        }
        Ok(if !declared.is_virtual() {
            PropertyReadability::Initialized
        } else if declared.hooks.has_get() {
            PropertyReadability::Always
        } else {
            PropertyReadability::Never
        })
    }

    /// The unconditional `#[Map]` declared on the target's own property
    /// when it explicitly describes an inbound same-name copy, so its
    /// transform still applies when the metadata is read from the source.
    fn get_same_name_target_mapping(
        &self,
        target: &Object,
        property: &str,
    ) -> Result<Option<Mapping>> {
        Ok(self
            .metadata_factory
            .create(target, Some(property), &PhpArray::new())?
            .into_iter()
            .find(|mapping| {
                matches!(mapping.if_, Value::Null)
                    && mapping.for_target_class().is_none()
                    && mapping.source.as_deref() == Some(property)
                    && mapping.target.as_deref().unwrap_or(property) == property
            })
            .map(|mapping| with_property_names(mapping, property, property)))
    }

    /// Whether the mapper can write the property with an assignment instead
    /// of using the property accessor.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn is_writable(&self, target_refl: &ClassInfo, property: &str) -> Result<bool> {
        #[cfg(feature = "property-access")]
        if self.property_accessor.is_some() {
            return self.is_written_directly(target_refl, property);
        }
        let Some(property) = php::property(target_refl, property) else {
            return Ok(false);
        };
        // readonly properties are also protected(set), unless declared
        // public(set)
        if !php::is_public(&property)
            || property.is_static()
            || property.is_private_set()
            || property.is_protected_set()
        {
            return Ok(false);
        }
        Ok(!property.is_virtual() || property.hooks.has_set())
    }

    /// Whether the property accessor can write the property of any instance
    /// of the target class. The answer of `PropertyAccessor` depends only
    /// on the class, except for `stdClass` and for property paths, which
    /// read the instance: `None` means that the mapper must ask the
    /// accessor for each instance.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "the property accessor is a feature"
        )
    )]
    fn is_writable_by_accessor(&self, target: &Object, property: &str) -> Result<Option<bool>> {
        #[cfg(feature = "property-access")]
        if let Some(accessor) = self
            .property_accessor
            .as_ref()
            .filter(|accessor| accessor.is_property_accessor())
            && !php::instance_of(
                target,
                php2rs_compatibility_tools::value::object::StdClass::CLASS,
            )
            && !property.contains(['.', '['])
        {
            return accessor
                .is_writable(&Value::Object(target.clone()), property.into())
                .map(Some)
                .map_err(|error| accessor_error(&error));
        }
        let _ = (target, property);
        Ok(None)
    }

    /// The setter that a property accessor would call, so that the mapper
    /// can tell why it cannot write the property when there is no accessor.
    #[cfg_attr(
        not(feature = "property-access"),
        expect(clippy::unused_self, reason = "the property accessor is a feature")
    )]
    fn get_setter(&self, target_refl: &ClassInfo, property: &str) -> Option<String> {
        #[cfg(feature = "property-access")]
        if self.property_accessor.is_some() {
            return None;
        }
        let camelized: String = property.split(['_', ' ']).map(ucfirst).collect();
        [camelized, ucfirst(property)].iter().find_map(|name| {
            let method = target_refl.get_method(&format!("set{name}"))?;
            (method.is_public()
                && !method.is_static()
                && method.number_of_required_parameters() <= 1
                && !method.parameters.is_empty())
            .then(|| method.name.clone())
        })
    }

    /// Whether reading the property directly gives the same result as the
    /// property accessor: then `isReadable()` of the accessor is true only
    /// when the property is initialized. `__get()` and `__isset()` can
    /// change this for a property that was unset.
    #[cfg(feature = "property-access")]
    fn is_read_directly(&self, refl: &ClassInfo, property: &str) -> Result<bool> {
        let Some(extractor) = &self.read_info_extractor else {
            return Ok(false);
        };
        if !is_plain_public_property(refl, property)
            || refl.has_method("__get")
            || refl.has_method("__isset")
        {
            return Ok(false);
        }
        let read_info = extractor
            .get_read_info(refl, property, &accessor_context(None))
            .map_err(|error| Error::from(php2rs_compatibility_tools::value::Thrown::from(error)))?;
        Ok(read_info.is_some_and(|info| {
            info.get_type() == ReadType::Property && info.get_name() == property
        }))
    }

    /// Whether writing the property directly does the same as the property
    /// accessor: then `isWritable()` of the accessor is true. After a
    /// `TypeError`, the mapper calls the accessor, which converts the value
    /// or throws its own exception.
    #[cfg(feature = "property-access")]
    fn is_written_directly(&self, refl: &ClassInfo, property: &str) -> Result<bool> {
        let Some(extractor) = &self.write_info_extractor else {
            return Ok(false);
        };
        if !is_plain_public_property(refl, property) || refl.has_method("__set") {
            return Ok(false);
        }
        // the accessor looks for adders and removers when the value is
        // iterable
        for adder_remover in [true, false] {
            let write_info = extractor
                .get_write_info(refl, property, &accessor_context(Some(adder_remover)))
                .map_err(|error| {
                    Error::from(php2rs_compatibility_tools::value::Thrown::from(error))
                })?;
            let is_direct = write_info.is_some_and(|info| {
                info.get_type() == WriteType::Property
                    && info.get_name().is_ok_and(|name| name == property)
                    && info
                        .get_visibility()
                        .is_ok_and(|visibility| visibility == Visibility::Public)
            });
            if !is_direct {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl PropertyMetadataFactoryInterface for ReflectionPropertyMetadataFactory {
    fn create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>> {
        let key = [source.class(), target.class(), property].map(str::to_owned);
        let known = self
            .metadata
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = known {
            return Ok(metadata);
        }
        let metadata = Arc::new(self.do_create(source, target, property)?);
        self.metadata
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}

/// `ucfirst($name)`.
fn ucfirst(name: &str) -> String {
    let mut name = name.to_owned();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    name
}

/// The key of the property in the array cast of an object: uninitialized
/// typed properties are absent from it, whatever their visibility.
fn get_array_cast_key(property: &PropertyInfo) -> String {
    match property.visibility {
        Visibility::Private => format!("\0{}\0{}", property.class, property.name),
        Visibility::Protected => format!("\0*\0{}", property.name),
        Visibility::Public => property.name.clone(),
    }
}

#[cfg(feature = "property-access")]
fn is_plain_public_property(refl: &ClassInfo, property: &str) -> bool {
    php::property(refl, property).is_some_and(|property| {
        php::is_public(&property)
            && !property.is_static()
            && property.hooks == php2rs_compatibility_tools::value::reflection::Hooks::None
    })
}

/// The context that the property accessor passes to its extractors. All
/// magic methods are allowed because we don't know which ones the accessor
/// allows; this can only make more properties use the accessor.
#[cfg(feature = "property-access")]
pub(crate) fn accessor_context(adder_remover: Option<bool>) -> Context {
    Context {
        enable_getter_setter_extraction: Some(true),
        enable_magic_methods_extraction: Some(MAGIC_GET | MAGIC_SET | MAGIC_CALL),
        enable_constructor_extraction: Some(false),
        enable_adder_remover_extraction: adder_remover,
        ..Context::default()
    }
}

/// Transformers receive the mapping, so it should name the mapped
/// properties wherever `#[Map]` is declared.
fn with_property_names(
    mut mapping: Mapping,
    source_property: &str,
    target_property: &str,
) -> Mapping {
    mapping.source = Some(source_property.to_owned());
    mapping.target = Some(target_property.to_owned());
    mapping
}
