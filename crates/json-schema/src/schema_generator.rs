//! Port of Symfony\Component\JsonSchema\SchemaGenerator.php and
//! `SchemaGeneratorInterface.php`: generates the JSON Schema of a type.
//!
//! Objects are described by definitions referenced from the root, the
//! returned [`Schema`] holds both and renders them for the configured
//! dialect. [`Schema::flatten`] inlines the definitions afterwards.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema SchemaGenerator.php SchemaGeneratorInterface.php

mod defaults;
mod generics;
mod parameters;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array, serialize};
use symfony_php_call_stack::with_room;
use symfony_property_info::extractor::{PhpStanExtractor, ReflectionExtractor};
use symfony_property_info::{
    Context, PropertyInfoExtractor, PropertyInfoExtractorInterface, PropertyInitializableExtractor,
};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use symfony_type_info::{ShapeItem, Type, TypeIdentifier, class_table};
#[cfg(feature = "serializer")]
use {
    symfony_property_info::PropertyListExtractor,
    symfony_serializer::ClassOrObject,
    symfony_serializer::mapping::factory::{ClassMetadataFactory, ClassMetadataFactoryInterface},
    symfony_serializer::mapping::loader::AttributeLoader,
    symfony_serializer::mapping::{
        ClassDiscriminatorFromClassMetadata, ClassDiscriminatorMapping,
        ClassDiscriminatorResolverInterface,
    },
    symfony_serializer::name_converter::{MetadataAwareNameConverter, NameConverterInterface},
    symfony_serializer::property_info::SerializerExtractor,
};

pub use self::parameters::Parameter;
#[cfg(feature = "serializer")]
use crate::array::unique;
use crate::array::{array, contains, has, non_null, spread, types, with};
use crate::class_schema_resolver::{ClassSchemaResolverInterface, NativeClassSchemaResolver};
use crate::configuration::Options;
use crate::definition_policy::{DefinitionPolicyInterface, ShortNameDefinitionPolicy};
use crate::definition_processor::DefinitionProcessorInterface;
use crate::property_schema_enricher::{
    AttributePropertySchemaEnricher, PropertySchema, PropertySchemaEnricherInterface,
};
use crate::property_schema_provider::PropertySchemaProviderInterface;
use crate::schema_document::class_name;
use crate::{
    Configuration, DefinitionParent, Dialect, DialectKeywords, Direction, Error, NullSyntax,
    Result, Schema, SchemaDocument,
};

/// `SchemaGeneratorInterface`: generates the JSON Schema of a type.
pub trait SchemaGeneratorInterface: Send + Sync {
    /// `generate($type, $config, $document)`: `document` collects the
    /// definitions, to share them with other generated schemas.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a type that JSON cannot represent,
    /// `LogicException` when two shapes get the same definition name, and
    /// what the extractors and the extensions throw.
    fn generate(
        &self,
        ty: &Type,
        config: &Configuration,
        document: Option<&SchemaDocument>,
    ) -> Result<Schema>;

    /// `generateForParameters($parameters, $config, $document)`: generates
    /// the schema of the arguments of a function, for example the input of
    /// a tool exposed to an AI agent.
    ///
    /// The root is an object with one property per parameter, in order,
    /// described by the type, the default value, the @param description
    /// and the `#[JsonSchemaConstraint]` attribute of the parameter.
    /// Parameters that have no default value are required.
    ///
    /// # Errors
    ///
    /// As for [`SchemaGeneratorInterface::generate`].
    fn generate_for_parameters(
        &self,
        parameters: &[Parameter<'_>],
        config: &Configuration,
        document: Option<&SchemaDocument>,
    ) -> Result<Schema>;
}

/// The generator's `$propertyInfoExtractor`, with its
/// `PropertyInitializableExtractorInterface` when it has one.
#[derive(Clone)]
pub struct Extractor {
    info: Arc<dyn PropertyInfoExtractorInterface>,
    initializable: Option<Arc<dyn PropertyInitializableExtractor>>,
}

impl Extractor {
    /// An extractor that does not tell which properties the constructor
    /// sets.
    pub const fn new(info: Arc<dyn PropertyInfoExtractorInterface>) -> Self {
        Self {
            info,
            initializable: None,
        }
    }

