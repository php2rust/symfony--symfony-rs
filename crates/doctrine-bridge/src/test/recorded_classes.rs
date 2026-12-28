//! Declares recorded PHP classes (entities, embeddables, enums, DTOs) in
//! persistence's class registry and their mapping attributes in the ORM's
//! attribute registry, the registrations a derive macro would emit for
//! them.
//!
//! The JSON is what a reflection recorder writes in the format of
//! php2rust-doctrine-orm's model recorder (`oracle/recorders/orm_models.php`
//! there; here `oracle/recorders/doctrine_bridge_fixtures.php`):
//! `{"classes": [{name, kind, abstract, final, parent, interfaces,
//! properties, methods, cases, attributes, file?}, ...]}`, parents
//! before their children (`file`, when given, is the class's file). A class is an [`EntityObject`]; method bodies are the
//! caller's (`EntityObject` method registrations).
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, vectors};
use php2rust_doctrine_orm::mapping::attributes::{
    self as attr, ClassAttributes, JoinColumnProperties, MappingAttribute,
};
use php2rust_doctrine_orm::object::EntityObject;
use php2rust_doctrine_persistence::php_reflection::{
    ClassInfo, MethodInfo, PropertyInfo, Visibility, class_info, register_class,
};
use serde_json::Value as Json;

/// The class names [`declare`] declared, lower-cased: declaring one again
/// is skipped, while a class something else declared under that name is
/// a second definition (PHP's "name is already in use").
static DECLARED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn error(message: impl Into<String>) -> Thrown {
    Thrown::new("RuntimeException", message.into(), 0)
}

fn bad(what: &str, json: &Json) -> Thrown {
    error(format!("recorded classes: {what} expected, got {json}"))
}

fn text(json: &Json) -> Result<String, Thrown> {
    json.as_str()
        .map(str::to_owned)
        .ok_or_else(|| bad("a string", json))
}

fn list(json: &Json) -> Result<&Vec<Json>, Thrown> {
    json.as_array().ok_or_else(|| bad("an array", json))
}

fn flag(json: &Json) -> Result<bool, Thrown> {
    json.as_bool().ok_or_else(|| bad("a boolean", json))
}

fn decode(json: &Json) -> Result<Value, Thrown> {
    vectors::decode(json).map_err(|e| error(format!("recorded classes: {e}")))
}

fn decode_object(json: &Json) -> Result<Object, Thrown> {
    match decode(json)? {
        Value::Object(object) => Ok(object),
        _ => Err(bad("an object", json)),
    }
}

