//! `SchemaGenerator` with generic types.
//!
//! Upstream: symfony/json-schema Tests/GenericSchemaGeneratorTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_json_schema::class_schema_resolver::ClassSchemaResolverInterface;
use php2rs_rustfony_json_schema::definition_policy::ShortNameDefinitionPolicy;
use php2rs_rustfony_json_schema::definition_processor::DefinitionProcessorInterface;
use php2rs_rustfony_json_schema::property_schema_enricher::{
    PropertySchema, PropertySchemaEnricherInterface,
};
use php2rs_rustfony_json_schema::{
    Configuration, DefinitionParent, Dialect, Direction, Error, GeneratorOptions, Options, Result,
    SchemaDocument, SchemaGenerator, SchemaGeneratorInterface,
};
use rstest::rstest;
use symfony_property_info::extractor::{
    ConstructorExtractor, PhpStanExtractor, ReflectionExtractor,
};
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyInfoExtractor, PropertyListExtractor,
    PropertyTypeExtractor,
};
use symfony_type_info::{Exception, Type, TypeIdentifier};

use crate::extensions::{
    ConstantNameDefinitionPolicy, FixedPropertySchemaProvider, IriReferenceClassSchemaResolver,
    RecordingClassSchemaResolver, RecordingDefinitionPolicy, RecordingDefinitionProcessor,
};
use crate::fixtures::fixture;
use crate::support::{
    assert_contains, assert_error, assert_same, assert_same_schema, assert_same_values, at,
    class_of, create, create_reflection_property_info, create_with, definition, generate,
    generate_for_method, generate_in, generate_with, has_key, json, keys, object, root, strings,
    try_in, ty, type_of, types,
};

/// The types of some properties, by class and property.
struct PropertyMap(Vec<(String, String, Type)>);

impl PropertyMap {
    fn get(&self, class: &str, property: &str) -> Option<Type> {
        self.0
            .iter()
            .find(|(c, p, _)| c == class && p == property)
            .map(|(_, _, ty)| ty.clone())
    }
}

impl PropertyListExtractor for PropertyMap {
    fn get_properties(
        &self,
        class: &str,
        _: &Context,
    ) -> std::result::Result<Option<Vec<String>>, Exception> {
        let properties: Vec<String> = self
            .0
            .iter()
            .filter(|(c, _, _)| c == class)
            .map(|(_, property, _)| property.clone())
            .collect();
        Ok((!properties.is_empty()).then_some(properties))
    }
}

impl PropertyTypeExtractor for PropertyMap {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _: &Context,
    ) -> std::result::Result<Option<Type>, Exception> {
        Ok(self.get(class, property))
    }
}

impl PropertyAccessExtractor for PropertyMap {
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        _: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        Ok(self.get(class, property).map(|_| true))
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        _: &Context,
    ) -> std::result::Result<Option<bool>, Exception> {
        Ok(self.get(class, property).map(|_| true))
    }
}

/// `generatorForProperty($type)`: `$data` of `Envelope` has the type.
fn generator_for_property(ty: &Type) -> SchemaGenerator {
    generator_for_property_of(ty, &fixture("Generic\\Envelope"))
}

/// `generatorForProperty($type, $class)`.
fn generator_for_property_of(ty: &Type, class: &str) -> SchemaGenerator {
    let data = PropertyMap(vec![(class.to_owned(), "data".to_owned(), ty.clone())]);
    let reflection = Arc::new(ReflectionExtractor::default());
    let extractor = PropertyInfoExtractor::new(
        vec![Arc::clone(&reflection) as _],
        vec![
            Arc::new(data),
            Arc::new(PhpStanExtractor::default()),
            Arc::clone(&reflection) as _,
        ],
        vec![],
        vec![Arc::clone(&reflection) as _],
        vec![reflection],
    );
    SchemaGenerator::new(extractor, GeneratorOptions::default())
}

/// `generatorForPropertyMap($properties)`: class, property and type.
fn generator_for_property_map(properties: Vec<(String, String, Type)>) -> SchemaGenerator {
    let map = Arc::new(PropertyMap(properties));
    let reflection = Arc::new(ReflectionExtractor::default());
    let extractor = PropertyInfoExtractor::new(
        vec![Arc::clone(&map) as _, Arc::clone(&reflection) as _],
        vec![
            Arc::clone(&map) as _,
            Arc::new(PhpStanExtractor::default()),
            Arc::clone(&reflection) as _,
        ],
        vec![],
        vec![map, Arc::clone(&reflection) as _],
        vec![reflection],
    );
    SchemaGenerator::new(extractor, GeneratorOptions::default())
}

/// `(new \ReflectionClass($class))->getShortName()`.
fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap()
}

/// `assertNotContains($class, $document->getDefinitionClasses())`.
#[track_caller]
fn assert_no_definition_of(document: &SchemaDocument, class: &str) {
    let classes = document.get_definition_classes();
    assert!(!classes.iter().any(|(_, c)| c == class), "{classes:?}");
}

/// An array shape with the keys `field0`, `field1`, ...
fn wide_shape(fields: usize, ty: &Type) -> Type {
    let keys: Vec<String> = (0..fields).map(|i| format!("field{i}")).collect();
    let shape: Vec<_> = keys.iter().map(|key| (key.as_str(), ty, false)).collect();
    ty::array_shape(&shape)
}

/// `Type::arrayShape(array_fill(0, $count, $type))`.
fn numbered_shape(count: usize, ty: &Type) -> Type {
    let keys: Vec<String> = (0..count).map(|key| key.to_string()).collect();
    let shape: Vec<_> = keys.iter().map(|key| (key.as_str(), ty, false)).collect();
    ty::array_shape(&shape)
}

/// A shape of a type and a collection, maybe with extra values.
fn positional_shape(ty: &Type, unsealed: bool) -> Type {
    let bag = ty::collection(&ty::object(&fixture("Generic\\Bag")), Some(&Type::int()));
    let shape = [("0", ty, false), ("1", &bag, false)];
    if unsealed {
        ty::unsealed_shape(&shape, Some(&Type::int()), Some(&Type::bool()))
    } else {
        ty::array_shape(&shape)
    }
}

/// Describes `Phantom<T>`, or its `$data`, as `Envelope<T>`.
struct PhantomAsEnvelope;

impl PhantomAsEnvelope {
    fn envelope(ty: &Type) -> Option<Type> {
        let Type::Generic(generic) = ty else {
            return None;
        };
        (*generic.get_wrapped_type() == ty::object(&fixture("Generic\\Phantom"))).then(|| {
            ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&generic.get_variable_types()[0]],
            )
        })
    }
}

impl ClassSchemaResolverInterface for PhantomAsEnvelope {
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>> {
        Self::envelope(ty)
            .map(|envelope| document.describe(&envelope, config, parent))
            .transpose()
    }
}

impl DefinitionProcessorInterface for PhantomAsEnvelope {
    fn process(
        &self,
        mut definition: PhpArray,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        if let Some(envelope) = Self::envelope(ty) {
            let data = document.describe(&envelope, config, parent)?;
            let mut properties = match definition.get(&"properties".into()) {
                Some(Value::Array(properties)) => properties.clone(),
                _ => PhpArray::new(),
            };
            properties.insert("data", data.into());
            definition.insert("properties", properties.into());
        }
        Ok(definition)
    }
}