    /// An extractor that also tells which properties the constructor sets.
    pub fn with_initializable<E>(extractor: Arc<E>) -> Self
    where
        E: PropertyInfoExtractorInterface + PropertyInitializableExtractor + 'static,
    {
        Self {
            info: Arc::clone(&extractor) as Arc<dyn PropertyInfoExtractorInterface>,
            initializable: Some(extractor),
        }
    }
}

impl From<PropertyInfoExtractor> for Extractor {
    fn from(extractor: PropertyInfoExtractor) -> Self {
        Self::with_initializable(Arc::new(extractor))
    }
}

/// The constructor arguments of [`SchemaGenerator`] after the first one.
#[derive(Clone, Default)]
pub struct GeneratorOptions {
    /// [`ShortNameDefinitionPolicy`] by default.
    pub definition_policy: Option<Arc<dyn DefinitionPolicyInterface>>,
    pub class_schema_resolvers: Vec<Arc<dyn ClassSchemaResolverInterface>>,
    pub property_schema_providers: Vec<Arc<dyn PropertySchemaProviderInterface>>,
    pub property_schema_enrichers: Vec<Arc<dyn PropertySchemaEnricherInterface>>,
    pub definition_processors: Vec<Arc<dyn DefinitionProcessorInterface>>,
    #[cfg(feature = "serializer")]
    pub name_converter: Option<Arc<dyn NameConverterInterface>>,
    #[cfg(feature = "serializer")]
    pub class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    /// By default the resolver of the class metadata factory.
    #[cfg(feature = "serializer")]
    pub class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    /// By default `TypeResolver::create()`.
    pub type_resolver: Option<Arc<dyn TypeResolverInterface>>,
}

/// `SchemaGenerator`. A clone is the same generator.
#[derive(Clone)]
pub struct SchemaGenerator(Arc<Inner>);

struct Inner {
    extractor: Extractor,
    definition_policy: Arc<dyn DefinitionPolicyInterface>,
    options: GeneratorOptions,
    type_resolver: OnceLock<Arc<dyn TypeResolverInterface>>,
    type_context_factory: OnceLock<TypeContextFactory>,
    template_names: Mutex<HashMap<String, Arc<[String]>>>,
}

impl std::fmt::Debug for SchemaGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SchemaGenerator").finish_non_exhaustive()
    }
}

/// The document of a build, with the property through which the type is
/// reached.
#[derive(Clone, Copy)]
struct Place<'a> {
    config: &'a Configuration,
    parent: Option<&'a Arc<DefinitionParent>>,
    document: &'a SchemaDocument,
}

impl SchemaGenerator {
    /// `new SchemaGenerator($propertyInfoExtractor, ...)`.
    #[cfg_attr(
        not(feature = "serializer"),
        expect(unused_mut, reason = "the serializer's defaults")
    )]
    pub fn new(extractor: impl Into<Extractor>, mut options: GeneratorOptions) -> Self {
        #[cfg(feature = "serializer")]
        if options.class_discriminator_resolver.is_none() {
            options.class_discriminator_resolver =
                options.class_metadata_factory.as_ref().map(|factory| {
                    Arc::new(ClassDiscriminatorFromClassMetadata::new(Arc::clone(
                        factory,
                    ))) as Arc<dyn ClassDiscriminatorResolverInterface>
                });
        }

        Self(Arc::new(Inner {
            extractor: extractor.into(),
            definition_policy: options
                .definition_policy
                .clone()
                .unwrap_or_else(|| Arc::new(ShortNameDefinitionPolicy::new())),
            type_resolver: options
                .type_resolver
                .clone()
                .map_or_else(OnceLock::new, OnceLock::from),
            options,
            type_context_factory: OnceLock::new(),
            template_names: Mutex::default(),
        }))
    }

    /// `create($definitionPolicy, $classSchemaResolvers,
    /// $propertySchemaProviders, $propertySchemaEnrichers,
    /// $definitionProcessors)`: a generator that uses the available
    /// components, with additional extensions: those of `extensions`,
    /// whose other fields are not read.
    ///
    /// The given resolvers and providers run before the built-in ones, the
    /// given enrichers and processors after them.
    pub fn create(extensions: GeneratorOptions) -> Self {
        let reflection_extractor = Arc::new(ReflectionExtractor::default());
        let php_stan_extractor = Arc::new(PhpStanExtractor::default());

        #[cfg(feature = "serializer")]
        let class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface> = Arc::new(
            ClassMetadataFactory::new(Arc::new(AttributeLoader::default())),
        );
        #[cfg(feature = "serializer")]
        let list_extractors = vec![
            Arc::new(SerializerExtractor::new(Arc::clone(
                &class_metadata_factory,
            ))) as Arc<dyn PropertyListExtractor>,
            Arc::clone(&reflection_extractor) as _,
        ];
        #[cfg(not(feature = "serializer"))]
        let list_extractors = vec![Arc::clone(&reflection_extractor) as _];

        let native_resolver = NativeClassSchemaResolver::default();
        #[cfg(feature = "serializer")]
        let native_resolver =
            native_resolver.with_class_metadata_factory(Arc::clone(&class_metadata_factory));

        let extractor = PropertyInfoExtractor::new(
            list_extractors,
            vec![
                Arc::clone(&php_stan_extractor) as _,
                Arc::clone(&reflection_extractor) as _,
            ],
            vec![php_stan_extractor],
            vec![Arc::clone(&reflection_extractor) as _],
            vec![reflection_extractor],
        );

        let mut resolvers = extensions.class_schema_resolvers;
        resolvers.push(Arc::new(native_resolver));

        let mut enrichers = built_in_enrichers();
        enrichers.extend(extensions.property_schema_enrichers);

        Self::new(
            extractor,
            GeneratorOptions {
                definition_policy: extensions.definition_policy,
                class_schema_resolvers: resolvers,
                property_schema_providers: extensions.property_schema_providers,
                property_schema_enrichers: enrichers,
                definition_processors: extensions.definition_processors,
                #[cfg(feature = "serializer")]
                name_converter: Some(Arc::new(MetadataAwareNameConverter::new(
                    Arc::clone(&class_metadata_factory),
                    None,
                ))),
                #[cfg(feature = "serializer")]
                class_metadata_factory: Some(class_metadata_factory),
                #[cfg(feature = "serializer")]
                class_discriminator_resolver: None,
                type_resolver: None,
            },
        )
    }

    /// `buildRoot($document, $build)`.
    fn build_root(
        &self,
        document: Option<&SchemaDocument>,
        config: &Configuration,
        build: impl FnOnce(&Inner, &SchemaDocument) -> Result<PhpArray>,
    ) -> Result<Schema> {
        let new_document;
        let document = if let Some(document) = document {
            document
        } else {
            new_document = SchemaDocument::new();
            &new_document
        };

        let inner = Arc::clone(&self.0);
        let previous_describer =
            document.set_describer(Some(Arc::new(move |ty, config, parent, document| {
                inner.type_schema(
                    ty,
                    Place {
                        config,
                        parent,
                        document,
                    },
                )
            })));

        let root = document.transactional(|| build(&self.0, document));
        document.set_describer(previous_describer);

        Ok(document.create_schema(root?, &config.dialect))
    }
}

