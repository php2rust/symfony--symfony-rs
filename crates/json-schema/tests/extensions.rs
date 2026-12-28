//! The fixtures that implement the component's interfaces.
//!
//! Upstream: symfony/json-schema Tests/Fixtures/ConstantNameDefinitionPolicy.php Tests/Fixtures/FailingPropertySchemaProvider.php Tests/Fixtures/FallbackClassSchemaResolver.php Tests/Fixtures/FixedPropertySchemaProvider.php Tests/Fixtures/FixedSchemaPropertySchemaEnricher.php Tests/Fixtures/IdentifierDefinitionProcessor.php Tests/Fixtures/IriReferenceClassSchemaResolver.php Tests/Fixtures/ListOfClassSchemaResolver.php Tests/Fixtures/MarkingPropertySchemaEnricher.php Tests/Fixtures/RecordingClassSchemaResolver.php Tests/Fixtures/RecordingDefinitionPolicy.php Tests/Fixtures/RecordingDefinitionProcessor.php Tests/Fixtures/RecordingNameConverter.php Tests/Fixtures/RecordingPropertyListExtractor.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_json_schema::class_schema_resolver::ClassSchemaResolverInterface;
use php2rs_rustfony_json_schema::definition_policy::{
    DefinitionPolicyInterface, ShortNameDefinitionPolicy,
};
use php2rs_rustfony_json_schema::definition_processor::DefinitionProcessorInterface;
use php2rs_rustfony_json_schema::property_schema_enricher::{
    PropertySchema, PropertySchemaEnricherInterface,
};
use php2rs_rustfony_json_schema::property_schema_provider::PropertySchemaProviderInterface;
use php2rs_rustfony_json_schema::{
    Configuration, DefinitionParent, Error, Result, SchemaDocument, class_name,
};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_property_info::{Context, PropertyListExtractor};
use symfony_serializer::name_converter::NameConverterInterface;
use symfony_type_info::Type;

use crate::support::ty;

/// A type and the property that leads to it, as the extensions get them.
pub type Call = (Type, Option<Arc<DefinitionParent>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives every definition the same name.
pub struct ConstantNameDefinitionPolicy(String);

impl ConstantNameDefinitionPolicy {
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }
}

impl DefinitionPolicyInterface for ConstantNameDefinitionPolicy {
    fn name_for(
        &self,
        _: &Type,
        _: &Configuration,
        _: &SchemaDocument,
        _: Option<&Arc<DefinitionParent>>,
    ) -> Result<String> {
        Ok(self.0.clone())
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\ConstantNameDefinitionPolicy"
    }
}

/// Cannot describe the properties of a class.
pub struct FailingPropertySchemaProvider(String);

impl FailingPropertySchemaProvider {
    pub fn new(class: &str) -> Self {
        Self(class.to_owned())
    }
}

impl PropertySchemaProviderInterface for FailingPropertySchemaProvider {
    fn provide(
        &self,
        class: &str,
        property: &str,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<Option<PhpArray>> {
        if class == self.0 {
            return Err(Error::invalid_argument(format!(
                "Cannot describe \"{class}::${property}\"."
            )));
        }
        Ok(None)
    }
}

/// Describes a class as another one, or as an object when that fails.
pub struct FallbackClassSchemaResolver {
    class: String,
    described_class: String,
}

impl FallbackClassSchemaResolver {
    pub fn new(class: &str, described_class: &str) -> Self {
        Self {
            class: class.to_owned(),
            described_class: described_class.to_owned(),
        }
    }
}

impl ClassSchemaResolverInterface for FallbackClassSchemaResolver {
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        if class_name(ty) != self.class {
            return Ok(None);
        }
        match document.describe(&ty::object(&self.described_class), config, parent) {
            Err(Error::InvalidArgument { .. }) => Ok(Some(php_array!["type" => "object"])),
            described => described.map(Some),
        }
    }
}

/// Gives the schema of one property.
pub struct FixedPropertySchemaProvider {
    class: String,
    property: String,
    schema: PhpArray,
}

impl FixedPropertySchemaProvider {
    pub fn new(class: &str, property: &str, schema: PhpArray) -> Self {
        Self {
            class: class.to_owned(),
            property: property.to_owned(),
            schema,
        }
    }
}