/// Keeps the last type of a property `data`.
#[derive(Default)]
struct SeenType(Mutex<Option<Type>>);

impl PropertySchemaEnricherInterface for SeenType {
    fn enrich(
        &self,
        property: PropertySchema,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<PropertySchema> {
        if property.property == "data" {
            self.0.lock().unwrap().clone_from(&property.ty);
        }
        Ok(property)
    }
}

/// Throws for a generic type, until it is told to stop.
struct FailForGenericTypes(AtomicBool);

impl DefinitionProcessorInterface for FailForGenericTypes {
    fn process(
        &self,
        definition: PhpArray,
        ty: &Type,
        _: &Configuration,
        _: &SchemaDocument,
        _: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        if self.0.load(Ordering::Relaxed) && matches!(ty, Type::Generic(_)) {
            let message = "Failure from an extension.";
            return Err(Thrown::new("RuntimeException", message, 0).into());
        }
        Ok(definition)
    }
}

#[test]
fn testGenericPropertiesHaveSeparateConcreteDefinitions() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Generic\\Inbox")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    let definitions = schema.get_definitions();
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.string"],
        at(&definitions, &["Inbox", "properties", "message"]),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.Customer"],
        at(&definitions, &["Inbox", "properties", "customer"]),
    );
    assert_same(
        php_array!["type" => "string"],
        at(&definitions, &["Envelope-of.string", "properties", "data"]),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Customer"],
        at(
            &definitions,
            &["Envelope-of.Customer", "properties", "data"],
        ),
    );
    assert_same(
        php_array!["type" => "string"],
        at(&definitions, &["Customer", "properties", "name"]),
    );
    assert_same(
        php_array!["type" => "string"],
        at(
            &definitions,
            &["Envelope-of.Customer", "properties", "status"],
        ),
    );
}

#[test]
fn testGenericRoot() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&ty::object(&fixture("Generic\\Customer"))],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.Customer"],
        schema.get_root(),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Customer"],
        at(
            schema.get_definitions(),
            &["Envelope-of.Customer", "properties", "data"],
        ),
    );
}

#[test]
fn testRawRecursiveGenericsKeepTheirOriginalDefinition() {
    let generator = create();
    for class in [
        fixture("Generic\\Node"),
        fixture("Generic\\GrowingNode"),
        fixture("Generic\\DoublingNode"),
    ] {
        let schema = generator
            .generate(&ty::object(&class), &Configuration::default(), None)
            .unwrap();
        let name = short_name(&class);
        assert_same(
            php_array!["$ref" => format!("#/$defs/{}", name)],
            schema.get_root(),
        );
        assert_same(php_array![name], keys(schema.get_definitions()));
        assert_contains(
            &format!("#/$defs/{name}"),
            &json(at(schema.get_definitions(), &[name, "properties", "next"])),
        );
    }
}

#[rstest]
#[case::property(&fixture("Generic\\InheritedEnvelope"))]
#[case::getter(&fixture("Generic\\InheritedAccessorEnvelope"))]
#[case::setter_behind_a_local_getter(&fixture("Generic\\InheritedReadEnvelope"))]
#[case::getter_behind_local_storage(&fixture("Generic\\InheritedStorageEnvelope"))]
#[case::setter_behind_a_promoted_property(&fixture("Generic\\InheritedPromotedEnvelope"))]
fn testInheritedPropertiesUseTheChildTemplateBindings(#[case] class: &str) {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(class),
                &[&Type::int(), &ty::object(&fixture("Generic\\Customer"))],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    let properties = at(schema.get_root(), &["properties"]);
    assert_same("object", at(&properties, &["data", "type"]));
    assert_same(
        php_array!["name" => php_array!["type" => "string"]],
        at(&properties, &["data", "properties"]),
    );
    assert_same(php_array!["type" => "integer"], at(&properties, &["extra"]));
}

#[test]
fn testInheritedConcreteArgumentsDoNotUseSameNamedChildTemplates() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\FixedParentEnvelope")),
                &[&Type::int()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "string"],
        at(schema.get_root(), &["properties", "data"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        at(schema.get_root(), &["properties", "extra"]),
    );
}

#[test]
fn testNestedArgumentsThroughMultipleParents() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\GrandchildEnvelope")),
                &[&ty::object(&fixture("Generic\\Customer"))],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"]]]],
        at(schema.get_root(), &["properties", "data"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        at(schema.get_root(), &["properties", "extra"]),
    );
}

#[test]
fn testTraitArgumentsUseTheClassTemplates() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\TraitEnvelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "string"]],
        at(schema.get_root(), &["properties", "data"]),
    );
}

#[test]
fn testInterfaceArgumentsUseTheClassTemplates() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\InterfaceEnvelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "string"], "readOnly" => true],
        at(schema.get_root(), &["properties", "data"]),
    );
}

