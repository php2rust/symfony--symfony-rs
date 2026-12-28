//! The data classes with `#[AsFormType]` and `#[FormField]`:
//! `Fixtures/AsFormType`, and the classes that `FormPassTest` and
//! `DataClassFormIntegrationTest` declare. One description of each class
//! makes the class the forms use and the class the container reflects.
//!
//! Upstream: symfony/form Tests/Fixtures/AsFormType/AddressTrait.php Tests/Fixtures/AsFormType/AdminData.php Tests/Fixtures/AsFormType/CarData.php Tests/Fixtures/AsFormType/ContactData.php Tests/Fixtures/AsFormType/KeynoteSpeakerData.php Tests/Fixtures/AsFormType/PersonData.php Tests/Fixtures/AsFormType/SpeakerData.php Tests/Fixtures/AsFormType/UserData.php Tests/Fixtures/AsFormType/VehicleData.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::attribute::{AsFormType, FormField};
use php2rs_rustfony_form::extension::core::types::{choice_type, integer_type, textarea_type};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, PropertyMetadata,
};
use symfony_dependency_injection::{Reference, class_metadata};
use symfony_php_classes::{Attribute, Attributes, Body, UserClass};

use super::classes;

/// A class of `Fixtures/AsFormType`.
macro_rules! fixture {
    ($class:literal) => {
        concat!(
            "Symfony\\Component\\Form\\Tests\\Fixtures\\AsFormType\\",
            $class
        )
    };
}

/// A class of the tests of the service container.
macro_rules! test_class {
    ($class:literal) => {
        concat!(
            "Symfony\\Component\\Form\\Tests\\DependencyInjection\\",
            $class
        )
    };
}

pub const ADDRESS_TRAIT: &str = fixture!("AddressTrait");
pub const ADMIN_DATA: &str = fixture!("AdminData");
pub const CAR_DATA: &str = fixture!("CarData");
pub const CONTACT_DATA: &str = fixture!("ContactData");
pub const KEYNOTE_SPEAKER_DATA: &str = fixture!("KeynoteSpeakerData");
pub const PERSON_DATA: &str = fixture!("PersonData");
pub const SPEAKER_DATA: &str = fixture!("SpeakerData");
pub const USER_DATA: &str = fixture!("UserData");
pub const VEHICLE_DATA: &str = fixture!("VehicleData");

pub const DATA_CLASS_OPTION: &str = test_class!("FormPassTest_DataClassOption");
pub const BAD_FIELD_TYPE: &str = test_class!("FormPassTest_BadFieldType");
pub const NAME_PATH_CONFLICT: &str = test_class!("FormPassTest_NamePathConflict");
pub const DUPLICATE_FIELD: &str = test_class!("FormPassTest_DuplicateField");
pub const OBJECT_OPTION: &str = test_class!("FormPassTest_ObjectOption");
pub const PARENT_WITH_PRIVATE_FIELD: &str = test_class!("FormPassTest_ParentWithPrivateField");
pub const PARENT_WITH_PUBLIC_FIELD: &str = test_class!("FormPassTest_ParentWithPublicField");
pub const DUPLICATE_PARENT_FIELD: &str = test_class!("FormPassTest_DuplicateParentField");

pub const PERCENT_DATA: &str = test_class!("PercentData");
pub const REFERENCE_DATA: &str = test_class!("ReferenceData");
pub const COMPANION_DATA: &str = test_class!("CompanionData");
pub const RENAMED_FIELD_DATA: &str = test_class!("RenamedFieldData");
pub const TYPED_FIELDS_DATA: &str = test_class!("TypedFieldsData");

/// A property: `public ?string $name = null` unless it is changed.
struct Property {
    name: &'static str,
    ty: &'static str,
    default: Value,
    is_private: bool,
    /// The arguments of its `#[FormField]`.
    field: Option<PhpArray>,
}

impl Property {
    const fn new(name: &'static str, field: Option<PhpArray>) -> Self {
        Self {
            name,
            ty: "?string",
            default: Value::Null,
            is_private: false,
            field,
        }
    }

    fn typed(mut self, ty: &'static str, default: impl Into<Value>) -> Self {
        self.ty = ty;
        self.default = default.into();
        self
    }

    const fn private(mut self) -> Self {
        self.is_private = true;
        self
    }
}

/// `#[FormField] public ?string $name = null;`.
fn field(name: &'static str) -> Property {
    Property::new(name, Some(PhpArray::new()))
}

/// `#[FormField($type, $options)] public ?string $name = null;`.
fn field_of(name: &'static str, type_: Option<&str>, options: PhpArray) -> Property {
    let type_ = type_.map_or(Value::Null, Value::from);
    Property::new(name, Some(list![type_, options]))
}

