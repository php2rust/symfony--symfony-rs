//! Port of
//! Symfony\Component\JsonSchema\ClassSchemaResolver\NativeClassSchemaResolver.php:
//! describes the classes the serializer normalizes to strings.
//!
//! The formats of dates and UIDs follow the "`datetime_format`" and
//! "`uid_normalization_format`" options of the serializer context, read from
//! the default context and from the #[Context] attribute of the property.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema ClassSchemaResolver/NativeClassSchemaResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
#[cfg(feature = "serializer")]
use symfony_serializer::{ClassOrObject, mapping::factory::ClassMetadataFactoryInterface};
use symfony_type_info::class_table::{self, ClassKind};
use symfony_type_info::{Type, TypeIdentifier};

use crate::array::non_null;
use crate::class_schema_resolver::ClassSchemaResolverInterface;
use crate::schema_document::class_name;
use crate::{Configuration, DefinitionParent, Error, Result, SchemaDocument};

/// The classes whose values are strings without a format.
const TEXT_CLASSES: [&str; 4] = [
    "DateTimeZone",
    "BcMath\\Number",
    "GMP",
    "Symfony\\Contracts\\Translation\\TranslatableInterface",
];

/// `NativeClassSchemaResolver`.
#[derive(Clone, Default)]
pub struct NativeClassSchemaResolver {
    default_context: PhpArray,
    #[cfg(feature = "serializer")]
    class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
}

impl std::fmt::Debug for NativeClassSchemaResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeClassSchemaResolver")
            .field("default_context", &self.default_context)
            .finish_non_exhaustive()
    }
}

impl NativeClassSchemaResolver {
    /// `new NativeClassSchemaResolver($defaultContext)`: the default
    /// context of the serializer.
    pub const fn new(default_context: PhpArray) -> Self {
        Self {
            default_context,
            #[cfg(feature = "serializer")]
            class_metadata_factory: None,
        }
    }

    /// The constructor's `$classMetadataFactory`.
    #[cfg(feature = "serializer")]
    #[must_use]
    pub fn with_class_metadata_factory(
        mut self,
        class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    ) -> Self {
        self.class_metadata_factory = Some(class_metadata_factory);
        self
    }

    /// The option `name` of `getContext($config, $parent)`.
    fn option(
        &self,
        name: &str,
        config: &Configuration,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<Value>> {
        let context = self.context(config, parent)?;
        Ok(non_null(&context, name).cloned())
    }

    /// `getContext($config, $parent)`.
    #[cfg(feature = "serializer")]
    fn context(
        &self,
        config: &Configuration,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        let (Some(parent), Some(factory)) = (parent, &self.class_metadata_factory) else {
            return Ok(self.default_context.clone());
        };
        if !factory.has_metadata_for(ClassOrObject::Class(&parent.class)) {
            return Ok(self.default_context.clone());
        }

        let metadata = factory.get_metadata_for(ClassOrObject::Class(&parent.class))?;
        let Some(attribute_metadata) = metadata.attribute(&parent.property) else {
            return Ok(self.default_context.clone());
        };

        let mut context = if config.direction == Some(crate::Direction::Input) {
            attribute_metadata.get_denormalization_context_for_groups(&config.groups)
        } else {
            attribute_metadata.get_normalization_context_for_groups(&config.groups)
        };
        context.union(&self.default_context);
        Ok(context)
    }

    #[cfg(not(feature = "serializer"))]
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the other build reads the serializer's mapping"
    )]
    fn context(
        &self,
        _config: &Configuration,
        _parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        Ok(self.default_context.clone())
    }
}

/// `$class::cases()`.
fn enum_cases(class: &str) -> Result<Vec<Object>> {
    let cases = symfony_php_classes::enum_cases(class);
    #[cfg(feature = "serializer")]
    let cases = cases.or_else(|| symfony_serializer::php::enum_cases(class));
    cases.ok_or_else(|| {
        Error::Logic(format!(
            "The cases of the enum \"{class}\" are not declared."
        ))
    })
}

/// `$case->value` for a backed enum, `$case->name` for another one.
pub fn enum_value(case: &Object) -> Value {
    case.downcast_ref::<EnumCase>().map_or(Value::Null, |case| {
        case.value()
            .cloned()
            .unwrap_or_else(|| Value::from(case.name()))
    })
}

/// `['type' => 'string', 'format' => $format]`.
fn text(format: Option<&str>) -> PhpArray {
    let mut schema = php_array!["type" => "string"];
    if let Some(format) = format {
        schema.insert("format", format.into());
    }
    schema
}

impl ClassSchemaResolverInterface for NativeClassSchemaResolver {
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        _document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        let class = class_name(ty);
        let is_a =
            |parent: &str| class.eq_ignore_ascii_case(parent) || class_table::is_a(class, parent);

        let schema = if is_a("DateTimeInterface") {
            let format = self.option("datetime_format", config, parent)?;
            text(match format.as_ref() {
                None => Some("date-time"),
                Some(Value::String(format)) => match format.as_bytes() {
                    b"Y-m-d\\TH:i:sP" | b"Y-m-d\\TH:i:s.vP" => Some("date-time"),
                    b"Y-m-d" => Some("date"),
                    _ => None,
                },
                Some(_) => None,
            })
        } else if is_a("DateInterval") {
            text(Some("duration"))
        } else if is_a("SplFileInfo") {
            text(Some("binary"))
        } else if TEXT_CLASSES.into_iter().any(is_a) {
            text(None)
        } else if is_a("Symfony\\Component\\Uid\\Uuid") {
            let format = self.option("uid_normalization_format", config, parent)?;
            text(match uid_format(format.as_ref()) {
                b"canonical" | b"rfc4122" => Some("uuid"),
                _ => None,
            })
        } else if is_a("Symfony\\Component\\Uid\\Ulid") {
            let format = self.option("uid_normalization_format", config, parent)?;
            text(match uid_format(format.as_ref()) {
                b"canonical" | b"base32" => Some("ulid"),
                b"rfc4122" => Some("uuid"),
                _ => None,
            })
        } else if matches!(ty, Type::Enum(_) | Type::BackedEnum(_))
            || class_table::get(class)
                .is_some_and(|entry| matches!(entry.kind, ClassKind::Enum { .. }))
        {
            let backing = match ty {
                Type::BackedEnum(ty) => Some(ty.get_backing_type().get_type_identifier()),
                _ => class_table::enum_backing_type(class),
            };
            let ty = if backing == Some(TypeIdentifier::Int) {
                "integer"
            } else {
                "string"
            };
            php_array![
                "type" => ty,
                "enum" => PhpArray::list(enum_cases(class)?.iter().map(enum_value)),
            ]
        } else {
            return Ok(None);
        };

        Ok(Some(schema))
    }
}

/// `$context['uid_normalization_format'] ?? 'canonical'`.
fn uid_format(format: Option<&Value>) -> &[u8] {
    match format {
        None => b"canonical",
        Some(Value::String(format)) => format.as_bytes(),
        Some(_) => b"",
    }
}