#[rstest]
#[case::case_class(&fixture("Generic\\UntaggedChildEnvelope"), object())]
#[case::interface(&fixture("Generic\\UntaggedInterfaceEnvelope"), php_array!["readOnly" => true].into())]
#[case::trait_(&fixture("Generic\\UntaggedTraitEnvelope"), object())]
fn testUntaggedParentsDoNotUseDifferentlyNamedChildTemplates(
    #[case] class: &str,
    #[case] expected: Value,
) {
    let schema = create()
        .generate(
            &ty::generic(&ty::object(class), &[&Type::string()]),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same_schema(expected, at(schema.get_root(), &["properties", "data"]));
}

#[rstest]
#[case::protected_getter("protectedRead")]
#[case::private_getter("privateRead")]
#[case::protected_setter("protectedWrite")]
#[case::private_setter("privateWrite")]
fn testInheritedNonPublicAccessorsUseTheChildTemplateBindings(#[case] property: &str) {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\InheritedNonPublicAccessorEnvelope")),
                &[&Type::int()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    let properties = at(schema.get_root(), &["properties"]);
    assert_same(
        php_array!["type" => "integer"],
        at(&properties, &["localRead"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        at(&properties, &["localWrite"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        at(&properties, &[property]),
    );
}

#[test]
fn testDeepUnboundArgumentsKeepTheRawDefinition() {
    let mut argument = ty::template("T", None);
    for _ in 0..33 {
        argument = ty::list(&argument);
    }
    let generator = generator_for_property(&ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&argument],
    ));
    let schema = generator
        .generate(
            &ty::object(&fixture("Generic\\Envelope")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(php_array!["Envelope"], keys(schema.get_definitions()));
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope"],
        at(
            schema.get_definitions(),
            &["Envelope", "properties", "data"],
        ),
    );
}

#[test]
fn testDeepConcreteArgumentsUseTheRawDefinition() {
    let mut argument = Type::int();
    for _ in 0..33 {
        argument = ty::list(&argument);
    }
    let generator = create();
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::object(&fixture("Generic\\Customer")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let before = at(document.get_definitions(), &["Customer"]);
    let schema = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(php_array!["$ref" => "#/$defs/Envelope"], schema.get_root());
    assert_same_schema(
        object(),
        at(
            schema.get_definitions(),
            &["Envelope", "properties", "data"],
        ),
    );
    assert_same(before, at(document.get_definitions(), &["Customer"]));
    assert_eq!(
        types(&[
            ("Customer", &ty::object(&fixture("Generic\\Customer"))),
            ("Envelope", &ty::object(&fixture("Generic\\Envelope")))
        ]),
        document.get_definition_types()
    );
}

#[test]
fn testOrdinaryDefinitionDepthDoesNotLimitGenericProperties() {
    let level = |i: usize| format!("Acme\\Schema\\Level{i}");
    let properties = (0..70)
        .map(|i| {
            let next = if i == 69 {
                ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::int()])
            } else {
                ty::object(&level(i + 1))
            };
            (level(i), "next".to_owned(), next)
        })
        .collect();
    let config = Configuration::new(Options {
        direction: Some(Direction::Output),
        ..Options::default()
    });
    let schema = generate_with(
        &generator_for_property_map(properties),
        &ty::object(&level(0)),
        &config,
    );
    assert_eq!(71, schema.get_definitions().len());
    assert_same(
        php_array!["type" => "integer"],
        definition(&schema, &["Envelope-of.int-output", "properties", "data"]),
    );
}

#[test]
fn testInheritedCollectionMutatorsUseTheChildTemplateBindings() {
    let generator = create();
    let properties = at(
        generator
            .generate(
                &ty::generic(
                    &ty::object(&fixture("Generic\\InheritedCollectionEnvelope")),
                    &[&Type::int(), &Type::string()],
                ),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .flatten()
            .get_root(),
        &["properties"],
    );
    assert_same(php_array!["type" => "integer"], at(&properties, &["extra"]));
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "string"]],
        at(&properties, &["item"]),
    );
}

#[test]
fn testInheritedConstructorUsesTheChildTemplateBindings() {
    let php_doc = Arc::new(PhpStanExtractor::default());
    let reflection = Arc::new(ReflectionExtractor::default());
    let extractor = PropertyInfoExtractor::new(
        vec![Arc::clone(&reflection) as _],
        vec![
            Arc::new(ConstructorExtractor::new(vec![Arc::clone(&php_doc) as _])),
            php_doc,
            Arc::clone(&reflection) as _,
        ],
        vec![],
        vec![Arc::clone(&reflection) as _],
        vec![reflection],
    );
    let generator = SchemaGenerator::new(extractor, GeneratorOptions::default());
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\InheritedConstructorEnvelope")),
        &[&Type::int(), &Type::string()],
    );
    let properties = root(&generate(&generator, &subject).flatten(), &["properties"]);
    assert_same(php_array!["type" => "string"], at(&properties, &["data"]));
    assert_same(php_array!["type" => "integer"], at(properties, &["extra"]));
}

#[rstest]
#[case::root_class(&fixture("Generic\\Phantom"), "T", "string")]
#[case::child_class(&fixture("Generic\\ChildEnvelope"), "T", "string")]
#[case::contravariant_declaration(&fixture("Generic\\ContravariantTemplates"), "A", "string")]
fn testVirtualPropertiesUseTheClassTemplateBindings(
    #[case] class: &str,
    #[case] template: &str,
    #[case] expected: &str,
) {
    let generator = generator_for_property_map(vec![(
        class.to_owned(),
        "virtual".to_owned(),
        ty::template(template, Some(&Type::int())),
    )]);
    let properties = at(
        generator
            .generate(
                &ty::generic(&ty::object(class), &[&Type::string(), &Type::bool()]),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .flatten()
            .get_root(),
        &["properties"],
    );
    assert_same(
        php_array!["type" => expected],
        at(&properties, &["virtual"]),
    );
}

#[rstest]
#[case::case_union(false)]
#[case::intersection(true)]
fn testSubstitutionPreservesSameStringCompoundMembers(#[case] intersection: bool) {
    let generic = ty::generic(&ty::object(&fixture("Generic\\Bag")), &[&Type::string()]);
    let collection = ty::collection(&generic, None);
    let template = ty::template("T", Some(&ty::object(&fixture("Generic\\Bag"))));
    let (declared, keyword) = if intersection {
        (ty::intersection(&[&template, &collection]), "allOf")
    } else {
        (ty::union(&[&template, &collection]), "anyOf")
    };
    let subject = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&generic]);
    let schema = generate(&generator_for_property(&declared), &subject).flatten();
    assert_eq!(generic.to_string(), collection.to_string());
    let bag = generate(&create(), &generic).flatten().get_root();
    let list = php_array!["type" => "array", "items" => php_array!["type" => "string"]];
    assert_same_values(
        &php_array![bag, list],
        root(&schema, &["properties", "data", keyword])
            .as_array()
            .unwrap(),
    );
}

#[rstest]
#[case::shape_entry_hidden_by_mixed(ty::array_shape(&[("value", &ty::template("T", None), false), ("other", &Type::mixed(), false)]))]
#[case::extra_shape_value_hidden_by_mixed(ty::unsealed_shape(&[("other", &Type::mixed(), false)], Some(&Type::string()), Some(&ty::template("T", None))))]
#[case::extra_shape_key(ty::unsealed_shape(&[], Some(&ty::template("T", Some(&Type::array_key()))), Some(&Type::int())))]
#[case::object_shape_entry_hidden_by_mixed(ty::object_shape(&[("value", &ty::template("T", None), false), ("other", &Type::mixed(), false)]))]
fn testUnboundShapeArgumentsKeepTheRawDefinition(#[case] argument: Type) {
    let generator = generator_for_property(&ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&argument],
    ));
    let schema = generator
        .generate(
            &ty::object(&fixture("Generic\\Envelope")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(php_array!["Envelope"], keys(schema.get_definitions()));
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope"],
        at(
            schema.get_definitions(),
            &["Envelope", "properties", "data"],
        ),
    );
}

#[test]
fn testSameNameInheritedTemplatesUseTheChildTemplateBindings() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\ChildEnvelope")),
                &[&Type::int()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "integer"],
        at(schema.get_root(), &["properties", "data"]),
    );
    assert_same(
        php_array!["type" => "string"],
        at(schema.get_root(), &["properties", "status"]),
    );
}

#[test]
fn testRepeatedSpecializationsAndRawTypesInOneDocument() {
    let generator = create();
    let document = SchemaDocument::new();
    let first = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let again = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(first.get_root(), again.get_root());
    assert_eq!(1, document.get_definitions().len());
    for subject in [
        ty::object(&fixture("Generic\\Envelope")),
        ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[]),
        ty::generic(
            &ty::object(&fixture("Generic\\Envelope")),
            &[&Type::mixed()],
        ),
    ] {
        generator
            .generate(&subject, &Configuration::default(), Some(&document))
            .unwrap();
    }
    assert_same(
        php_array!["Envelope-of.string", "Envelope", "Envelope-of.mixed"],
        keys(document.get_definitions()),
    );
    assert_same_schema(
        object(),
        at(
            document.get_definitions(),
            &["Envelope", "properties", "data"],
        ),
    );
    assert_same_schema(
        object(),
        at(
            document.get_definitions(),
            &["Envelope-of.mixed", "properties", "data"],
        ),
    );
    let classes: Vec<_> = document
        .get_definition_classes()
        .into_iter()
        .map(|(_, class)| class)
        .collect();
    assert_eq!(vec![fixture("Generic\\Envelope"); 3], classes);
}