/// `#[FormField(name: $field)] public ?string $name = null;`.
fn renamed(name: &'static str, field: &str) -> Property {
    Property::new(name, Some(arr!["name" => field]))
}

/// The description of a class.
struct DataClass {
    name: &'static str,
    parent: Option<&'static str>,
    is_abstract: bool,
    /// The trait whose property is the last one of `properties`.
    trait_: Option<&'static str>,
    /// The arguments of its `#[AsFormType]`.
    form_type: Option<PhpArray>,
    properties: Vec<Property>,
}

impl DataClass {
    /// A class with `#[AsFormType]`.
    fn new(name: &'static str, properties: impl IntoIterator<Item = Property>) -> Self {
        Self {
            name,
            parent: None,
            is_abstract: false,
            trait_: None,
            form_type: Some(PhpArray::new()),
            properties: properties.into_iter().collect(),
        }
    }

    fn options(mut self, options: PhpArray) -> Self {
        self.form_type = Some(arr!["options" => options]);
        self
    }

    fn extends(mut self, parent: &'static str) -> Self {
        self.parent = Some(parent);
        self
    }

    fn abstract_class(mut self) -> Self {
        self.is_abstract = true;
        self
    }

    /// An abstract class without `#[AsFormType]`.
    fn plain_parent(name: &'static str, properties: impl IntoIterator<Item = Property>) -> Self {
        Self {
            form_type: None,
            ..Self::new(name, properties).abstract_class()
        }
    }

    /// The class as the container reflects it.
    fn metadata(&self) -> ClassMetadata {
        let mut metadata = ClassMetadata::class(self.name).with_abstract(self.is_abstract);
        if let Some(parent) = self.parent {
            metadata = metadata.with_parent(parent);
        }
        metadata.traits.extend(self.trait_.map(ToOwned::to_owned));
        metadata.attributes.extend(
            self.form_type
                .iter()
                .map(|arguments| attribute_metadata(AsFormType::CLASS, arguments)),
        );
        self.properties.iter().fold(metadata, |metadata, property| {
            metadata.with_property(PropertyMetadata {
                name: property.name.to_owned(),
                visibility: if property.is_private {
                    class_metadata::Visibility::Private
                } else {
                    class_metadata::Visibility::Public
                },
                is_static: false,
                is_readonly: false,
                set_visibility: None,
                type_: Some(property.ty.to_owned()),
                attributes: property
                    .field
                    .iter()
                    .map(|arguments| attribute_metadata(FormField::CLASS, arguments))
                    .collect(),
                default: Some(property.default.clone()),
            })
        })
    }

    /// The class description, over the one of its parent.
    fn info(&self, parent: Option<&ClassInfo>) -> ClassInfo {
        let info = parent.map_or_else(
            || ClassInfo::new(self.name),
            |parent| ClassInfo::new(self.name).extends(parent),
        );
        self.properties.iter().fold(info, |info, property| {
            info.property(
                PropertyInfo::new(property.name)
                    .typed(property.ty)
                    .default_value(property.default.clone())
                    .visibility(if property.is_private {
                        Visibility::Private
                    } else {
                        Visibility::Public
                    }),
            )
        })
    }
}

fn attribute_metadata(class: &str, arguments: &PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments: arguments.clone(),
    }
}

/// `Fixtures/AsFormType`, each class after its parent.
fn fixtures() -> Vec<DataClass> {
    vec![
        DataClass::new(
            USER_DATA,
            [
                field("name"),
                field_of("bio", Some(textarea_type::CLASS), arr!["label" => "Bio"]),
                renamed("internalName", "publicName"),
                Property::new("notAField", None),
            ],
        )
        .options(arr!["label" => "User"]),
        DataClass::new(ADMIN_DATA, [field("role")]).extends(USER_DATA),
        DataClass::new(VEHICLE_DATA, [field("name")]).abstract_class(),
        DataClass::new(
            CAR_DATA,
            [
                field_of("seats", Some(integer_type::CLASS), PhpArray::new())
                    .typed("?int", Value::Null),
            ],
        )
        .extends(VEHICLE_DATA),
        // PHP gives the property of the trait after those of the class
        DataClass {
            trait_: Some(ADDRESS_TRAIT),
            ..DataClass::plain_parent(
                CONTACT_DATA,
                [
                    field("email"),
                    renamed("phone", "phoneNumber").private(),
                    field("company"),
                    field("city"),
                ],
            )
        },
        DataClass::plain_parent(PERSON_DATA, [field("name")]).extends(CONTACT_DATA),
        DataClass::new(
            SPEAKER_DATA,
            [
                field_of("company", None, arr!["label" => "Organization"]),
                field("bio"),
            ],
        )
        .extends(PERSON_DATA),
        DataClass::new(KEYNOTE_SPEAKER_DATA, [field("talk")]).extends(SPEAKER_DATA),
    ]
}