fn visibility(json: &Json) -> Visibility {
    match json.as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// Declares the classes of `json` (the recorder's output), once each.
///
/// # Errors
///
/// Malformed JSON, or a class name another definition uses already.
pub fn declare(json: &str) -> Result<(), Thrown> {
    php2rust_doctrine_orm::mapping::register_orm_classes();
    let json: Json = serde_json::from_str(json).map_err(|e| error(e.to_string()))?;
    for class in list(&json["classes"])? {
        declare_class(class)?;
    }
    Ok(())
}

#[expect(clippy::too_many_lines, reason = "one step per part of a class")]
fn declare_class(class: &Json) -> Result<(), Thrown> {
    let name = text(&class["name"])?;
    let key = name.to_ascii_lowercase();
    let mut declared = DECLARED
        .lock()
        .map_err(|_| error("recorded classes: a declaration panicked"))?;
    if class_info(&name).is_some() {
        if declared.contains(&key) {
            return Ok(());
        }
        return Err(error(format!(
            "Cannot declare class {name}, because the name is already in use"
        )));
    }
    let kind = class["kind"].as_str().unwrap_or("class");
    let mut info = match kind {
        "interface" => ClassInfo::interface(name.as_str()),
        "trait" => ClassInfo::trait_(name.as_str()),
        "enum" => {
            let cases = list(&class["cases"])?
                .iter()
                .map(decode_object)
                .collect::<Result<Vec<_>, _>>()?;
            ClassInfo::enumeration(name.as_str(), cases)
        }
        _ => ClassInfo::class(name.as_str()),
    };
    if flag(&class["abstract"])? {
        info = info.abstract_class();
    }
    if flag(&class["final"])? {
        info = info.final_class();
    }
    if let Some(parent) = class["parent"].as_str() {
        info = info.extends(parent);
    }
    for interface in list(&class["interfaces"])? {
        info = info.implements(text(interface)?);
    }
    if let Some(file) = class["file"].as_str() {
        info = info.file(file);
    }
    let mut attributes = ClassAttributes::new(name.as_str());
    for attribute in list(&class["attributes"])? {
        attributes = attributes.class(mapping_attribute(attribute)?);
    }
    for property in list(&class["properties"])? {
        let property_name = text(&property["name"])?;
        let mut p = match property["type"].as_array() {
            Some(ty) => PropertyInfo::typed(
                property_name.as_str(),
                text(&ty[0])?.as_str(),
                flag(&ty[1])?,
            ),
            None => PropertyInfo::new(property_name.as_str()),
        };
        p = p.visibility(visibility(&property["visibility"]));
        if flag(&property["static"])? {
            p = p.static_property();
        }
        if flag(&property["readonly"])? {
            p = p.readonly();
        }
        p = match &property["default"] {
            Json::Null => p.no_default(),
            default => p.default_value(decode(default)?),
        };
        info = info.property(p);
        let property_attributes = list(&property["attributes"])?
            .iter()
            .map(mapping_attribute)
            .collect::<Result<Vec<_>, _>>()?;
        if !property_attributes.is_empty() {
            attributes = attributes.property(&property_name, property_attributes);
        }
    }
    for method in list(&class["methods"])? {
        let method_name = text(&method["name"])?;
        let mut m =
            MethodInfo::new(method_name.as_str()).visibility(visibility(&method["visibility"]));
        if flag(&method["static"])? {
            m = m.static_method();
        }
        if let Some(required) = method["required"].as_u64() {
            m = m.required_parameters(usize::try_from(required).unwrap_or(usize::MAX));
        }
        info = info.method(m);
        let method_attributes = list(&method["attributes"])?
            .iter()
            .map(mapping_attribute)
            .collect::<Result<Vec<_>, _>>()?;
        if !method_attributes.is_empty() {
            attributes = attributes.method(&method_name, method_attributes);
        }
    }
    if kind == "class" {
        let instance_class = name.clone();
        info = info.new_instance(Arc::new(move || {
            EntityObject::object(&instance_class).ok_or_else(|| {
                Thrown::new("Error", format!("Class \"{instance_class}\" not found"), 0)
            })
        }));
    }
    if !register_class(info) {
        return Err(error(format!(
            "Cannot declare class {name}, because the name is already in use"
        )));
    }
    declared.push(key);
    attr::register_attributes(attributes);
    Ok(())
}

/// A recorded attribute: `["custom", class, repeatable, object]` for one
/// the application declares, else the typed attribute object.
fn mapping_attribute(json: &Json) -> Result<MappingAttribute, Thrown> {
    if json[0] == "custom" {
        return Ok(attr::CustomAttribute {
            class: text(&json[1])?,
            repeatable: flag(&json[2])?,
            properties: decode_object(&json[3])?.properties(),
        }
        .into());
    }
    let object = decode_object(json)?;
    from_object(object.class(), &object.properties())
}

fn php_text(value: &Value) -> Result<String, Thrown> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| {
            error(format!(
                "recorded classes: a string expected, got {value:?}"
            ))
        })
}

fn get<'a>(props: &'a PhpArray, key: &str) -> &'a Value {
    props.get(&Key::from(key)).unwrap_or(&Value::Null)
}

fn opt_string(props: &PhpArray, key: &str) -> Result<Option<String>, Thrown> {
    match get(props, key) {
        Value::Null => Ok(None),
        value => php_text(value).map(Some),
    }
}

fn string(props: &PhpArray, key: &str) -> Result<String, Thrown> {
    opt_string(props, key)?.ok_or_else(|| error(format!("recorded classes: no \"{key}\"")))
}

