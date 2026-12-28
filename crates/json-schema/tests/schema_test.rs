//! `Schema`.
//!
//! Upstream: symfony/json-schema Tests/SchemaTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_json_schema::{Dialect, NullSyntax, Schema};
use rstest::rstest;

use crate::support::{assert_same, at, json, json_with, keys};

/// `array_fill_keys($keys, $value)`.
fn fill_keys(names: &PhpArray, value: &PhpArray) -> PhpArray {
    names
        .values()
        .map(|name| (Key::from_value(name).unwrap(), Value::from(value.clone())))
        .collect()
}

#[test]
fn testJsonSchema202012PlacesDefinitionsUnderDefs() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Foo"],
        php_array!["Foo" => php_array!["type" => "object"]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["$schema" => "https://json-schema.org/draft/2020-12/schema", "$ref" => "#/$defs/Foo", "$defs" => php_array!["Foo" => php_array!["type" => "object"]]],
        schema.to_array(),
    );
}

#[test]
fn testOpenApiPlacesDefinitionsUnderComponentsSchemas() {
    let schema = Schema::new(
        php_array!["$ref" => "#/components/schemas/Foo"],
        php_array!["Foo" => php_array!["type" => "object"]],
        Dialect::open_api_31(),
    );
    assert_same(
        php_array!["$ref" => "#/components/schemas/Foo", "components" => php_array!["schemas" => php_array!["Foo" => php_array!["type" => "object"]]]],
        schema.to_array(),
    );
}

#[test]
fn testDefinitionsArePlacedUnderTheReferencePath() {
    let schema = Schema::new(
        php_array!["$ref" => "#/definitions/Foo"],
        php_array!["Foo" => php_array!["type" => "object"]],
        Dialect::new("#/definitions/", NullSyntax::Unsupported),
    );
    assert_same(
        php_array!["$ref" => "#/definitions/Foo", "definitions" => php_array!["Foo" => php_array!["type" => "object"]]],
        schema.to_array(),
    );
}

#[test]
fn testToArrayOmitsEmptyDefinitions() {
    let schema = Schema::new(
        php_array!["type" => "string"],
        PhpArray::new(),
        Dialect::open_api_31(),
    );
    assert_same(php_array!["type" => "string"], schema.to_array());
}