/// The classes of `FormPassTest`.
fn form_pass_test_classes() -> Vec<DataClass> {
    vec![
        DataClass::new(DATA_CLASS_OPTION, []).options(arr!["data_class" => "Foo"]),
        DataClass::new(
            BAD_FIELD_TYPE,
            [field_of(
                "name",
                Some(test_class!("NotAClass")),
                PhpArray::new(),
            )],
        ),
        DataClass::new(
            NAME_PATH_CONFLICT,
            [Property::new(
                "name",
                Some(arr!["name" => "other", "options" => arr!["property_path" => "name"]]),
            )],
        ),
        DataClass::new(
            DUPLICATE_FIELD,
            [field("email"), renamed("contact", "email")],
        ),
        DataClass::new(
            OBJECT_OPTION,
            [field_of(
                "name",
                None,
                arr!["choice_filter" => crate::common::object(PhpArray::new())],
            )],
        ),
        DataClass::plain_parent(PARENT_WITH_PRIVATE_FIELD, [field("email").private()]),
        DataClass::plain_parent(PARENT_WITH_PUBLIC_FIELD, [field("email")])
            .extends(PARENT_WITH_PRIVATE_FIELD),
        DataClass::new(DUPLICATE_PARENT_FIELD, []).extends(PARENT_WITH_PUBLIC_FIELD),
    ]
}

/// The classes of `DataClassFormIntegrationTest`.
fn integration_test_classes() -> Vec<DataClass> {
    vec![
        DataClass::new(
            PERCENT_DATA,
            [field_of("rate", None, arr!["label" => "100% of %value%"])],
        )
        .options(arr!["label" => "%root%"]),
        DataClass::new(
            REFERENCE_DATA,
            [field_of(
                "color",
                Some(choice_type::CLASS),
                arr![
                    "choices" => list!["red", "blue"],
                    "choice_label" => list![Reference::new("color_labeler"), "label"],
                ],
            )],
        ),
        DataClass::new(COMPANION_DATA, [field("name")]),
        DataClass::new(
            RENAMED_FIELD_DATA,
            [
                renamed("internalName", "publicName").typed("string", "foo"),
                renamed("internalNickname", "publicNickname").typed("?string", "bar"),
            ],
        ),
        DataClass::new(
            TYPED_FIELDS_DATA,
            [
                field("minutes").typed("?int", Value::Null),
                renamed("internalAge", "publicAge").typed("?int", Value::Null),
                field("startsAt").typed("?Symfony\\Component\\Clock\\DatePoint", Value::Null),
            ],
        ),
    ]
}

/// Adds all classes of this file to the classes that a container
/// reflects.
pub fn reflect(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::class(ADDRESS_TRAIT));
    for class in fixtures()
        .iter()
        .chain(&form_pass_test_classes())
        .chain(&integration_test_classes())
    {
        registry.add_class(class.metadata());
    }
}

static DECLARED: LazyLock<()> = LazyLock::new(|| {
    let mut infos: Vec<ClassInfo> = Vec::new();
    for class in fixtures().into_iter().chain(integration_test_classes()) {
        let parent = infos
            .iter()
            .find(|info| Some(info.name.as_str()) == class.parent);
        let mut info = class.info(parent);
        let is_contact = class.name == CONTACT_DATA;
        if is_contact {
            info = info
                .method(MethodInfo::new("getPhone").returns("?string"))
                .method(
                    MethodInfo::new("setPhone")
                        .parameter(ParameterInfo::new("phone").typed("?string"))
                        .returns("void"),
                );
        }
        infos.push(info.clone());

        let mut declared = UserClass::new(info).attributes(Attributes {
            class: class
                .form_type
                .into_iter()
                .map(|arguments| Attribute::new(AsFormType::CLASS, arguments))
                .collect(),
            ..Attributes::default()
        });
        if is_contact {
            declared = declared
                .body("getPhone", Body::rust(|this, _| this.get("phone")))
                .body(
                    "setPhone",
                    Body::rust(|this, arguments| {
                        this.set("phone", arguments.first().cloned().unwrap_or_default())?;
                        Ok(Value::Null)
                    }),
                );
        }
        if class.is_abstract {
            declared = declared.abstract_class();
        }
        classes::declare(declared, &[]);
    }
});

/// Declares the classes that the forms of `DataClassFormIntegrationTest`
/// use: PHP's autoloader.
pub fn load() {
    LazyLock::force(&DECLARED);
}