fn boolean(props: &PhpArray, key: &str) -> bool {
    matches!(get(props, key), Value::Bool(true))
}

fn opt_int(props: &PhpArray, key: &str) -> Option<i64> {
    match get(props, key) {
        Value::Int(i) => Some(*i),
        _ => None,
    }
}

fn opt_array(props: &PhpArray, key: &str) -> Option<PhpArray> {
    match get(props, key) {
        Value::Array(array) => Some(array.clone()),
        _ => None,
    }
}

fn array(props: &PhpArray, key: &str) -> PhpArray {
    opt_array(props, key).unwrap_or_default()
}

fn opt_strings(props: &PhpArray, key: &str) -> Result<Option<Vec<String>>, Thrown> {
    opt_array(props, key)
        .map(|array| array.values().map(php_text).collect())
        .transpose()
}

fn objects(props: &PhpArray, key: &str) -> Result<Vec<PhpArray>, Thrown> {
    array(props, key)
        .values()
        .map(|v| match v {
            Value::Object(object) => Ok(object.properties()),
            _ => Err(error(format!(
                "recorded classes: \"{key}\" holds a non-object"
            ))),
        })
        .collect()
}

fn join_column(props: &PhpArray) -> Result<JoinColumnProperties, Thrown> {
    Ok(JoinColumnProperties {
        name: opt_string(props, "name")?,
        referenced_column_name: opt_string(props, "referencedColumnName")?,
        deferrable: boolean(props, "deferrable"),
        unique: boolean(props, "unique"),
        nullable: match get(props, "nullable") {
            Value::Bool(b) => Some(*b),
            _ => None,
        },
        on_delete: get(props, "onDelete").clone(),
        column_definition: opt_string(props, "columnDefinition")?,
        field_name: opt_string(props, "fieldName")?,
        foreign_key_name: opt_string(props, "foreignKeyName")?,
        options: array(props, "options"),
    })
}