#[rstest]
#[case::lists_26(26, ty::list(&ty::object(&fixture("Generic\\Customer"))))]
#[case::lists_128(128, ty::list(&ty::object(&fixture("Generic\\Customer"))))]
#[case::nullable_strings_43(43, ty::nullable(&Type::string()))]
fn testWideShapeArgumentsRemainSupported(#[case] fields: usize, #[case] value: Type) {
    let generator = create();
    let argument = wide_shape(fields, &value);
    let subject = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]);
    let data = root(
        &generate(&generator, &subject).flatten(),
        &["properties", "data"],
    );
    let expected = generate(&generator, &value).flatten().get_root();
    let properties = at(data.clone(), &["properties"]);

    assert_eq!(fields, properties.as_array().unwrap().len());
    assert_same(keys(properties.clone()), at(data, &["required"]));
    for property in properties.as_array().unwrap().values() {
        assert_same_schema(expected.clone(), property.clone());
    }
}

#[test]
fn testWideSubstitutedPropertiesRemainSupported() {
    let generator = generator_for_property(&wide_shape(26, &ty::template("T", None)));
    let argument = ty::list(&ty::object(&fixture("Generic\\Customer")));
    let subject = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]);
    let properties = root(
        &generate(&generator, &subject).flatten(),
        &["properties", "data", "properties"],
    );

    assert_eq!(26, properties.as_array().unwrap().len());
    assert_same(
        php_array!["type" => "string"],
        at(properties, &["field25", "items", "properties", "name"]),
    );
}

#[test]
fn testArgumentsAtTheNestingLimitRemainSupported() {
    let mut argument = Type::string();
    for _ in 0..63 {
        argument = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]);
    }
    let schema = create()
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_eq!(64, schema.get_definitions().len());
    assert_same(
        php_array!["type" => "string"],
        at(
            schema.get_definitions(),
            &["Envelope-of.string", "properties", "data"],
        ),
    );
}

#[test]
fn testArgumentDepthIsNotSummedAcrossTemplateParameters() {
    let mut argument = Type::string();
    for _ in 0..39 {
        argument = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]);
    }
    let schema = generate(
        &create(),
        &ty::generic(
            &ty::object(&fixture("Generic\\Pair")),
            &[&argument, &argument],
        ),
    );
    let reference = root(&schema, &["$ref"])
        .to_php_string()
        .unwrap()
        .to_string();
    let name = reference.strip_prefix("#/$defs/").unwrap();
    assert_eq!(40, schema.get_definitions().len());
    assert_same(
        definition(&schema, &[name, "properties", "first"]),
        definition(&schema, &[name, "properties", "second"]),
    );
}

#[test]
fn testArgumentSizeCountsSharedOccurrencesAcrossAllArguments() {
    let argument = numbered_shape(511, &Type::int());
    let pair = ty::object(&fixture("Generic\\Pair"));
    let generator = create();
    let document = SchemaDocument::new();
    let schema = generate_in(
        &generator,
        &ty::generic(&pair, &[&argument, &argument]),
        &document,
    );
    let properties = root(&schema.flatten(), &["properties"]);
    assert_same_schema(at(&properties, &["first"]), at(&properties, &["second"]));
    assert_same(511, at(&properties, &["first", "minItems"]));
    assert_same(511, at(&properties, &["first", "maxItems"]));
    assert_same(
        php_array!["type" => "integer"],
        at(properties, &["first", "items"]),
    );
    let before = document.get_definitions();
    let types = document.get_definition_types();
    let subject = ty::generic(&pair, &[&argument, &argument, &Type::int()]);
    let fallback = generate_in(&generator, &subject, &document);

    assert_same(php_array!["$ref" => "#/$defs/Pair"], fallback.get_root());
    assert_same_schema(
        object(),
        definition(&fallback, &["Pair", "properties", "first"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        definition(&fallback, &["Pair", "properties", "second"]),
    );
    let mut definitions = document.get_definitions();
    definitions.remove(&"Pair".into());
    assert_same(before, definitions);
    let mut definition_types = document.get_definition_types();
    definition_types.retain(|(name, _)| name != "Pair");
    assert_eq!(types, definition_types);
    assert_eq!(pair, type_of(&document, "Pair"));
}

#[rstest]
#[case::shape_key(ty::array_shape(&[("item", &Type::string(), false)]), ty::array_shape(&[("other", &Type::string(), false)]))]
#[case::shape_value(ty::array_shape(&[("item", &Type::string(), false)]), ty::array_shape(&[("item", &Type::int(), false)]))]
#[case::optionality(ty::array_shape(&[("item", &Type::string(), false)]), ty::array_shape(&[("item", &Type::string(), true)]))]
#[case::sealing(ty::array_shape(&[("item", &Type::string(), false)]), ty::unsealed_shape(&[("item", &Type::string(), false)], Some(&Type::string()), Some(&Type::mixed())))]
#[case::extra_value(ty::unsealed_shape(&[("item", &Type::string(), false)], Some(&Type::string()), Some(&Type::int())), ty::unsealed_shape(&[("item", &Type::string(), false)], Some(&Type::string()), Some(&Type::string())))]
#[case::extra_key(ty::unsealed_shape(&[("item", &Type::string(), false)], Some(&Type::int()), Some(&Type::string())), ty::unsealed_shape(&[("item", &Type::string(), false)], Some(&Type::string()), Some(&Type::string())))]
#[case::list_flag(ty::list(&Type::string()), ty::array(&Type::string(), &Type::int()))]
#[case::shape_kind(ty::array_shape(&[("item", &Type::string(), false)]), ty::object_shape(&[("item", &Type::string(), false)]))]
fn testStructuredArgumentsKeepSeparateDefinitions(#[case] first: Type, #[case] second: Type) {
    let generator = create();
    let document = SchemaDocument::new();
    let first_schema = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&first]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let second_schema = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&second]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert!(!first_schema.get_root().identical(&second_schema.get_root()));
    assert_eq!(2, document.get_definitions().len());
    assert_same_schema(
        generator
            .generate(&first, &Configuration::default(), None)
            .unwrap()
            .get_root(),
        at(first_schema.flatten().get_root(), &["properties", "data"]),
    );
    assert_same_schema(
        generator
            .generate(&second, &Configuration::default(), None)
            .unwrap()
            .get_root(),
        at(second_schema.flatten().get_root(), &["properties", "data"]),
    );
}