impl SchemaGeneratorInterface for SchemaGenerator {
    fn generate(
        &self,
        ty: &Type,
        config: &Configuration,
        document: Option<&SchemaDocument>,
    ) -> Result<Schema> {
        self.build_root(document, config, |inner, document| {
            inner.type_schema(
                ty,
                Place {
                    config,
                    parent: None,
                    document,
                },
            )
        })
    }

    fn generate_for_parameters(
        &self,
        parameters: &[Parameter<'_>],
        config: &Configuration,
        document: Option<&SchemaDocument>,
    ) -> Result<Schema> {
        self.build_root(document, config, |inner, document| {
            inner.parameters_schema(parameters, config, document)
        })
    }
}

/// The enrichers of `create()`.
fn built_in_enrichers() -> Vec<Arc<dyn PropertySchemaEnricherInterface>> {
    #[cfg(feature = "validator")]
    let validator = {
        let mut builder = symfony_validator::validation::create_validator_builder();
        // It fails only for a builder with its own metadata factory.
        let _ = builder.enable_attribute_mapping();
        crate::property_schema_enricher::ValidatorPropertySchemaEnricher::new(
            builder.get_validator(),
        )
    };

    vec![
        #[cfg(feature = "validator")]
        Arc::new(validator),
        Arc::new(AttributePropertySchemaEnricher),
    ]
}

/// `Cannot generate a JSON Schema for type "..."`.
fn unsupported(ty: &Type) -> Error {
    Error::invalid_argument(format!("Cannot generate a JSON Schema for type \"{ty}\"."))
}

fn identified_by(ty: &Type, identifier: TypeIdentifier) -> bool {
    ty.is_identified_by(&[identifier.into()])
}

/// `isRepresentable($type)`.
fn is_representable(ty: &Type) -> bool {
    match ty {
        Type::Union(_) | Type::Nullable(_) => union_types(ty)
            .iter()
            .any(|ty| !identified_by(ty, TypeIdentifier::Null) && is_representable(ty)),
        Type::Builtin(builtin) => !matches!(
            builtin.get_type_identifier(),
            TypeIdentifier::Callable | TypeIdentifier::Resource
        ),
        _ => true,
    }
}

/// `$type->getTypes()` of a union type, otherwise the type itself.
fn union_types(ty: &Type) -> &[Type] {
    ty.as_union()
        .map_or_else(|| std::slice::from_ref(ty), |union| union.get_types())
}

/// `wrapReferenceSiblings($schema, $dialect)`.
fn wrap_reference_siblings(mut schema: PhpArray, dialect: &Dialect) -> PhpArray {
    if dialect.supports_ref_siblings || non_null(&schema, "$ref").is_none() || schema.len() == 1 {
        return schema;
    }

    let reference = schema.remove(&"$ref".into()).unwrap_or_default();
    let reference = php_array!["$ref" => reference];
    let all_of = php_array!["allOf" => PhpArray::list([reference.into()])];
    spread(&all_of, &schema)
}

/// `isAllowedAttribute($property, $attributes)`.
fn is_allowed_attribute(property: &str, attributes: Option<&PhpArray>) -> bool {
    attributes.is_none_or(|attributes| {
        contains(attributes.values(), &property.into()) || has(attributes, property)
    })
}

/// `createChildConfiguration($config, $property)`.
fn child_configuration(config: &Configuration, property: &str) -> Configuration {
    let attributes = config
        .attributes
        .as_ref()
        .and_then(|attributes| array(attributes, property));
    let same = match (attributes, &config.attributes) {
        (None, None) => true,
        (Some(attributes), Some(all)) => {
            Value::from(attributes.clone()).identical(&Value::from(all.clone()))
        }
        _ => false,
    };
    if same {
        return config.clone();
    }

    Configuration::new(Options {
        attributes: attributes.cloned(),
        ..Options::clone(config)
    })
}

/// The array at `$parent[$key] ??= $default`.
fn child_array<'a>(
    parent: &'a mut PhpArray,
    key: &Key,
    default: impl FnOnce() -> PhpArray,
) -> Option<&'a mut PhpArray> {
    if !matches!(parent.get(key), Some(Value::Array(_))) {
        parent.insert(key.clone(), default().into());
    }
    match parent.get_mut(key) {
        Some(Value::Array(child)) => Some(child),
        _ => None,
    }
}