impl PropertySchemaProviderInterface for FixedPropertySchemaProvider {
    fn provide(
        &self,
        class: &str,
        property: &str,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<Option<PhpArray>> {
        Ok((class == self.class && property == self.property).then(|| self.schema.clone()))
    }
}

/// Replaces every property schema.
pub struct FixedSchemaPropertySchemaEnricher(PhpArray);

impl FixedSchemaPropertySchemaEnricher {
    pub const fn new(schema: PhpArray) -> Self {
        Self(schema)
    }
}

impl PropertySchemaEnricherInterface for FixedSchemaPropertySchemaEnricher {
    fn enrich(
        &self,
        property: PropertySchema,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<PropertySchema> {
        Ok(property.with_schema(self.0.clone()))
    }
}

/// Adds an `@id` property.
pub struct IdentifierDefinitionProcessor;

impl DefinitionProcessorInterface for IdentifierDefinitionProcessor {
    fn process(
        &self,
        mut definition: PhpArray,
        _: &Type,
        _: &Configuration,
        _: &SchemaDocument,
        _: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        let mut properties = php_array!["@id" => php_array!["type" => "string"]];
        if let Some(Value::Array(declared)) = definition.get(&Key::from("properties")) {
            for (name, schema) in declared {
                properties.insert(name.clone(), schema.clone());
            }
        }
        definition.insert("properties", properties.into());
        Ok(definition)
    }
}

/// Describes a class reached through a property as the IRI of its item.
pub struct IriReferenceClassSchemaResolver(String);

impl IriReferenceClassSchemaResolver {
    pub fn new(class: &str) -> Self {
        Self(class.to_owned())
    }
}

impl ClassSchemaResolverInterface for IriReferenceClassSchemaResolver {
    fn resolve(
        &self,
        ty: &Type,
        _: &Configuration,
        _: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        Ok((parent.is_some() && class_name(ty) == self.0)
            .then(|| php_array!["type" => "string", "format" => "iri-reference"]))
    }
}

/// Describes a class as a list of another one.
pub struct ListOfClassSchemaResolver {
    class: String,
    item_class: String,
}

impl ListOfClassSchemaResolver {
    pub fn new(class: &str, item_class: &str) -> Self {
        Self {
            class: class.to_owned(),
            item_class: item_class.to_owned(),
        }
    }
}

impl ClassSchemaResolverInterface for ListOfClassSchemaResolver {
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        if class_name(ty) != self.class {
            return Ok(None);
        }
        let items = document.describe(&ty::object(&self.item_class), config, parent)?;
        Ok(Some(php_array!["type" => "array", "items" => items]))
    }
}

/// Marks every property schema.
pub struct MarkingPropertySchemaEnricher;

impl PropertySchemaEnricherInterface for MarkingPropertySchemaEnricher {
    fn enrich(
        &self,
        property: PropertySchema,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<PropertySchema> {
        let mut schema = property.schema.clone();
        schema.insert("x-enriched", true.into());
        Ok(property.with_schema(schema))
    }
}

/// Records what it is asked to resolve.
#[derive(Default)]
pub struct RecordingClassSchemaResolver {
    calls: Mutex<Vec<Call>>,
    configs: Mutex<Vec<Configuration>>,
}

impl RecordingClassSchemaResolver {
    pub fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }

    pub fn configs(&self) -> Vec<Configuration> {
        lock(&self.configs).clone()
    }
}

impl ClassSchemaResolverInterface for RecordingClassSchemaResolver {
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        _: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        lock(&self.calls).push((ty.clone(), parent.cloned()));
        lock(&self.configs).push(config.clone());
        Ok(None)
    }
}

/// Records what it is asked to name.
#[derive(Default)]
pub struct RecordingDefinitionPolicy {
    calls: Mutex<Vec<Call>>,
    decorated: ShortNameDefinitionPolicy,
}

impl RecordingDefinitionPolicy {
    pub fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }
}

impl DefinitionPolicyInterface for RecordingDefinitionPolicy {
    fn name_for(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<String> {
        lock(&self.calls).push((ty.clone(), parent.cloned()));
        self.decorated.name_for(ty, config, document, parent)
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\RecordingDefinitionPolicy"
    }
}

/// Records the definitions it processes and marks them.
pub struct RecordingDefinitionProcessor {
    calls: Mutex<Vec<Call>>,
    marker: String,
}

impl RecordingDefinitionProcessor {
    pub fn new(marker: &str) -> Self {
        Self {
            calls: Mutex::default(),
            marker: marker.to_owned(),
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }
}

impl Default for RecordingDefinitionProcessor {
    fn default() -> Self {
        Self::new("recorded")
    }
}

impl DefinitionProcessorInterface for RecordingDefinitionProcessor {
    fn process(
        &self,
        mut definition: PhpArray,
        ty: &Type,
        _: &Configuration,
        _: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        lock(&self.calls).push((ty.clone(), parent.cloned()));
        let key = Key::from("x-processors");
        let mut processors = match definition.get(&key) {
            Some(Value::Array(processors)) => processors.clone(),
            _ => PhpArray::new(),
        };
        processors.push(self.marker.as_str().into()).unwrap();
        definition.insert(key, processors.into());
        Ok(definition)
    }
}

/// The arguments of a `normalize()` call.
pub type NormalizeCall = (String, Option<String>, Option<String>, PhpArray);

/// Records the names it converts.
#[derive(Default)]
pub struct RecordingNameConverter(Mutex<Vec<NormalizeCall>>);

impl RecordingNameConverter {
    pub fn calls(&self) -> Vec<NormalizeCall> {
        lock(&self.0).clone()
    }
}

impl NameConverterInterface for RecordingNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &PhpArray,
    ) -> symfony_serializer::Result<String> {
        lock(&self.0).push((
            property_name.to_owned(),
            class.map(ToOwned::to_owned),
            format.map(ToOwned::to_owned),
            context.clone(),
        ));
        Ok(property_name.to_owned())
    }

    fn denormalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &PhpArray,
    ) -> symfony_serializer::Result<String> {
        Ok(property_name.to_owned())
    }
}

/// Records the context of each call.
#[derive(Debug, Default)]
pub struct RecordingPropertyListExtractor(Mutex<Vec<PhpArray>>);

impl RecordingPropertyListExtractor {
    pub fn contexts(&self) -> Vec<PhpArray> {
        lock(&self.0).clone()
    }
}

impl PropertyListExtractor for RecordingPropertyListExtractor {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> std::result::Result<Option<Vec<String>>, symfony_type_info::Exception> {
        lock(&self.0).push(context.to_php_array());
        ReflectionExtractor::default().get_properties(class, context)
    }
}