#[test]
fn testUnboundTemplateArgumentsKeepTheRawTypeForObjectHooks() {
    let policy = Arc::new(RecordingDefinitionPolicy::default());
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let processor = Arc::new(RecordingDefinitionProcessor::default());
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::clone(&policy) as _),
        class_schema_resolvers: vec![Arc::clone(&resolver) as _],
        definition_processors: vec![Arc::clone(&processor) as _],
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    let raw = ty::object(&fixture("Generic\\Envelope"));
    let first = generator
        .generate(
            &ty::generic(&raw, &[&ty::template("CallerT", Some(&Type::string()))]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let second = generator
        .generate(&raw, &Configuration::default(), Some(&document))
        .unwrap();
    assert_same(php_array!["$ref" => "#/$defs/Envelope"], first.get_root());
    assert_same(first.get_root(), second.get_root());
    assert_eq!(1, document.get_definitions().len());
    assert_eq!(
        vec![(raw.clone(), None), (raw.clone(), None)],
        policy.calls()
    );
    assert_eq!(
        vec![(raw.clone(), None), (raw.clone(), None)],
        resolver.calls()
    );
    assert_eq!(vec![(raw, None)], processor.calls());
}

#[rstest]
#[case::missing_bound_argument(&fixture("Generic\\Pair"), vec![Type::string()], php_array!["first" => php_array!["type" => "string"], "second" => php_array!["type" => "integer"]])]
#[case::extra_argument(&fixture("Generic\\Pair"), vec![Type::bool(), Type::string(), Type::float()], php_array!["first" => php_array!["type" => "boolean"], "second" => php_array!["type" => "string"]])]
#[case::reversed_arguments(&fixture("Generic\\Pair"), vec![Type::int(), Type::string()], php_array!["first" => php_array!["type" => "integer"], "second" => php_array!["type" => "string"]])]
#[case::source_order_and_repeated_vendor_alias(&fixture("Generic\\MixedTemplates"), vec![Type::string(), Type::int(), Type::bool()], php_array!["first" => php_array!["type" => "string"], "second" => php_array!["type" => "integer"], "third" => php_array!["type" => "boolean"]])]
#[case::repeated_alias_with_an_extra_argument(&fixture("Generic\\MixedTemplates"), vec![Type::string(), Type::int(), Type::bool(), Type::float()], php_array!["first" => php_array!["type" => "string"], "second" => php_array!["type" => "integer"], "third" => php_array!["type" => "boolean"]])]
#[case::contravariant_slot(&fixture("Generic\\ContravariantTemplates"), vec![Type::int(), Type::string()], php_array!["second" => php_array!["type" => "string"]])]
#[case::accessor_phpdoc(&fixture("Generic\\AccessorEnvelope"), vec![Type::string()], php_array!["data" => php_array!["type" => "string", "readOnly" => true]])]
#[case::mutator_phpdoc(&fixture("Generic\\MutatorEnvelope"), vec![Type::string()], php_array!["data" => php_array!["type" => "string", "writeOnly" => true]])]
#[case::promoted_phpdoc(&fixture("Generic\\PromotedEnvelope"), vec![Type::int()], php_array!["data" => php_array!["type" => "integer"]])]
fn testTemplateDeclarationPositions(
    #[case] class: &str,
    #[case] arguments: Vec<Type>,
    #[case] expected: PhpArray,
) {
    let schema = create()
        .generate(
            &ty::generic(&ty::object(class), &arguments.iter().collect::<Vec<_>>()),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(expected, at(schema.get_root(), &["properties"]));
}

#[test]
fn testCovariantSlotsFollowExtractionCapability() {
    let subject = PhpStanExtractor::default()
        .get_type(
            &fixture("Generic\\CovariantTemplates"),
            "first",
            &Context::default(),
        )
        .unwrap();
    let generator = create();
    let properties = at(
        generator
            .generate(
                &ty::generic(
                    &ty::object(&fixture("Generic\\CovariantTemplates")),
                    &[&Type::int(), &Type::string()],
                ),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .flatten()
            .get_root(),
        &["properties"],
    );
    assert_same(php_array!["type" => "string"], at(&properties, &["second"]));
    assert!(matches!(subject, Some(Type::Template(_))));
    assert_same(php_array!["type" => "integer"], at(properties, &["first"]));
}

#[test]
fn testNestedBindingsAreLocalToEachDefinition() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\NestedEnvelope")),
                &[&ty::object(&fixture("Generic\\Customer"))],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    let definitions = schema.get_definitions();
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.Customer"],
        at(
            &definitions,
            &["NestedEnvelope-of.Customer", "properties", "inner"],
        ),
    );
    assert_same_schema(
        object(),
        at(&definitions, &["Envelope", "properties", "data"]),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Customer"],
        at(
            &definitions,
            &["Envelope-of.Customer", "properties", "data"],
        ),
    );
    let nested = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&ty::generic(
                    &ty::object(&fixture("Generic\\Envelope")),
                    &[&ty::object(&fixture("Generic\\Customer"))],
                )],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "string"],
        at(
            nested.get_root(),
            &[
                "properties",
                "data",
                "properties",
                "data",
                "properties",
                "name",
            ],
        ),
    );
}

#[test]
fn testNestedGenericArgumentsHaveReadableNamesAndReusableDefinitions() {
    let generator = create();
    let document = SchemaDocument::new();
    let customer = ty::object(&fixture("Generic\\Customer"));
    let envelope = ty::object(&fixture("Generic\\Envelope"));
    let pair = ty::object(&fixture("Generic\\Pair"));
    let cases = [
        (
            ty::generic(&envelope, &[&customer]),
            "Envelope_Customer",
            php_array!["$ref" => "#/$defs/Envelope-of.Customer"],
        ),
        (
            ty::list(&customer),
            "list_Customer",
            php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Customer"]],
        ),
        (
            ty::generic(&pair, &[&customer, &Type::int(), &Type::float()]),
            "Pair_Customer_int_float",
            php_array!["$ref" => "#/$defs/Pair-of.Customer.int.float"],
        ),
    ];
    for (argument, label, data) in cases {
        let subject = ty::generic(&envelope, &[&argument]);
        let name = format!("Envelope-of.{label}");
        let schema = generate_in(&generator, &subject, &document);
        assert_same(
            php_array!["$ref" => format!("#/$defs/{name}")],
            schema.get_root(),
        );
        assert_same(data, definition(&schema, &[&name, "properties", "data"]));
        assert_eq!(subject, type_of(&document, &name));
        assert_same(
            schema.get_root(),
            generate_in(&generator, &subject, &document).get_root(),
        );
    }
    assert_eq!(6, document.get_definitions().len());
}

#[test]
fn testTypeAwareHooksSeePhantomArguments() {
    let policy = Arc::new(RecordingDefinitionPolicy::default());
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let processor = Arc::new(RecordingDefinitionProcessor::default());
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::clone(&policy) as _),
        class_schema_resolvers: vec![Arc::clone(&resolver) as _],
        definition_processors: vec![Arc::clone(&processor) as _],
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    for argument in [Type::string(), Type::int()] {
        let subject = ty::generic(&ty::object(&fixture("Generic\\Phantom")), &[&argument]);
        generator
            .generate(&subject, &Configuration::default(), Some(&document))
            .unwrap();
        generator
            .generate(&subject, &Configuration::default(), Some(&document))
            .unwrap();
    }
    assert_eq!(
        ty::generic(
            &ty::object(&fixture("Generic\\Phantom")),
            &[&Type::string()]
        ),
        processor.calls()[0].0
    );
    assert_eq!(
        ty::generic(&ty::object(&fixture("Generic\\Phantom")), &[&Type::int()]),
        processor.calls()[1].0
    );
    assert_eq!(processor.calls()[1].0, policy.calls()[2].0);
    assert_eq!(processor.calls()[1].0, resolver.calls()[2].0);
    assert_eq!(2, processor.calls().len());
}