/// `setPropertySchema($object, $path, $schema, $required,
/// $allowExtraAttributes)`: sets the schema of a property, nested in
/// objects when the property is serialized at a path.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of the PHP method"
)]
fn set_property_schema(
    object: &mut PhpArray,
    path: &[String],
    schema: PhpArray,
    required: bool,
    allow_extra_attributes: bool,
) {
    let Some((name, path)) = path.split_first() else {
        return;
    };
    let key = Key::from(name.as_str());

    if let Some(properties) = child_array(object, &"properties".into(), PhpArray::new) {
        if path.is_empty() {
            properties.insert(key, schema.into());
        } else {
            let nested = child_array(properties, &key, || {
                let mut object = php_array!["type" => "object"];
                if !allow_extra_attributes {
                    object.insert("additionalProperties", false.into());
                }
                object
            });
            if let Some(nested) = nested {
                set_property_schema(nested, path, schema, required, allow_extra_attributes);
            }
        }
    }

    if required {
        add_required(object, name);
    }
}

/// Adds a name to `$object['required']`.
fn add_required(object: &mut PhpArray, name: &str) {
    let name = Value::from(name);
    if let Some(required) = child_array(object, &"required".into(), PhpArray::new)
        && !contains(required.values(), &name)
    {
        // A list has a next key.
        let _ = required.push(name);
    }
}

/// `makeNullable($schema, $dialect)`.
fn make_nullable(mut schema: PhpArray, dialect: &Dialect) -> PhpArray {
    if schema.is_empty() || DialectKeywords::allows_null(&schema) {
        return schema;
    }

    if let Some(value) = schema.remove(&"const".into()) {
        schema.insert("enum", PhpArray::list([value]).into());
    }

    if dialect.null_syntax != NullSyntax::Unsupported
        && let Some(Value::Array(values)) = schema.get_mut(&"enum".into())
    {
        // A list has a next key.
        let _ = values.push(Value::Null);
    }

    let null = || Value::from(php_array!["type" => "null"]);
    match dialect.null_syntax {
        NullSyntax::Unsupported => schema,
        NullSyntax::NullableFlag if non_null(&schema, "$ref").is_some() => {
            php_array!["allOf" => PhpArray::list([schema.into()]), "nullable" => true]
        }
        NullSyntax::NullableFlag => with(&schema, "nullable", true),
        NullSyntax::Union => {
            if non_null(&schema, "type").is_some() {
                let mut types = types(&schema);
                types.push("null".into());
                schema.insert("type", PhpArray::list(types).into());
                schema
            } else if let Some(any_of) = array(&schema, "anyOf").filter(|_| schema.len() == 1) {
                let any_of = PhpArray::list(any_of.values().cloned().chain([null()]));
                php_array!["anyOf" => any_of]
            } else {
                php_array!["anyOf" => PhpArray::list([schema.into(), null()])]
            }
        }
    }
}

/// The schemas as one: `$schemas[0]` or `['anyOf' => $schemas]`.
fn any_of(mut schemas: Vec<PhpArray>) -> PhpArray {
    if schemas.len() == 1 {
        schemas.swap_remove(0)
    } else {
        php_array!["anyOf" => PhpArray::list(schemas.into_iter().map(Value::from))]
    }
}

/// `buildBuiltinSchema($type, $dialect)`.
fn builtin_schema(ty: &Type, identifier: TypeIdentifier, dialect: &Dialect) -> Result<PhpArray> {
    let name = match identifier {
        TypeIdentifier::Int => "integer",
        TypeIdentifier::Float => "number",
        TypeIdentifier::Bool | TypeIdentifier::True | TypeIdentifier::False => "boolean",
        TypeIdentifier::String => "string",
        TypeIdentifier::Array | TypeIdentifier::Iterable => "array",
        TypeIdentifier::Object => "object",
        TypeIdentifier::Null => "null",
        TypeIdentifier::Mixed => return Ok(PhpArray::new()),
        TypeIdentifier::Callable
        | TypeIdentifier::Resource
        | TypeIdentifier::Never
        | TypeIdentifier::Void => return Err(unsupported(ty)),
    };
    let schema = php_array!["type" => name];

    Ok(match identifier {
        TypeIdentifier::True => spread(&schema, &dialect.const_(true.into())),
        TypeIdentifier::False => spread(&schema, &dialect.const_(false.into())),
        _ => schema,
    })
}

/// The shape's fingerprint: what may not differ between two uses of a
/// definition name.
fn fingerprint(ty: &Type, config: &Configuration) -> String {
    let text = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
    let names = |names: &[String]| Value::from(crate::array::strings(names));
    let shape = PhpArray::list([
        ty.to_string().into(),
        names(&config.groups),
        config.attributes.clone().map_or(Value::Null, Value::from),
        names(&config.ignored_attributes),
        config.allow_extra_attributes.into(),
        config
            .get_validation_group_names()
            .map_or(Value::Null, |groups| names(&groups)),
        text(&config.format),
        config
            .direction
            .map_or(Value::Null, |direction| direction.name().into()),
    ]);
    serialize::serialize(&shape.into())
        .to_string_lossy()
        .into_owned()
}