#[test]
fn testFlattenInlinesEveryAcyclicReference() {
    let schema = Schema::new(
        php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Book"]],
        php_array!["Book" => php_array!["type" => "object", "properties" => php_array!["author" => php_array!["$ref" => "#/$defs/Author"]]], "Author" => php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"]]]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    assert_same(PhpArray::new(), flattened.get_definitions());
    assert_same(
        php_array!["type" => "array", "items" => php_array!["type" => "object", "properties" => php_array!["author" => php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"]]]]]],
        flattened.get_root(),
    );
}

#[test]
fn testFlattenInlinesPropertiesNamedAfterKeywords() {
    let kind = php_array!["type" => "object", "properties" => php_array!["label" => php_array!["type" => "string"]]];
    let properties = fill_keys(
        &php_array![
            "type",
            "enum",
            "const",
            "default",
            "example",
            "examples",
            "required",
            "properties",
            "items"
        ],
        &php_array!["$ref" => "#/$defs/Kind"],
    );
    let schema = Schema::new(
        php_array!["type" => "object", "properties" => properties.clone()],
        php_array!["Kind" => kind.clone()],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    assert_same(PhpArray::new(), flattened.get_definitions());
    assert_same(
        php_array!["type" => "object", "properties" => fill_keys(&keys(properties), &kind)],
        flattened.get_root(),
    );
}

#[test]
fn testFlattenKeepsTheRequiredPropertiesOfTheDefinitionAndOfTheReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Circle", "required" => php_array!["kind"]],
        php_array!["Circle" => php_array!["type" => "object", "properties" => php_array!["kind" => php_array!["const" => "circle"], "radius" => php_array!["type" => "number"]], "required" => php_array!["radius"]]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["radius", "kind"],
        at(schema.flatten().get_root(), &["required"]),
    );
}

#[test]
fn testFlattenMergesThePropertiesOfTheDefinitionAndOfTheReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Address", "properties" => php_array!["zip" => php_array!["type" => "string"]], "required" => php_array!["zip"]],
        php_array!["Address" => php_array!["type" => "object", "properties" => php_array!["street" => php_array!["type" => "string"]], "required" => php_array!["street"]]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["type" => "object", "properties" => php_array!["street" => php_array!["type" => "string"], "zip" => php_array!["type" => "string"]], "required" => php_array!["street", "zip"]],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenMergesThePropertiesDescribedByBothTheDefinitionAndTheReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Person", "properties" => php_array!["name" => php_array!["minLength" => 1], "age" => php_array!["type" => "string"], "nickname" => php_array!["type" => "string"], "secret" => php_array!["type" => "string"], "email" => true]],
        php_array!["Person" => php_array!["properties" => php_array!["name" => php_array!["type" => "string"], "age" => php_array!["type" => "integer"], "nickname" => true, "secret" => false, "email" => php_array!["format" => "email"]]]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["properties" => php_array!["name" => php_array!["type" => "string", "minLength" => 1], "age" => php_array!["allOf" => php_array![php_array!["type" => "integer"]], "type" => "string"], "nickname" => php_array!["type" => "string"], "secret" => false, "email" => php_array!["format" => "email"]]],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenConcatenatesTheAllOfOfTheDefinitionAndOfTheReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Named", "allOf" => php_array![php_array!["required" => php_array!["id"]]]],
        php_array!["Named" => php_array!["type" => "object", "allOf" => php_array![php_array!["required" => php_array!["name"]]]]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["type" => "object", "allOf" => php_array![php_array!["required" => php_array!["name"]], php_array!["required" => php_array!["id"]]]],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenKeepsTheDefinitionInAnAllOfWhenAKeywordConflicts() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Pair", "type" => "array", "description" => "A pair"],
        php_array!["Pair" => php_array!["type" => "object", "minProperties" => 2]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["allOf" => php_array![php_array!["type" => "object", "minProperties" => 2]], "type" => "array", "description" => "A pair"],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenKeepsTheDefinitionInAnAllOfWhenMergingChangesWhatAdditionalPropertiesAppliesTo() {
    let closed = php_array!["type" => "object", "properties" => php_array!["id" => php_array!["type" => "integer"]], "additionalProperties" => false];
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Closed", "properties" => php_array!["name" => php_array!["type" => "string"]]],
        php_array!["Closed" => closed.clone()],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["allOf" => php_array![closed], "properties" => php_array!["name" => php_array!["type" => "string"]]],
        schema.flatten().get_root(),
    );
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Open", "unevaluatedProperties" => false],
        php_array!["Open" => php_array!["properties" => php_array!["id" => php_array!["type" => "integer"]]]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["allOf" => php_array![php_array!["properties" => php_array!["id" => php_array!["type" => "integer"]]]], "unevaluatedProperties" => false],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenLetsTheAnnotationsNextToTheReferenceOverrideTheOnesOfTheDefinition() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Author", "description" => "The main author", "readOnly" => true],
        php_array!["Author" => php_array!["type" => "object", "title" => "Author", "description" => "An author"]],
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["type" => "object", "title" => "Author", "description" => "The main author", "readOnly" => true],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenMergesTheDefinitionWithTheReferenceAlongACycle() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Node"],
        php_array!["Node" => php_array!["$ref" => "#/$defs/Base", "properties" => php_array!["children" => php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Node"]]]], "Base" => php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"], "children" => php_array!["type" => "array"]]]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    let expected = php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"], "children" => php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Node"]]]];
    assert_same(expected.clone(), flattened.get_root());
    assert_same(php_array!["Node" => expected], flattened.get_definitions());
}

#[test]
fn testFlattenPutsNoKeywordNextToAReferenceWhenTheDialectIgnoresThem() {
    let schema = Schema::new(
        php_array!["$ref" => "#/components/schemas/Node"],
        php_array!["Node" => php_array!["$ref" => "#/components/schemas/Base", "properties" => php_array!["parent" => php_array!["$ref" => "#/components/schemas/Node"]]], "Base" => php_array!["type" => "object", "properties" => php_array!["parent" => php_array!["type" => "object"]]]],
        Dialect::open_api_30(),
    );
    assert_same(
        php_array!["type" => "object", "properties" => php_array!["parent" => php_array!["allOf" => php_array![php_array!["type" => "object"], php_array!["$ref" => "#/components/schemas/Node"]]]]],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenInlinesReferencesBesideAReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Base", "allOf" => php_array![php_array!["$ref" => "#/$defs/WithId"]]],
        php_array!["Base" => php_array!["type" => "object"], "WithId" => php_array!["required" => php_array!["id"]]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    assert_same(
        php_array!["type" => "object", "allOf" => php_array![php_array!["required" => php_array!["id"]]]],
        flattened.get_root(),
    );
    assert_same(PhpArray::new(), flattened.get_definitions());
}

#[test]
fn testFlattenDoesNotTreatSiblingReferencesAsCycles() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Base", "properties" => php_array!["child" => php_array!["$ref" => "#/$defs/Base"]]],
        php_array!["Base" => php_array!["type" => "object"]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    assert_same(
        php_array!["type" => "object", "properties" => php_array!["child" => php_array!["type" => "object"]]],
        flattened.get_root(),
    );
    assert_same(PhpArray::new(), flattened.get_definitions());
}

#[test]
fn testFlattenInlinesReferencesBesideACyclicReference() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Node"],
        php_array!["Node" => php_array!["type" => "object", "properties" => php_array!["child" => php_array!["$ref" => "#/$defs/Node", "allOf" => php_array![php_array!["$ref" => "#/$defs/WithId"]]]]], "WithId" => php_array!["required" => php_array!["id"]]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    let expected = php_array!["type" => "object", "properties" => php_array!["child" => php_array!["$ref" => "#/$defs/Node", "allOf" => php_array![php_array!["required" => php_array!["id"]]]]]];
    assert_same(expected.clone(), flattened.get_root());
    assert_same(php_array!["Node" => expected], flattened.get_definitions());
}

#[test]
fn testFlattenKeepsIntegerKeysOfKeywordsThatAreNotSchemas() {
    let schema = Schema::new(
        php_array!["type" => "object", "dependentRequired" => php_array!["2" => php_array!["1"]]],
        PhpArray::new(),
        Dialect::json_schema_202012(),
    );
    assert_same(
        php_array!["type" => "object", "dependentRequired" => php_array!["2" => php_array!["1"]]],
        schema.flatten().get_root(),
    );
}

#[test]
fn testFlattenKeepsReferencesThatCloseACycle() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Employee"],
        php_array!["Employee" => php_array!["type" => "object", "properties" => php_array!["department" => php_array!["$ref" => "#/$defs/Department"]]], "Department" => php_array!["type" => "object", "properties" => php_array!["manager" => php_array!["$ref" => "#/$defs/Employee"]]]],
        Dialect::json_schema_202012(),
    );
    let flattened = schema.flatten();
    assert_same(
        php_array!["type" => "object", "properties" => php_array!["department" => php_array!["type" => "object", "properties" => php_array!["manager" => php_array!["$ref" => "#/$defs/Employee"]]]]],
        flattened.get_root(),
    );
    assert_same(php_array!["Employee"], keys(flattened.get_definitions()));
    assert_same(
        php_array!["type" => "object", "properties" => php_array!["department" => php_array!["type" => "object", "properties" => php_array!["manager" => php_array!["$ref" => "#/$defs/Employee"]]]]],
        at(flattened.get_definitions(), &["Employee"]),
    );
}

#[test]
fn testJsonSerializeMatchesToArray() {
    let schema = Schema::new(
        php_array!["$ref" => "#/$defs/Foo"],
        php_array!["Foo" => php_array!["type" => "object", "properties" => php_array!["any" => PhpArray::new()]]],
        Dialect::json_schema_202012(),
    );
    assert_eq!(
        "{\"$schema\":\"https:\\/\\/json-schema.org\\/draft\\/2020-12\\/schema\",\"$ref\":\"#\\/$defs\\/Foo\",\"$defs\":{\"Foo\":{\"type\":\"object\",\"properties\":{\"any\":{}}}}}",
        json_with(schema.json_serialize(), 0)
    );
}

#[rstest]
#[case::property_schemas(php_array!["properties" => php_array!["allowed" => true, "disabled" => false, "any" => PhpArray::new()]], "{\"properties\":{\"allowed\":true,\"disabled\":false,\"any\":{}}}")]
#[case::schema_lists(php_array!["allOf" => php_array![true, false, PhpArray::new()]], "{\"allOf\":[true,false,{}]}")]
fn testBooleanSubschemasArePreservedByEveryAccessor(
    #[case] root: PhpArray,
    #[case] expected_json: &str,
) {
    let schema = Schema::new(
        root.clone(),
        php_array!["Foo" => root],
        Dialect::open_api_31(),
    );
    assert_eq!(expected_json, json(schema.get_root()));
    assert_eq!(
        format!("{{\"Foo\":{expected_json}}}"),
        json(schema.get_definitions())
    );
    let members = expected_json.strip_suffix('}').unwrap();
    let expected_document =
        format!("{members},\"components\":{{\"schemas\":{{\"Foo\":{expected_json}}}}}}}");
    assert_eq!(expected_document, json(schema.to_array()));
    assert_eq!(expected_document, json(schema.json_serialize()));
}

#[test]
fn testEmptySchemasAreEncodedAsObjectsByEveryAccessor() {
    let schema = Schema::new(
        php_array!["type" => "object", "properties" => php_array!["any" => PhpArray::new()], "additionalProperties" => PhpArray::new()],
        php_array!["Foo" => php_array!["type" => "array", "items" => PhpArray::new()]],
        Dialect::open_api_31(),
    );
    assert_eq!(
        "{\"type\":\"object\",\"properties\":{\"any\":{}},\"additionalProperties\":{}}",
        json(schema.get_root())
    );
    assert_eq!(
        "{\"Foo\":{\"type\":\"array\",\"items\":{}}}",
        json(schema.get_definitions())
    );
    assert_eq!(
        "{\"type\":\"object\",\"properties\":{\"any\":{}},\"additionalProperties\":{},\"components\":{\"schemas\":{\"Foo\":{\"type\":\"array\",\"items\":{}}}}}",
        json(schema.to_array())
    );
    assert_eq!(
        "{}",
        json(Schema::new(PhpArray::new(), PhpArray::new(), Dialect::open_api_31()).get_root())
    );
}

#[rstest]
#[case::empty_maps(php_array!["properties" => PhpArray::new(), "patternProperties" => PhpArray::new(), "$defs" => PhpArray::new(), "definitions" => PhpArray::new(), "dependentSchemas" => PhpArray::new(), "dependentRequired" => PhpArray::new()], "{\"properties\":{},\"patternProperties\":{},\"$defs\":{},\"definitions\":{},\"dependentSchemas\":{},\"dependentRequired\":{}}")]
#[case::maps_with_list_keys(php_array!["properties" => php_array!["0" => php_array!["type" => "string"], "1" => php_array!["type" => "integer"]], "dependentRequired" => php_array!["0" => php_array!["1"]]], "{\"properties\":{\"0\":{\"type\":\"string\"},\"1\":{\"type\":\"integer\"}},\"dependentRequired\":{\"0\":[\"1\"]}}")]
fn testSchemaMapsAreEncodedAsObjects(#[case] root: PhpArray, #[case] expected_json: &str) {
    assert_eq!(
        expected_json,
        json(Schema::new(root, PhpArray::new(), Dialect::json_schema_202012()).get_root())
    );
}

#[test]
fn testValuesOfKeywordsThatAreNotSchemasAreKeptAsIs() {
    let schema = Schema::new(
        php_array!["dependentRequired" => php_array!["a" => PhpArray::new(), "b" => php_array!["a"]], "x-tags" => PhpArray::new(), "x-meta" => php_array!["ids" => PhpArray::new()]],
        PhpArray::new(),
        Dialect::open_api_31(),
    );
    assert_eq!(
        "{\"dependentRequired\":{\"a\":[],\"b\":[\"a\"]},\"x-tags\":[],\"x-meta\":{\"ids\":[]}}",
        json(schema.get_root())
    );
}