#[test]
fn testResolverCanDescribeAGenericArgument() {
    let generator = create_with(GeneratorOptions {
        class_schema_resolvers: vec![Arc::new(PhantomAsEnvelope)],
        ..GeneratorOptions::default()
    });
    let schema = generate(
        &generator,
        &ty::generic(
            &ty::object(&fixture("Generic\\Phantom")),
            &[&Type::string()],
        ),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.string"],
        schema.get_root(),
    );
    assert_same(
        php_array!["type" => "string"],
        definition(&schema, &["Envelope-of.string", "properties", "data"]),
    );
}

#[test]
fn testProcessorCanDescribeGenericTypes() {
    let generator = create_with(GeneratorOptions {
        definition_processors: vec![Arc::new(PhantomAsEnvelope)],
        ..GeneratorOptions::default()
    });
    let schema = generate(
        &generator,
        &ty::generic(&ty::object(&fixture("Generic\\Phantom")), &[&Type::int()]),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.int"],
        definition(&schema, &["Phantom-of.int", "properties", "data"]),
    );
    assert_same(
        php_array!["type" => "integer"],
        definition(&schema, &["Envelope-of.int", "properties", "data"]),
    );
}

#[test]
fn testCustomPolicyCollisionRollsBack() {
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::new(ConstantNameDefinitionPolicy::new("Same"))),
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let before = document.get_definitions();
    let error = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::int()]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap_err();
    assert_error(&error, "LogicException", "different type or configuration");
    assert_same_schema(before, document.get_definitions());
}

#[test]
fn testEnrichersReceiveConcreteTypesEvenWithAProvider() {
    let enricher = Arc::new(SeenType::default());
    let envelope = fixture("Generic\\Envelope");
    let custom = php_array!["type" => "string", "format" => "custom"];
    let generator = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
            &envelope,
            "data",
            custom.clone(),
        ))],
        property_schema_enrichers: vec![Arc::clone(&enricher) as _],
        ..GeneratorOptions::default()
    });
    let schema = generate(
        &generator,
        &ty::generic(&ty::object(&envelope), &[&Type::int()]),
    );
    assert_eq!(Some(Type::int()), *enricher.0.lock().unwrap());
    assert_same(
        custom,
        definition(&schema, &["Envelope-of.int", "properties", "data"]),
    );
    generate(&generator, &ty::object(&envelope));
    assert!(matches!(
        *enricher.0.lock().unwrap(),
        Some(Type::Template(_))
    ));
}

#[test]
fn testValidatorConstraintsUseSubstitutedPropertyTypes() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\ConstrainedEnvelope")),
                &[&Type::string()],
            ),
            &Configuration::new(Options {
                groups: strings(&["public"]),
                attributes: Some(php_array!["data"]),
                direction: Some(Direction::Input),
                ..Options::default()
            }),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        1,
        at(schema.get_root(), &["properties", "value", "minLength"]),
    );
}

#[rstest]
#[case(Dialect::json_schema_202012())]
#[case(Dialect::open_api_31())]
#[case(Dialect::open_api_30())]
fn testGenericRecursionInEachDialect(#[case] dialect: Dialect) {
    let schema = create()
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Node")), &[&Type::string()]),
            &Configuration::new(Options {
                dialect: dialect.clone(),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_eq!(1, schema.get_definitions().len());
    assert_same(
        php_array!["$ref" => format!("{}Node-of.string", dialect.ref_path)],
        schema.get_root(),
    );
    assert_contains(
        &format!("{}Node-of.string", dialect.ref_path),
        &json(schema.flatten().json_serialize()),
    );
    assert_same(
        php_array!["type" => "string"],
        at(
            schema.get_definitions(),
            &["Node-of.string", "properties", "data"],
        ),
    );
}

#[test]
fn testFiniteArgumentTransitionsAndMutualRecursion() {
    let generator = create();
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\FixedNode")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["FixedNode-of.string", "FixedNode-of.int"],
        keys(schema.get_definitions()),
    );
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\MutualNode")),
                &[&Type::int()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["MutualNode-of.int", "OtherNode-of.int"],
        keys(schema.get_definitions()),
    );
}

#[rstest]
#[case(&fixture("Generic\\GrowingNode"))]
#[case(&fixture("Generic\\DoublingNode"))]
fn testExpandingRecursionUsesTheRawDefinition(#[case] class: &str) {
    let generator = create();
    let document = SchemaDocument::new();
    let raw = generator
        .generate(&ty::object(class), &Configuration::default(), None)
        .unwrap();
    let schema = generator
        .generate(
            &ty::generic(&ty::object(class), &[&Type::string()]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let name = short_name(class);
    let definitions = schema.get_definitions();
    assert_same(
        php_array!["$ref" => format!("#/$defs/{}-of.string", name)],
        schema.get_root(),
    );
    assert!(has_key(&definitions, name));
    assert_same(
        at(raw.get_definitions(), &[name]),
        at(&definitions, &[name]),
    );
    assert_contains(
        &format!("#/$defs/{name}"),
        &json(at(&definitions, &[name, "properties", "next"])),
    );
    assert_eq!(ty::object(class), type_of(&document, name));
    assert_same(
        php_array!["type" => "string"],
        at(
            generator
                .generate(
                    &ty::generic(
                        &ty::object(&fixture("Generic\\Envelope")),
                        &[&Type::string()],
                    ),
                    &Configuration::default(),
                    Some(&document),
                )
                .unwrap()
                .get_definitions(),
            &["Envelope-of.string", "properties", "data"],
        ),
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testParameterDescriptionsAndGenericTypesWorkInEitherOrder(#[case] parameters_first: bool) {
    let generator = create();
    let tool = fixture("Generic\\GenericTool");
    let subject = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::int()]);
    if !parameters_first {
        generate(&generator, &subject);
    }
    let schema = generate_for_method(&generator, &tool, "__invoke");
    if parameters_first {
        generate(&generator, &subject);
    }
    let property = root(&schema, &["properties", "input"]);
    assert_same(
        "#/$defs/Envelope-of.string",
        at(property.clone(), &["$ref"]),
    );
    assert_same("The input envelope.", at(property, &["description"]));
    assert_same(
        php_array!["type" => "string"],
        definition(&schema, &["Envelope-of.string", "properties", "data"]),
    );
}

#[test]
fn testIterableClassesKeepCollectionDispatch() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Generic\\Collections")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    let properties = at(schema.get_definitions(), &["Collections", "properties"]);
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "string"]],
        at(&properties, &["bag"]),
    );
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "integer"]],
        at(&properties, &["arrayAccess"]),
    );
    assert_same(
        php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Envelope-of.string"]],
        at(&properties, &["envelopes"]),
    );
    assert_same(
        php_array!["Collections", "Envelope-of.string"],
        keys(schema.get_definitions()),
    );
    let explicit = create()
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Bag")), &[&Type::string()]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["$ref" => "#/$defs/Bag-of.string"],
        explicit.get_root(),
    );
}