impl Inner {
    /// `buildTypeSchema($type, $config, $parent, $document)`.
    fn type_schema(&self, ty: &Type, place: Place<'_>) -> Result<PhpArray> {
        with_room(|| match ty {
            Type::Union(_) | Type::Nullable(_) => self.union_schema(union_types(ty), place),
            Type::Intersection(intersection) => {
                let schemas = intersection
                    .get_types()
                    .iter()
                    .map(|ty| self.type_schema(ty, place).map(Value::from))
                    .collect::<Result<Vec<_>>>()?;
                Ok(php_array!["allOf" => PhpArray::list(schemas)])
            }
            Type::ArrayShape(shape) => self.array_shape_schema(
                shape.get_shape(),
                shape.get_extra_key_type(),
                shape.get_extra_value_type(),
                place,
            ),
            Type::Collection(collection) => {
                let value_schema =
                    self.type_schema(&collection.get_collection_value_type(), place)?;
                let is_map = !collection.is_list()
                    && matches!(
                        collection.get_collection_key_type(),
                        Type::Builtin(key) if key.get_type_identifier() == TypeIdentifier::String
                    );
                Ok(if is_map {
                    php_array!["type" => "object", "additionalProperties" => value_schema]
                } else {
                    php_array!["type" => "array", "items" => value_schema]
                })
            }
            Type::ObjectShape(shape) => self.shape_schema(shape.get_shape(), place),
            Type::Generic(generic) => {
                let wrapped = generic.get_wrapped_type();
                if !wrapped.is_object_type() {
                    return self.type_schema(wrapped, place);
                }
                if generic.get_variable_types().is_empty()
                    || generics::requires_raw_definition(ty)
                    || generics::is_too_large(generic.get_variable_types())
                {
                    return self.object_schema(wrapped, place, true);
                }
                self.object_schema(ty, place, true)
            }
            Type::Template(template) => self.type_schema(template.get_wrapped_type(), place),
            Type::Object(_) | Type::Enum(_) | Type::BackedEnum(_) => {
                self.object_schema(ty, place, true)
            }
            Type::Builtin(builtin) => {
                builtin_schema(ty, builtin.get_type_identifier(), &place.config.dialect)
            }
        })
    }

    /// `buildUnionSchema($types, $config, $parent, $document)`.
    fn union_schema(&self, types: &[Type], place: Place<'_>) -> Result<PhpArray> {
        let mut nullable = false;
        let mut schemas: Vec<PhpArray> = Vec::new();
        let drop_unrepresentable = types
            .iter()
            .any(|ty| !identified_by(ty, TypeIdentifier::Null) && is_representable(ty));

        for ty in types {
            if ty.get_type_identifier() == Some(TypeIdentifier::Null) {
                nullable = true;
                continue;
            }

            if drop_unrepresentable && !is_representable(ty) {
                continue;
            }

            let schema = self.type_schema(ty, place)?;
            let value = Value::from(schema.clone());
            if !schemas
                .iter()
                .any(|known| Value::from(known.clone()).identical(&value))
            {
                schemas.push(schema);
            }
        }

        let dialect = &place.config.dialect;
        if schemas.is_empty() && nullable {
            return builtin_schema(&Type::null(), TypeIdentifier::Null, dialect);
        }

        let schema = any_of(schemas);
        Ok(if nullable {
            make_nullable(schema, dialect)
        } else {
            schema
        })
    }

    /// `buildArrayShapeSchema($type, $config, $parent, $document)`:
    /// list-shaped arrays are encoded as JSON arrays, other shapes as JSON
    /// objects.
    fn array_shape_schema(
        &self,
        shape: &[(Key, ShapeItem)],
        extra_key: Option<&Type>,
        extra_value: Option<&Type>,
        place: Place<'_>,
    ) -> Result<PhpArray> {
        let is_list = (0..).zip(shape).all(|(i, (key, _))| *key == Key::Int(i));
        if !is_list || extra_key.is_some_and(|key| !identified_by(key, TypeIdentifier::Int)) {
            let mut schema = self.shape_schema(shape, place)?;
            let additional = match extra_value {
                None => Value::Bool(false),
                Some(ty) => self.type_schema(ty, place)?.into(),
            };
            schema.insert("additionalProperties", additional);
            return Ok(schema);
        }

        // Merging PHP types can discard classes that serialize to arrays or
        // scalars instead of objects.
        let mut value_types: Vec<Type> = shape
            .iter()
            .map(|(_, item)| &item.ty)
            .chain(extra_value)
            .flat_map(|ty| union_types(ty).iter().cloned())
            .collect();
        if value_types
            .iter()
            .any(|ty| identified_by(ty, TypeIdentifier::Mixed))
        {
            value_types.clear();
        }
        value_types.sort_by_cached_key(ToString::to_string);
        if value_types.is_empty() {
            value_types.push(Type::mixed());
        }

        let mut schema =
            php_array!["type" => "array", "items" => self.union_schema(&value_types, place)?];

        let min_items = shape.iter().filter(|(_, item)| !item.optional).count();
        if min_items > 0 {
            schema.insert("minItems", count(min_items));
        }
        if extra_value.is_none() {
            schema.insert("maxItems", count(shape.len()));
        }

        Ok(schema)
    }