fn join_columns(props: &PhpArray, key: &str) -> Result<Option<Vec<attr::JoinColumn>>, Thrown> {
    if opt_array(props, key).is_none() {
        return Ok(None);
    }
    objects(props, key)?
        .iter()
        .map(|p| join_column(p).map(attr::JoinColumn))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// A column's options with the recorded `DefaultExpression` objects
/// (`new CurrentTimestamp()`) as DBAL's.
fn default_expressions(mut options: PhpArray) -> PhpArray {
    use php2rust_doctrine_dbal::schema::{
        CurrentDate, CurrentTime, CurrentTimestamp, DefaultExpressionObject,
    };
    let key = Key::from("default");
    let expression = match options.get(&key) {
        Some(Value::Object(object)) => match object.class() {
            "Doctrine\\DBAL\\Schema\\DefaultExpression\\CurrentTimestamp" => {
                Some(DefaultExpressionObject::value(CurrentTimestamp))
            }
            "Doctrine\\DBAL\\Schema\\DefaultExpression\\CurrentTime" => {
                Some(DefaultExpressionObject::value(CurrentTime))
            }
            "Doctrine\\DBAL\\Schema\\DefaultExpression\\CurrentDate" => {
                Some(DefaultExpressionObject::value(CurrentDate))
            }
            _ => None,
        },
        _ => None,
    };
    if let Some(expression) = expression {
        options.insert(key, expression);
    }
    options
}

fn column(props: &PhpArray) -> Result<attr::Column, Thrown> {
    Ok(attr::Column {
        name: opt_string(props, "name")?,
        r#type: opt_string(props, "type")?,
        length: opt_int(props, "length"),
        precision: opt_int(props, "precision"),
        scale: opt_int(props, "scale"),
        unique: boolean(props, "unique"),
        nullable: boolean(props, "nullable"),
        insertable: boolean(props, "insertable"),
        updatable: boolean(props, "updatable"),
        enum_type: opt_string(props, "enumType")?,
        options: default_expressions(array(props, "options")),
        column_definition: opt_string(props, "columnDefinition")?,
        generated: opt_string(props, "generated")?,
        index: boolean(props, "index"),
    })
}

fn join_table(props: &PhpArray) -> Result<attr::JoinTable, Thrown> {
    Ok(attr::JoinTable {
        name: opt_string(props, "name")?,
        schema: opt_string(props, "schema")?,
        join_columns: join_columns(props, "joinColumns")?.unwrap_or_default(),
        inverse_join_columns: join_columns(props, "inverseJoinColumns")?.unwrap_or_default(),
        foreign_key_name: opt_string(props, "foreignKeyName")?,
        inverse_foreign_key_name: opt_string(props, "inverseForeignKeyName")?,
        options: array(props, "options"),
    })
}

/// The mapping attribute of class `class` with the public properties
/// `props`.
///
/// # Errors
///
/// `class` is not a mapping attribute, or a property is malformed.
#[expect(clippy::too_many_lines, reason = "one arm per attribute class")]
pub fn from_object(class: &str, props: &PhpArray) -> Result<MappingAttribute, Thrown> {
    let short = class.rsplit('\\').next().unwrap_or(class);
    Ok(match short {
        "Entity" => attr::Entity {
            repository_class: opt_string(props, "repositoryClass")?,
            read_only: boolean(props, "readOnly"),
        }
        .into(),
        "MappedSuperclass" => attr::MappedSuperclass {
            repository_class: opt_string(props, "repositoryClass")?,
        }
        .into(),
        "Embeddable" => attr::Embeddable.into(),
        "Table" => attr::Table {
            name: opt_string(props, "name")?,
            schema: opt_string(props, "schema")?,
            indexes: opt_array(props, "indexes"),
            unique_constraints: opt_array(props, "uniqueConstraints"),
            options: array(props, "options"),
        }
        .into(),
        "Index" => attr::Index {
            name: opt_string(props, "name")?,
            columns: opt_strings(props, "columns")?,
            fields: opt_strings(props, "fields")?,
            flags: opt_strings(props, "flags")?,
            options: opt_array(props, "options"),
        }
        .into(),
        "UniqueConstraint" => attr::UniqueConstraint {
            name: opt_string(props, "name")?,
            columns: opt_strings(props, "columns")?,
            fields: opt_strings(props, "fields")?,
            options: opt_array(props, "options"),
        }
        .into(),
        "Column" => column(props)?.into(),
        "Id" => attr::Id {
            position: opt_int(props, "position").unwrap_or(0),
        }
        .into(),
        "GeneratedValue" => attr::GeneratedValue {
            strategy: string(props, "strategy")?,
        }
        .into(),
        "SequenceGenerator" => attr::SequenceGenerator {
            sequence_name: opt_string(props, "sequenceName")?,
            allocation_size: opt_int(props, "allocationSize").unwrap_or(1),
            initial_value: opt_int(props, "initialValue").unwrap_or(1),
        }
        .into(),
        "CustomIdGenerator" => attr::CustomIdGenerator {
            class: opt_string(props, "class")?,
        }
        .into(),
        "Version" => attr::Version.into(),
        "OneToOne" => attr::OneToOne {
            target_entity: opt_string(props, "targetEntity")?,
            mapped_by: opt_string(props, "mappedBy")?,
            inversed_by: opt_string(props, "inversedBy")?,
            cascade: opt_strings(props, "cascade")?,
            fetch: string(props, "fetch")?,
            orphan_removal: boolean(props, "orphanRemoval"),
        }
        .into(),
        "ManyToOne" => attr::ManyToOne {
            target_entity: opt_string(props, "targetEntity")?,
            cascade: opt_strings(props, "cascade")?,
            fetch: string(props, "fetch")?,
            inversed_by: opt_string(props, "inversedBy")?,
        }
        .into(),
        "OneToMany" => attr::OneToMany {
            target_entity: opt_string(props, "targetEntity")?,
            mapped_by: opt_string(props, "mappedBy")?,
            cascade: opt_strings(props, "cascade")?,
            fetch: string(props, "fetch")?,
            orphan_removal: boolean(props, "orphanRemoval"),
            index_by: opt_string(props, "indexBy")?,
        }
        .into(),
        "ManyToMany" => attr::ManyToMany {
            target_entity: string(props, "targetEntity")?,
            mapped_by: opt_string(props, "mappedBy")?,
            inversed_by: opt_string(props, "inversedBy")?,
            cascade: opt_strings(props, "cascade")?,
            fetch: string(props, "fetch")?,
            orphan_removal: boolean(props, "orphanRemoval"),
            index_by: opt_string(props, "indexBy")?,
        }
        .into(),
        "JoinColumn" => attr::JoinColumn(join_column(props)?).into(),
        "InverseJoinColumn" => attr::InverseJoinColumn(join_column(props)?).into(),
        "JoinTable" => join_table(props)?.into(),
        "OrderBy" => attr::OrderBy {
            value: array(props, "value"),
        }
        .into(),
        "Embedded" => attr::Embedded {
            class: opt_string(props, "class")?,
            column_prefix: get(props, "columnPrefix").clone(),
        }
        .into(),
        "InheritanceType" => attr::InheritanceType {
            value: string(props, "value")?,
        }
        .into(),
        "DiscriminatorColumn" => attr::DiscriminatorColumn {
            name: opt_string(props, "name")?,
            r#type: opt_string(props, "type")?,
            length: opt_int(props, "length"),
            column_definition: opt_string(props, "columnDefinition")?,
            enum_type: opt_string(props, "enumType")?,
            options: array(props, "options"),
        }
        .into(),
        "DiscriminatorMap" => attr::DiscriminatorMap {
            value: array(props, "value"),
        }
        .into(),
        "ChangeTrackingPolicy" => attr::ChangeTrackingPolicy {
            value: string(props, "value")?,
        }
        .into(),
        "Cache" => attr::Cache {
            usage: string(props, "usage")?,
            region: opt_string(props, "region")?,
        }
        .into(),
        "EntityListeners" => attr::EntityListeners {
            value: opt_strings(props, "value")?.unwrap_or_default(),
        }
        .into(),
        "HasLifecycleCallbacks" => attr::HasLifecycleCallbacks.into(),
        "AssociationOverrides" => attr::AssociationOverrides {
            overrides: objects(props, "overrides")?
                .iter()
                .map(|o| {
                    Ok(attr::AssociationOverride {
                        name: string(o, "name")?,
                        join_columns: join_columns(o, "joinColumns")?,
                        inverse_join_columns: join_columns(o, "inverseJoinColumns")?,
                        join_table: match get(o, "joinTable") {
                            Value::Object(object) => Some(join_table(&object.properties())?),
                            _ => None,
                        },
                        inversed_by: opt_string(o, "inversedBy")?,
                        fetch: opt_string(o, "fetch")?,
                    })
                })
                .collect::<Result<Vec<_>, Thrown>>()?,
        }
        .into(),
        "AttributeOverrides" => attr::AttributeOverrides {
            overrides: objects(props, "overrides")?
                .iter()
                .map(|o| {
                    Ok(attr::AttributeOverride {
                        name: string(o, "name")?,
                        column: match get(o, "column") {
                            Value::Object(object) => column(&object.properties())?,
                            _ => {
                                return Err(error(
                                    "recorded classes: an override without a Column",
                                ));
                            }
                        },
                    })
                })
                .collect::<Result<Vec<_>, Thrown>>()?,
        }
        .into(),
        "PrePersist" => attr::PrePersist.into(),
        "PostPersist" => attr::PostPersist.into(),
        "PreUpdate" => attr::PreUpdate.into(),
        "PostUpdate" => attr::PostUpdate.into(),
        "PreRemove" => attr::PreRemove.into(),
        "PostRemove" => attr::PostRemove.into(),
        "PostLoad" => attr::PostLoad.into(),
        "PreFlush" => attr::PreFlush.into(),
        other => return Err(error(format!("not a mapping attribute: {other}"))),
    })
}