#[test]
fn testReflectionOnlyAndUnavailableClasses() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions::default(),
    );
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        object(),
        at(
            schema.get_definitions(),
            &["Envelope-of.string", "properties", "data"],
        ),
    );
    let schema = generator
        .generate(
            &ty::generic(&ty::object("UnavailableGenericClass"), &[&Type::int()]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["type" => "object"],
        at(
            schema.get_definitions(),
            &["UnavailableGenericClass-of.int"],
        ),
    );
}

#[rstest]
#[case::union_distribution(ty::union(&[&ty::object(&fixture("Generic\\Customer")), &ty::object(&fixture("Generic\\Envelope"))]))]
#[case::nullable_object(ty::nullable(&ty::object(&fixture("Generic\\Customer"))))]
#[case::scalar(Type::int())]
fn testUnsupportedConstructionRollsBack(#[case] argument: Type) {
    let subject = ty::intersection(&[
        &ty::template("T", Some(&ty::object(&fixture("Generic\\Customer")))),
        &ty::object("Stringable"),
    ]);
    let generator = generator_for_property(&subject);
    let document = SchemaDocument::new();
    let error = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap_err();
    assert_error(
        &error,
        "InvalidArgumentException",
        &format!("{}::$data", fixture("Generic\\Envelope")),
    );
    let Error::InvalidArgument {
        previous: Some(previous),
        ..
    } = &error
    else {
        panic!("no previous exception");
    };
    assert_eq!(
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException",
        previous.class()
    );
    assert_same(PhpArray::new(), document.get_definitions());
}

#[test]
fn testConcreteExtractorTypesAreRespected() {
    let document = SchemaDocument::new();
    let generator = generator_for_property_of(&Type::string(), &fixture("Generic\\ChildEnvelope"));
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\ChildEnvelope")),
                &[&Type::int()],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(
        php_array!["type" => "string"],
        at(
            schema.get_definitions(),
            &["ChildEnvelope-of.int", "properties", "data"],
        ),
    );
}

#[test]
fn testLargeFinitePropertiesDoNotAcquireExpansionBudgets() {
    let keys: Vec<String> = (0..1025).map(|key| key.to_string()).collect();
    let (string, template) = (Type::string(), ty::template("T", None));
    let mut shape: Vec<_> = keys
        .iter()
        .map(|key| (key.as_str(), &string, false))
        .collect();
    shape.push(("template", &template, false));
    let generator = generator_for_property(&ty::array_shape(&shape));
    let envelope = ty::object(&fixture("Generic\\Envelope"));
    let path = ["properties", "data", "properties"];
    let raw = root(&generate(&generator, &envelope).flatten(), &path);
    let specialized = generate(&generator, &ty::generic(&envelope, &[&Type::int()])).flatten();
    let specialized = root(&specialized, &path);

    assert_eq!(1026, specialized.as_array().unwrap().len());
    assert_same_schema(object(), at(raw, &["template"]));
    assert_same(
        php_array!["type" => "integer"],
        at(specialized, &["template"]),
    );
}

#[test]
fn testNamingChoicesSurviveRollbackAndFailedDefinitionsCanBeRetried() {
    let processor = Arc::new(FailForGenericTypes(AtomicBool::new(true)));
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::new(ShortNameDefinitionPolicy::new())),
        definition_processors: vec![Arc::clone(&processor) as _],
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    generate_in(&generator, &ty::object("Foo"), &document);
    let phantom = ty::object(&fixture("Generic\\Phantom"));
    let first = ty::generic(&phantom, &[&ty::object("A\\Foo")]);
    let second = ty::generic(&phantom, &[&ty::object("A"), &ty::object("Foo")]);
    let error = try_in(&generator, &first, &document).unwrap_err();
    assert_eq!("Failure from an extension.", error.message());
    assert_same(php_array!["Foo"], keys(document.get_definitions()));
    processor.0.store(false, Ordering::Relaxed);
    let reference = |ty: &Type, document: &SchemaDocument| {
        let schema = generate_in(&generator, ty, document);
        root(&schema, &["$ref"])
            .to_php_string()
            .unwrap()
            .to_string()
    };
    let suffix = reference(&second, &document);
    let digest = suffix.strip_prefix("#/$defs/Phantom-of.A.Foo.").unwrap();
    assert_eq!(16, digest.len());
    assert!(digest.chars().all(|c| matches!(c, 'a'..='f' | '0'..='9')));
    assert_eq!("#/$defs/Phantom-of.A.Foo", reference(&first, &document));
    assert!(has_key(document.get_definitions(), "Phantom-of.A.Foo"));
    assert_eq!(suffix, reference(&second, &document));
    let fresh = SchemaDocument::new();
    generate_in(&generator, &ty::object("Foo"), &fresh);
    assert_eq!("#/$defs/Phantom-of.A.Foo", reference(&second, &fresh));
}

#[test]
fn testDiscriminatorSelfBranchKeepsArguments() {
    let schema = create()
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\DiscriminatedEnvelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["type" => "string"],
        at(
            schema.get_definitions(),
            &["DiscriminatedEnvelope-of.string", "properties", "data"],
        ),
    );
    assert!(has_key(schema.get_definitions(), "DiscriminatorChild"));
    assert!(!has_key(
        schema.get_definitions(),
        "DiscriminatorChild-of.string"
    ));
}

#[rstest]
#[case(false)]
#[case(true)]
fn testInlineAndExcludedArgumentsDoNotClaimOrdinaryNames(#[case] dto_first: bool) {
    for config in [
        Configuration::default(),
        Configuration::new(Options {
            attributes: Some(php_array!["status"]),
            ..Options::default()
        }),
    ] {
        let generator = create();
        let document = SchemaDocument::new();
        if dto_first {
            generator
                .generate(
                    &ty::object(&fixture("Generic\\Dto\\Status")),
                    &Configuration::default(),
                    Some(&document),
                )
                .unwrap();
        }
        let schema = generator
            .generate(
                &ty::generic(
                    &ty::object(&fixture("Generic\\Envelope")),
                    &[&ty::enum_of(&fixture("Generic\\Enum\\Status"))],
                ),
                &config,
                Some(&document),
            )
            .unwrap();
        if !dto_first {
            generator
                .generate(
                    &ty::object(&fixture("Generic\\Dto\\Status")),
                    &Configuration::default(),
                    Some(&document),
                )
                .unwrap();
        }
        assert_eq!(
            fixture("Generic\\Dto\\Status"),
            class_of(&document, "Status")
        );
        assert_no_definition_of(&document, &fixture("Generic\\Enum\\Status"));
        assert_eq!(1, schema.get_definitions().len());
    }
}

#[test]
fn testUnrepresentableSubstitutionsAreFilteredAfterBinding() {
    let generator = create();
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::builtin(TypeIdentifier::Callable)],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["status" => php_array!["type" => "string"]],
        at(
            schema.get_definitions(),
            &["Envelope-of.callable", "properties"],
        ),
    );
    let generator =
        generator_for_property(&ty::union(&[&ty::template("T", None), &Type::string()]));
    let schema = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::builtin(TypeIdentifier::Callable)],
            ),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same(
        php_array!["type" => "string"],
        at(schema.get_root(), &["properties", "data"]),
    );
}