    /// `buildShapeSchema($shape, $config, $parent, $document)`.
    fn shape_schema(&self, shape: &[(Key, ShapeItem)], place: Place<'_>) -> Result<PhpArray> {
        let mut schema = php_array!["type" => "object"];

        for (key, item) in shape {
            let name = crate::array::key_text(key);
            let property = self.type_schema(&item.ty, place)?;
            if let Some(properties) = child_array(&mut schema, &"properties".into(), PhpArray::new)
            {
                properties.insert(key.clone(), property.into());
            }
            if !item.optional {
                add_required(&mut schema, &name);
            }
        }

        Ok(schema)
    }

    /// `buildObjectSchema($type, $config, $parent, $document,
    /// $resolveDiscriminator)`.
    #[cfg_attr(
        not(feature = "serializer"),
        expect(
            unused_variables,
            reason = "discriminator maps come from the serializer"
        )
    )]
    fn object_schema(
        &self,
        ty: &Type,
        place: Place<'_>,
        resolve_discriminator: bool,
    ) -> Result<PhpArray> {
        let Place {
            config,
            parent,
            document,
        } = place;
        let class = class_name(ty);

        for resolver in &self.options.class_schema_resolvers {
            if let Some(schema) = resolver.resolve(ty, config, document, parent)? {
                return Ok(schema);
            }
        }

        #[cfg(feature = "serializer")]
        if resolve_discriminator
            && let Some(resolver) = &self.options.class_discriminator_resolver
            && let Some(mapping) = resolver.get_mapping_for_class(class)?
        {
            return self.discriminated_schema(ty, &mapping, place);
        }

        let name = self
            .definition_policy
            .name_for(ty, config, document, parent)?;
        let fingerprint = fingerprint(ty, config);

        match document.reserve(&name, ty, &fingerprint, &config.dialect)? {
            None => {
                let mut definition = self.definition(ty, place)?;
                for processor in &self.options.definition_processors {
                    definition = processor.process(definition, ty, config, document, parent)?;
                }
                document.define(&name, definition);
            }
            Some((reserved_type, reserved_fingerprint)) => {
                if reserved_fingerprint != fingerprint {
                    return Err(Error::Logic(format!(
                        "Definition \"{name}\" already describes class \"{}\" with a different type or configuration, it cannot also describe class \"{class}\", \"{}\" must return distinct names for distinct shapes.",
                        class_name(&reserved_type),
                        self.definition_policy.class()
                    )));
                }
            }
        }

        Ok(php_array!["$ref" => format!("{}{name}", config.dialect.ref_path)])
    }

    /// `buildDiscriminatedSchema($type, $mapping, $config, $parent,
    /// $document)`: describes a class that declares a discriminator map:
    /// the value is one of the mapped classes, and the type property tells
    /// which one.
    #[cfg(feature = "serializer")]
    fn discriminated_schema(
        &self,
        ty: &Type,
        mapping: &ClassDiscriminatorMapping,
        place: Place<'_>,
    ) -> Result<PhpArray> {
        let config = place.config;
        let class = class_name(ty);
        let type_property = self.serialized_name(mapping.get_type_property(), class, config)?;

        let mut types_by_class: Vec<(&str, Vec<&str>)> = Vec::new();
        for (discriminator_type, mapped_class) in mapping.get_types_mapping() {
            match types_by_class
                .iter_mut()
                .find(|(class, _)| class == mapped_class)
            {
                Some((_, types)) => types.push(discriminator_type),
                None => types_by_class.push((mapped_class, vec![discriminator_type])),
            }
        }

        let mut schemas = Vec::new();
        for (mapped_class, types) in types_by_class {
            let mut schema = if mapped_class == class {
                self.object_schema(ty, place, false)?
            } else {
                self.object_schema(&Type::object_of(mapped_class), place, true)?
            };

            let is_default = mapping
                .get_default_type()
                .is_some_and(|default| types.contains(&default));
            if config.direction == Some(Direction::Output) || !is_default {
                let required = array(&schema, "required")
                    .into_iter()
                    .flat_map(|required| required.values().cloned())
                    .chain([type_property.as_str().into()]);
                let required = PhpArray::list(required);
                schema =
                    wrap_reference_siblings(with(&schema, "required", required), &config.dialect);
            }

            schemas.push(schema);
        }

        Ok(any_of(schemas))
    }

    /// `buildDefinition($objectType, $config, $parent, $document)`.
    fn definition(&self, object_type: &Type, place: Place<'_>) -> Result<PhpArray> {
        let config = place.config;
        let class = class_name(object_type);
        let bindings = self.bindings(object_type)?;

        let mut context = spread(&PhpArray::new(), &config.context);
        context.insert(
            "serializer_groups",
            if config.groups.is_empty() {
                Value::Null
            } else {
                crate::array::strings(&config.groups).into()
            },
        );
        let context = Context::from_php_array(&context);

        let mut definition = php_array!["type" => "object"];
        let properties = self.extractor.info.get_properties(class, &context)?;
        for property in properties.unwrap_or_default() {
            self.add_property(
                &mut definition,
                class,
                &property,
                &bindings,
                &context,
                place,
            )?;
        }

        #[cfg(feature = "serializer")]
        self.add_discriminator_properties(&mut definition, class, config)?;

        if !config.allow_extra_attributes {
            definition.insert("additionalProperties", false.into());
        }

        Ok(definition)
    }

    /// The property's part of `buildDefinition()`.
    fn add_property(
        &self,
        definition: &mut PhpArray,
        class: &str,
        property: &str,
        bindings: &[(String, Type)],
        context: &Context,
        place: Place<'_>,
    ) -> Result<()> {
        let Place {
            config, document, ..
        } = place;
        let info = &self.extractor.info;

        if config.ignored_attributes.iter().any(|p| p == property)
            || !is_allowed_attribute(property, config.attributes.as_ref())
        {
            return Ok(());
        }

        let readable = info.is_readable(class, property, context)?.unwrap_or(false);
        let writable = info.is_writable(class, property, context)?.unwrap_or(false)
            || self.extractor.initializable.as_ref().is_some_and(|e| {
                e.is_initializable(class, property, context)
                    .unwrap_or(false)
            });

        if (!readable && !writable && config.groups.is_empty())
            || (config.direction == Some(Direction::Input) && !writable)
            || (config.direction == Some(Direction::Output) && !readable)
        {
            return Ok(());
        }

        let mut ty = info.get_type(class, property, context)?;
        if let Some(original) = ty.as_ref().filter(|_| !bindings.is_empty()) {
            ty = Some(generics::substitute(original, bindings, class, property)?);
        }

        let mut schema = match self.provide_schema(class, property, config, document)? {
            Some(schema) => schema,
            None => match &ty {
                None => PhpArray::new(),
                Some(ty) if !is_representable(ty) => return Ok(()),
                Some(ty) => {
                    let parent = place.parent.cloned();
                    let parent = DefinitionParent::new(class, property, config.clone(), parent);
                    self.type_schema(
                        ty,
                        Place {
                            config: &child_configuration(config, property),
                            parent: Some(&parent),
                            document,
                        },
                    )?
                }
            },
        };

        if let Some(default) = defaults::property_default(class, property)
            .and_then(|default| defaults::normalize(&default, &schema))
        {
            schema.insert("default", default);
        }

        if config.direction.is_none() && readable && !writable {
            schema.insert("readOnly", true.into());
        }

        if config.direction.is_none() && writable && !readable {
            schema.insert("writeOnly", true.into());
        }

        if non_null(&schema, "description").is_none()
            && let Some(description) = info
                .get_short_description(class, property, context)
                .filter(|description| !description.is_empty())
        {
            schema.insert("description", description.into());
        }

        let required = if config.direction == Some(Direction::Output) {
            defaults::is_always_initialized(class, property)
        } else {
            defaults::is_mandatory_constructor_argument(class, property)
        };
        let mut property_schema = PropertySchema {
            class: class.to_owned(),
            property: property.to_owned(),
            ty,
            schema,
            required,
        };
        for enricher in &self.options.property_schema_enrichers {
            property_schema = enricher.enrich(property_schema, config, document)?;
        }

        set_property_schema(
            definition,
            &self.serialized_path(class, property, config)?,
            wrap_reference_siblings(property_schema.schema, &config.dialect),
            property_schema.required,
            config.allow_extra_attributes,
        );
        Ok(())
    }

    /// `provideSchema($class, $property, $config, $document)`.
    fn provide_schema(
        &self,
        class: &str,
        property: &str,
        config: &Configuration,
        document: &SchemaDocument,
    ) -> Result<Option<PhpArray>> {
        for provider in &self.options.property_schema_providers {
            if let Some(schema) = provider.provide(class, property, config, document)? {
                return Ok(Some(schema));
            }
        }

        Ok(None)
    }

    /// The template arguments of the type, by template name.
    fn bindings(&self, object_type: &Type) -> Result<Vec<(String, Type)>> {
        let Type::Generic(generic) = object_type else {
            return Ok(Vec::new());
        };
        let names = self.template_names(class_name(object_type))?;
        Ok(names
            .iter()
            .cloned()
            .zip(generic.get_variable_types().iter().cloned())
            .collect())
    }

    /// `getTemplateNames($class)`.
    fn template_names(&self, class: &str) -> Result<Arc<[String]>> {
        let cache = || {
            self.template_names
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(names) = cache().get(class) {
            return Ok(Arc::clone(names));
        }

        let names: Arc<[String]> =
            if class_table::class_exists(class) || class_table::interface_exists(class) {
                self.type_context_factory
                    .get_or_init(|| {
                        TypeContextFactory::with_string_type_resolver(Arc::default(), Vec::new())
                    })
                    .create_from_class_name(class, None)?
                    .templates
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect()
            } else {
                Arc::default()
            };
        cache().insert(class.to_owned(), Arc::clone(&names));
        Ok(names)
    }

    /// The type resolver of parameters.
    fn type_resolver(&self) -> &dyn TypeResolverInterface {
        self.type_resolver
            .get_or_init(|| Arc::new(TypeResolver::create(None)))
            .as_ref()
    }

    /// `getSerializedPath(...) ?? [getSerializedName(...)]`.
    #[cfg(feature = "serializer")]
    fn serialized_path(
        &self,
        class: &str,
        property: &str,
        config: &Configuration,
    ) -> Result<Vec<String>> {
        use symfony_property_access::PropertyPathInterface;

        if let Some(factory) = &self.options.class_metadata_factory
            && factory.has_metadata_for(ClassOrObject::Class(class))
        {
            let metadata = factory.get_metadata_for(ClassOrObject::Class(class))?;
            if let Some(path) = metadata
                .attribute(property)
                .and_then(|attribute| attribute.get_serialized_path_for_groups(&config.groups))
            {
                return Ok(path.get_elements());
            }
        }

        Ok(vec![self.serialized_name(property, class, config)?])
    }

    #[cfg(not(feature = "serializer"))]
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the other build reads the serializer's mapping"
    )]
    fn serialized_path(
        &self,
        _class: &str,
        property: &str,
        _config: &Configuration,
    ) -> Result<Vec<String>> {
        Ok(vec![property.to_owned()])
    }

    /// `getSerializedName($property, $class, $config)`.
    #[cfg(feature = "serializer")]
    fn serialized_name(
        &self,
        property: &str,
        class: &str,
        config: &Configuration,
    ) -> Result<String> {
        let Some(name_converter) = &self.options.name_converter else {
            return Ok(property.to_owned());
        };

        let mut context = PhpArray::new();
        if !config.groups.is_empty() {
            context.insert("groups", crate::array::strings(&config.groups).into());
        }
        if let Some(attributes) = config.attributes.as_ref().filter(|a| !a.is_empty()) {
            context.insert("attributes", attributes.clone().into());
        }
        Ok(name_converter.normalize(property, Some(class), config.format.as_deref(), &context)?)
    }

    /// The type properties' part of `buildDefinition()`.
    #[cfg(feature = "serializer")]
    fn add_discriminator_properties(
        &self,
        definition: &mut PhpArray,
        class: &str,
        config: &Configuration,
    ) -> Result<()> {
        let mut type_properties = PhpArray::new();
        for (type_property, types) in self.discriminator_types(class)? {
            let values = match types.as_slice() {
                [ty] => config.dialect.const_(ty.as_str().into()),
                types => php_array!["enum" => crate::array::strings(types)],
            };
            type_properties.insert(
                self.serialized_name(&type_property, class, config)?,
                spread(&php_array!["type" => "string"], &values).into(),
            );
        }
        if type_properties.is_empty() {
            return Ok(());
        }

        let mut properties = array(definition, "properties").cloned().unwrap_or_default();
        for (name, type_schema) in type_properties.clone().iter() {
            if let (Some(Value::Array(schema)), Value::Array(type_schema)) =
                (properties.get(name), type_schema)
            {
                properties.insert(name.clone(), spread(schema, type_schema).into());
                type_properties.remove(name);
            }
        }

        if config.direction == Some(Direction::Output) {
            let required = array(definition, "required").cloned().unwrap_or_default();
            let required = unique(
                type_properties
                    .keys()
                    .map(Key::to_value)
                    .chain(required.values().cloned()),
            );
            definition.insert("required", required.into());
        }

        type_properties.union(&properties);
        definition.insert("properties", type_properties.into());
        Ok(())
    }

    /// `getDiscriminatorTypes($class)`: the values the type property of
    /// each discriminator map the class takes part in can have.
    #[cfg(feature = "serializer")]
    fn discriminator_types(&self, class: &str) -> Result<Vec<(String, Vec<String>)>> {
        let mut types: Vec<(String, Vec<String>)> = Vec::new();
        let (Some(resolver), Some(entry)) = (
            &self.options.class_discriminator_resolver,
            class_table::get(class),
        ) else {
            return Ok(types);
        };

        let mapping_classes = std::iter::once(class.to_owned())
            .chain(entry.info.parents.iter().cloned())
            .chain(class_table::class_implements(class));
        for mapping_class in mapping_classes {
            let Some(mapping) = resolver.get_mapping_for_class(&mapping_class)? else {
                continue;
            };
            let Some(ty) = mapping.get_mapped_object_type(ClassOrObject::Class(class)) else {
                continue;
            };
            let type_property = mapping.get_type_property();
            if types.iter().any(|(known, _)| known == type_property) {
                continue;
            }

            let mapped_class = mapping.get_class_for_type(ty);
            let values = mapping
                .get_types_mapping()
                .iter()
                .filter(|(_, class)| Some(class.as_str()) == mapped_class)
                .map(|(ty, _)| ty.clone())
                .collect();
            types.push((type_property.to_owned(), values));
        }

        Ok(types)
    }
}

/// `\count($values)` as a value.
fn count(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}