#[rstest]
#[case::date("DateTimeImmutable", "Generic\\Dto\\DateTimeImmutable", "date-time")]
#[case::uid("Symfony\\Component\\Uid\\Uuid", "Generic\\Dto\\Uuid", "uuid")]
#[case::custom_resolver(&fixture("Generic\\Inline\\Status"), "Generic\\Dto\\Status", "iri-reference")]
fn testOtherInlineArgumentsDoNotClaimOrdinaryNames(
    #[case] inline_class: &str,
    #[case] ordinary_class: &str,
    #[case] format: &str,
    #[values(false, true)] ordinary_first: bool,
) {
    let mut options = GeneratorOptions::default();
    if format == "iri-reference" {
        options.class_schema_resolvers =
            vec![Arc::new(IriReferenceClassSchemaResolver::new(inline_class))];
    }
    let generator = create_with(options);
    let document = SchemaDocument::new();
    let ordinary_class = fixture(ordinary_class);
    if ordinary_first {
        generate_in(&generator, &ty::object(&ordinary_class), &document);
    }
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object(inline_class)],
    );
    let schema = generate_in(&generator, &subject, &document);
    if !ordinary_first {
        generate_in(&generator, &ty::object(&ordinary_class), &document);
    }
    assert_eq!(
        ordinary_class,
        class_of(&document, short_name(&ordinary_class))
    );
    assert_no_definition_of(&document, inline_class);
    let definitions = schema.get_definitions();
    assert_eq!(1, definitions.len());
    let described = definitions.values().next().unwrap().clone();
    assert_same(
        php_array!["type" => "string", "format" => format],
        at(described, &["properties", "data"]),
    );
}

#[rstest]
#[case::bound_fallback(ty::template("U", Some(&Type::int())), Type::string(), Type::int())]
#[case::bound_referencing_another_local_template(ty::template("U", Some(&ty::template("T", None))), Type::string(), Type::string())]
#[case::case_list(ty::list(&ty::template("T", None)), Type::string(), ty::list(&Type::string()))]
#[case::map(ty::dict(&ty::template("T", None)), Type::int(), ty::dict(&Type::int()))]
#[case::generic(ty::generic(&ty::object(&fixture("Generic\\PromotedEnvelope")), &[&ty::template("T", None)]), Type::string(), ty::generic(&ty::object(&fixture("Generic\\PromotedEnvelope")), &[&Type::string()]))]
#[case::collection_wrapper(ty::collection(&ty::object(&fixture("Generic\\Bag")), Some(&ty::template("T", None))), Type::string(), ty::collection(&ty::object(&fixture("Generic\\Bag")), Some(&Type::string())))]
#[case::union_duplicate(ty::union(&[&ty::template("T", None), &Type::string()]), Type::string(), Type::string())]
#[case::union_mixed(ty::union(&[&ty::template("T", None), &Type::string()]), Type::mixed(), Type::mixed())]
#[case::union_never(ty::union(&[&ty::template("T", None), &Type::string()]), Type::never(), Type::string())]
#[case::flatten_union(ty::union(&[&ty::template("T", None), &Type::bool()]), ty::union(&[&Type::string(), &Type::int()]), ty::union(&[&Type::string(), &Type::int(), &Type::bool()]))]
#[case::true_and_false(ty::union(&[&ty::template("T", None), &Type::builtin(TypeIdentifier::False)]), Type::builtin(TypeIdentifier::True), Type::bool())]
#[case::bool_absorbs_literal(ty::union(&[&ty::template("T", None), &Type::bool()]), Type::builtin(TypeIdentifier::True), Type::bool())]
#[case::object_absorbs_class(ty::union(&[&ty::template("T", None), &ty::object(&fixture("Generic\\Customer"))]), Type::object(), Type::object())]
#[case::nullable_nullable(ty::nullable(&ty::template("T", None)), ty::nullable(&Type::string()), ty::nullable(&Type::string()))]
#[case::nullable_null(ty::nullable(&ty::template("T", None)), Type::null(), Type::null())]
#[case::nullable_mixed(ty::nullable(&ty::template("T", None)), Type::mixed(), Type::mixed())]
#[case::nullable_never(ty::nullable(&ty::template("T", None)), Type::never(), Type::null())]
#[case::sealed_shape(ty::array_shape(&[("value", &ty::template("T", None), false), ("optional", &ty::list(&ty::template("T", None)), true)]), Type::string(), ty::array_shape(&[("value", &Type::string(), false), ("optional", &ty::list(&Type::string()), true)]))]
#[case::unsealed_shape(ty::unsealed_shape(&[("value", &ty::template("T", None), false)], Some(&Type::string()), Some(&ty::template("T", None))), Type::int(), ty::unsealed_shape(&[("value", &Type::int(), false)], Some(&Type::string()), Some(&Type::int())))]
#[case::extra_shape_key(ty::unsealed_shape(&[], Some(&ty::template("T", Some(&Type::array_key()))), Some(&Type::int())), Type::string(), ty::unsealed_shape(&[], Some(&Type::string()), Some(&Type::int())))]
#[case::positional_shape_sealed(positional_shape(&ty::template("T", None), false), Type::object(), positional_shape(&Type::object(), false))]
#[case::positional_shape_with_extra_values(positional_shape(&ty::template("T", None), true), Type::object(), positional_shape(&Type::object(), true))]
#[case::object_intersection(ty::intersection(&[&ty::template("T", Some(&ty::object(&fixture("Generic\\Customer")))), &ty::object("Stringable")]), ty::object(&fixture("Generic\\PromotedEnvelope")), ty::intersection(&[&ty::object(&fixture("Generic\\PromotedEnvelope")), &ty::object("Stringable")]))]
#[case::intersection_duplicate(ty::intersection(&[&ty::template("T", Some(&ty::object(&fixture("Generic\\Customer")))), &ty::object("Stringable")]), ty::object("Stringable"), ty::object("Stringable"))]
#[case::flatten_intersection(ty::intersection(&[&ty::template("T", Some(&ty::object(&fixture("Generic\\Customer")))), &ty::object("Stringable")]), ty::intersection(&[&ty::object(&fixture("Generic\\PromotedEnvelope")), &ty::object("Countable")]), ty::intersection(&[&ty::object(&fixture("Generic\\PromotedEnvelope")), &ty::object("Countable"), &ty::object("Stringable")]))]
#[case::object_shape(ty::object_shape(&[("value", &ty::template("T", None), false), ("maybe", &ty::template("T", None), true)]), Type::string(), ty::object_shape(&[("value", &Type::string(), false), ("maybe", &Type::string(), true)]))]
fn testPropertySubstitutionMatchesTheConcreteType(
    #[case] declared: Type,
    #[case] argument: Type,
    #[case] expected: Type,
) {
    let schema = generator_for_property(&declared)
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    let expected_schema = create()
        .generate(&expected, &Configuration::default(), None)
        .unwrap()
        .flatten();
    assert_same_schema(
        expected_schema.get_root(),
        at(schema.get_root(), &["properties", "data"]),
    );
}
