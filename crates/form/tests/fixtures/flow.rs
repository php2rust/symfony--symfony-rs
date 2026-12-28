//! Port of the form flow fixtures: Tests/Fixtures/Flow/Data/*.php,
//! Step/*.php, Extension/UserSignUpTypeExtension.php, UserSignUpType.php,
//! UserSignUpNavigatorType.php, OrderType.php, LastStepSkippedType.php,
//! FirstStepSkippedType.php, GroupingStepsFlowType.php, NestedStepsFlowType.php
//! and SkippedParentStepsFlowType.php.
//!
//! Upstream: symfony/form Tests/Fixtures/Flow/Data/Contact.php Tests/Fixtures/Flow/Data/Order.php Tests/Fixtures/Flow/Data/UserSignUp.php Tests/Fixtures/Flow/Step/ContactType.php Tests/Fixtures/Flow/Step/UserSignUpAccountType.php Tests/Fixtures/Flow/Step/UserSignUpPersonalType.php Tests/Fixtures/Flow/Step/UserSignUpProfessionalType.php Tests/Fixtures/Flow/Extension/UserSignUpTypeExtension.php Tests/Fixtures/Flow/UserSignUpType.php Tests/Fixtures/Flow/UserSignUpNavigatorType.php Tests/Fixtures/Flow/OrderType.php Tests/Fixtures/Flow/LastStepSkippedType.php Tests/Fixtures/Flow/FirstStepSkippedType.php Tests/Fixtures/Flow/GroupingStepsFlowType.php Tests/Fixtures/Flow/NestedStepsFlowType.php Tests/Fixtures/Flow/SkippedParentStepsFlowType.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    checkbox_type, choice_type, email_type, form_type, password_type, text_type,
};
use php2rs_rustfony_form::flow::data_storage::{DataStorageObject, InMemoryDataStorage};
use php2rs_rustfony_form::flow::form_flow_builder::FormFlowBuilder;
use php2rs_rustfony_form::flow::types::{
    ABSTRACT_FLOW_TYPE, form_flow_type, navigator_flow_type, next_flow_type,
};
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_type_info::class_table;
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

/// The namespace of the flow fixtures.
macro_rules! flow_class {
    ($class:literal) => {
        concat!("Symfony\\Component\\Form\\Tests\\Fixtures\\Flow\\", $class)
    };
}

/// `Contact::class`.
pub const CONTACT: &str = flow_class!("Data\\Contact");
/// `Order::class`.
pub const ORDER: &str = flow_class!("Data\\Order");
/// `UserSignUp::class`.
pub const USER_SIGN_UP: &str = flow_class!("Data\\UserSignUp");

/// A property: `public ?string $name = null`.
fn nullable_string(name: &str) -> PropertyInfo {
    PropertyInfo::new(name)
        .typed("?string")
        .default_value(Value::Null)
}

static CONTACT_CLASS: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(CONTACT).property(nullable_string("name")));

static ORDER_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(ORDER)
        .property(
            PropertyInfo::new("currentStep")
                .typed("string")
                .default_value(Value::from("")),
        )
        .property(PropertyInfo::new("buyer").typed(CONTACT))
        .property(PropertyInfo::new("recipient").typed(CONTACT))
});

static USER_SIGN_UP_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(USER_SIGN_UP)
        // personal step
        .property(nullable_string("firstName"))
        .property(nullable_string("lastName"))
        .property(
            PropertyInfo::new("worker")
                .typed("bool")
                .default_value(Value::Bool(false)),
        )
        // professional step
        .property(nullable_string("company"))
        .property(nullable_string("role"))
        // account step
        .property(nullable_string("email"))
        .property(nullable_string("password"))
        .property(
            PropertyInfo::new("currentStep")
                .typed("string")
                .default_value(Value::from("")),
        )
});

/// An object of a data class: public properties only.
#[derive(Debug)]
pub struct Data {
    info: &'static ClassInfo,
    store: PropertyStore,
}

impl Data {
    fn object(info: &'static ClassInfo) -> Value {
        Value::new_object(Self {
            info,
            store: PropertyStore::new(info),
        })
    }

    /// `new Contact()`.
    pub fn contact() -> Value {
        Self::object(&CONTACT_CLASS)
    }

    /// `new Order()`.
    pub fn order() -> Value {
        let order = Self::object(&ORDER_CLASS);
        set(&order, "buyer", Self::contact());
        set(&order, "recipient", Self::contact());
        order
    }

    /// `new UserSignUp()`.
    pub fn user_sign_up() -> Value {
        Self::object(&USER_SIGN_UP_CLASS)
    }
}

/// `$object->$name = $value`.
pub fn set(object: &Value, name: &str, value: impl Into<Value>) {
    if let Some(store) = object.as_object().and_then(|o| o.property_store()) {
        store.set(name, value.into());
    }
}

impl PhpObject for Data {
    /// `clone $data`: a shallow copy.
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let store = PropertyStore::new(self.info);
        for (key, value) in self.store.to_array().iter() {
            if let Key::Str(name) = key {
                store.set_bytes(name.as_bytes(), value.clone());
            }
        }
        Ok(php2rs_compatibility_tools::value::value::new_object(Self {
            info: self.info,
            store,
        }))
    }

    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `#[Assert\$constraint(...)]`.
fn constraint(name: &str, groups: Option<&str>) -> Attribute {
    let attribute = Attribute::new(&format!(
        "Symfony\\Component\\Validator\\Constraints\\{name}"
    ));
    match groups {
        Some(group) => attribute.named(
            "groups",
            Argument::Value(Value::Array(PhpArray::list([Value::from(group)]))),
        ),
        None => attribute,
    }
}

/// The validator attributes of the data classes.
fn declare_attributes() {
    attribute::declare(
        CONTACT,
        ClassAttributes {
            properties: vec![("name".to_owned(), vec![constraint("NotBlank", None)])],
            ..ClassAttributes::default()
        },
    );
    let length = |group: &str| {
        constraint("Length", Some(group)).named("min", Argument::Value(Value::Int(3)))
    };
    attribute::declare(
        USER_SIGN_UP,
        ClassAttributes {
            properties: vec![
                (
                    "firstName".to_owned(),
                    vec![constraint("NotBlank", Some("personal")), length("personal")],
                ),
                (
                    "company".to_owned(),
                    vec![
                        constraint("NotBlank", Some("professional")),
                        length("professional"),
                    ],
                ),
                (
                    "email".to_owned(),
                    vec![
                        constraint("NotBlank", Some("account")),
                        constraint("Email", Some("account")),
                    ],
                ),
                (
                    "password".to_owned(),
                    vec![
                        constraint("NotBlank", Some("account")),
                        constraint("PasswordStrength", Some("account")),
                    ],
                ),
            ],
            ..ClassAttributes::default()
        },
    );
}

/// `$options[$name]`.
fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// A step type: `AbstractType` with `buildForm()` and default options.
macro_rules! step_type {
    ($name:ident, $class:expr, |$builder:ident| $build:block, [$(($key:literal, $value:expr)),*]) => {
        #[doc = concat!("`", stringify!($name), "`.")]
        #[derive(Debug, Default, Clone, Copy)]
        pub struct $name;

        impl $name {
            pub const CLASS: &'static str = $class;
        }

        impl FormTypeInterface for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn build_form(
                &self,
                $builder: &dyn FormBuilderInterface,
                _options: &PhpArray,
            ) -> Result<(), Error> {
                $build
                Ok(())
            }

            fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
                $(resolver.set_default($key, $value).map_err(|e| resolver_error(&e))?;)*
                Ok(())
            }

            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}

fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

step_type!(
    ContactType,
    flow_class!("Step\\ContactType"),
    |builder| {
        builder.add("name".into(), Some(text_type::CLASS), PhpArray::new())?;
    },
    [("data_class", CONTACT)]
);

step_type!(
    UserSignUpAccountType,
    flow_class!("Step\\UserSignUpAccountType"),
    |builder| {
        builder.add("email".into(), Some(email_type::CLASS), PhpArray::new())?;
        builder.add(
            "password".into(),
            Some(password_type::CLASS),
            PhpArray::new(),
        )?;
    },
    [("inherit_data", true)]
);

step_type!(
    UserSignUpPersonalType,
    flow_class!("Step\\UserSignUpPersonalType"),
    |builder| {
        builder.add("firstName".into(), Some(text_type::CLASS), PhpArray::new())?;
        builder.add("lastName".into(), Some(text_type::CLASS), PhpArray::new())?;
        builder.add(
            "worker".into(),
            Some(checkbox_type::CLASS),
            arr!["required" => false],
        )?;
    },
    [("inherit_data", true)]
);

step_type!(
    UserSignUpProfessionalType,
    flow_class!("Step\\UserSignUpProfessionalType"),
    |builder| {
        builder.add("company".into(), None, PhpArray::new())?;
        builder.add(
            "role".into(),
            Some(choice_type::CLASS),
            arr![
                "choices" => arr![
                    "Product Manager" => "ROLE_MANAGER",
                    "Developer" => "ROLE_DEVELOPER",
                    "Designer" => "ROLE_DESIGNER",
                ],
            ],
        )?;
    },
    [("inherit_data", true)]
);

/// `UserSignUpNavigatorType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UserSignUpNavigatorType;

impl UserSignUpNavigatorType {
    pub const CLASS: &'static str = flow_class!("UserSignUpNavigatorType");
}

impl FormTypeInterface for UserSignUpNavigatorType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(
            "skip".into(),
            Some(next_flow_type::CLASS),
            arr![
                "clear_submission" => true,
                "include_if" => list!["professional"],
            ],
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("with_reset", true)
            .map_err(|e| resolver_error(&e))?;
        Ok(())
    }

    fn get_parent(&self) -> Option<String> {
        Some(navigator_flow_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A flow type: `AbstractFlowType` with `buildFormFlow()` and default
/// options.
macro_rules! flow_type {
    ($name:ident, $class:expr, |$builder:ident, $options:ident| $build:block, $configure:expr) => {
        #[doc = concat!("`", stringify!($name), "`.")]
        #[derive(Debug, Default, Clone, Copy)]
        pub struct $name;

        impl $name {
            pub const CLASS: &'static str = $class;
        }

        impl FormTypeInterface for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn build_form(
                &self,
                builder: &dyn FormBuilderInterface,
                $options: &PhpArray,
            ) -> Result<(), Error> {
                let $builder = FormFlowBuilder::expect(builder, ABSTRACT_FLOW_TYPE)?;
                $build
                Ok(())
            }

            fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
                let configure: fn(&OptionsResolver) -> Result<(), symfony_options_resolver::exception::Error> = $configure;
                configure(resolver).map_err(|e| resolver_error(&e))
            }

            fn get_parent(&self) -> Option<String> {
                Some(form_flow_type::CLASS.to_owned())
            }

            fn is_flow_type(&self) -> bool {
                true
            }

            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}

flow_type!(
    UserSignUpType,
    flow_class!("UserSignUpType"),
    |builder, options| {
        let skip = if option(options, "data_class").is_truthy() {
            Callable::new(|arguments| {
                let data = arguments.first().cloned().unwrap_or(Value::Null);
                Ok(Value::Bool(
                    !crate::common::property(&data, "worker").is_truthy(),
                ))
            })
        } else {
            Callable::new(|arguments| {
                let worker = match arguments.first() {
                    Some(Value::Array(data)) => option(data, "worker"),
                    _ => Value::Null,
                };
                Ok(Value::Bool(!worker.is_truthy()))
            })
        };

        builder.add_step(
            "personal",
            Some(UserSignUpPersonalType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add_step(
            "professional",
            Some(UserSignUpProfessionalType::CLASS),
            PhpArray::new(),
            Some(skip),
            0,
        )?;
        builder.add_step(
            "account",
            Some(UserSignUpAccountType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add(
            "navigator".into(),
            Some(UserSignUpNavigatorType::CLASS),
            PhpArray::new(),
        )?;
    },
    |resolver| {
        resolver.set_defaults([
            ("data_class", DefaultValue::from(USER_SIGN_UP)),
            (
                "data_storage",
                DefaultValue::from(DataStorageObject::value(Arc::new(
                    InMemoryDataStorage::new("user_sign_up"),
                ))),
            ),
            ("step_property_path", DefaultValue::from("currentStep")),
        ])?;
        Ok(())
    }
);

flow_type!(
    OrderType,
    flow_class!("OrderType"),
    |builder, _options| {
        builder.add_step("buyer", Some(ContactType::CLASS), PhpArray::new(), None, 0)?;
        builder.add_step(
            "recipient",
            Some(ContactType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add(
            "navigator".into(),
            Some(navigator_flow_type::CLASS),
            PhpArray::new(),
        )?;
    },
    |resolver| {
        resolver.set_defaults([
            ("data_class", DefaultValue::from(ORDER)),
            ("step_property_path", DefaultValue::from("currentStep")),
        ])?;
        Ok(())
    }
);

flow_type!(
    LastStepSkippedType,
    flow_class!("LastStepSkippedType"),
    |builder, _options| {
        builder.add_step("step1", Some(text_type::CLASS), PhpArray::new(), None, 0)?;
        builder.add_step(
            "step2",
            Some(form_type::CLASS),
            PhpArray::new(),
            Some(Callable::new(|_| Ok(Value::Bool(true)))),
            0,
        )?;
        builder.add(
            "navigator".into(),
            Some(navigator_flow_type::CLASS),
            arr!["with_reset" => true],
        )?;
    },
    |resolver| {
        resolver.set_defaults([
            ("data_class", DefaultValue::from(Value::Null)),
            ("step_property_path", DefaultValue::from("[currentStep]")),
        ])?;
        Ok(())
    }
);

/// `static fn () => $skipped`.
#[expect(clippy::unnecessary_wraps, reason = "the type of the `skip` argument")]
fn skip(skipped: bool) -> Option<Callable> {
    Some(Callable::new(move |_| Ok(Value::Bool(skipped))))
}

/// `$data[$name] ?? null` of a skip closure.
fn data_item(arguments: &[Value], name: &str) -> Value {
    match arguments.first() {
        Some(Value::Array(data)) => option(data, name),
        _ => Value::Null,
    }
}

/// Adds the default navigator.
fn add_navigator(builder: &FormFlowBuilder, options: PhpArray) -> Result<(), Error> {
    builder
        .add(
            "navigator".into(),
            Some(navigator_flow_type::CLASS),
            options,
        )
        .map(|_| ())
}

/// The options of a flow over an array, with a memory storage.
fn set_array_flow_defaults(
    resolver: &OptionsResolver,
    storage: &str,
) -> Result<(), symfony_options_resolver::exception::Error> {
    resolver
        .set_defaults([
            ("data_class", DefaultValue::from(Value::Null)),
            (
                "data_storage",
                DefaultValue::from(DataStorageObject::value(Arc::new(
                    InMemoryDataStorage::new(storage),
                ))),
            ),
            ("step_property_path", DefaultValue::from("[currentStep]")),
        ])
        .map(|_| ())
}

flow_type!(
    FirstStepSkippedType,
    flow_class!("FirstStepSkippedType"),
    |builder, _options| {
        let text = Some(text_type::CLASS);
        builder.add_step("step1", text, PhpArray::new(), skip(true), 0)?;
        builder.add_step("step2", text, PhpArray::new(), None, 0)?;
        builder.add_step("step3", text, PhpArray::new(), None, 0)?;
        add_navigator(builder, PhpArray::new())?;
    },
    |resolver| {
        resolver.set_defaults([
            ("data_class", DefaultValue::from(Value::Null)),
            ("step_property_path", DefaultValue::from("[currentStep]")),
        ])?;
        Ok(())
    }
);

// a(group) => [a1, a2], b, c(group) => [c1].
flow_type!(
    GroupingStepsFlowType,
    flow_class!("GroupingStepsFlowType"),
    |builder, _options| {
        let text = Some(text_type::CLASS);
        let a = builder.create_step_group("a")?;
        a.add_step("a1", text, PhpArray::new(), None, 0)?;
        a.add_step("a2", text, PhpArray::new(), None, 0)?;
        builder.add_step_builder(a);
        builder.add_step("b", text, PhpArray::new(), None, 0)?;
        let c = builder.create_step_group("c")?;
        c.add_step("c1", text, PhpArray::new(), None, 0)?;
        builder.add_step_builder(c);
        add_navigator(builder, arr!["with_reset" => true])?;
    },
    |resolver| set_array_flow_defaults(resolver, "group_steps_flow")
);

flow_type!(
    NestedStepsFlowType,
    flow_class!("NestedStepsFlowType"),
    |builder, _options| {
        let text = Some(text_type::CLASS);
        let a = builder.create_step_group("stepA")?;
        for name in ["stepA1", "stepA2", "stepA3"] {
            a.add_step(name, text, PhpArray::new(), None, 0)?;
        }
        builder.add_step_builder(a);

        let b = builder.create_step(
            "stepB",
            Some(choice_type::CLASS),
            arr!["choices" => arr!["SkipB1" => 1, "SkipB2" => 2]],
        );
        let b1 = builder.create_step("stepB1", None, PhpArray::new());
        b1.set_skip(Some(Callable::new(|arguments| {
            Ok(Value::Bool(
                php2rs_compatibility_tools::value::compare::loose_equals(
                    &Value::Int(1),
                    &data_item(arguments, "stepB"),
                ),
            ))
        })))?;
        b1.add_step("stepB11", text, PhpArray::new(), None, 0)?;
        b1.add_step("stepB12", text, PhpArray::new(), None, 0)?;
        b.add_step_builder(b1)?;
        b.add_step("stepB2", text, PhpArray::new(), None, 0)?;
        builder.add_step_builder(b);

        builder.add_step("stepC", text, PhpArray::new(), None, 0)?;
        add_navigator(builder, arr!["with_reset" => true])?;
    },
    |resolver| set_array_flow_defaults(resolver, "nested_steps_flow")
);

// intro, p(skipped) => [p1, p2(skip => false)], g(group, skipped) => [g1], q.
flow_type!(
    SkippedParentStepsFlowType,
    flow_class!("SkippedParentStepsFlowType"),
    |builder, _options| {
        let text = Some(text_type::CLASS);
        let skip_intro = Callable::new(|arguments| {
            Ok(Value::Bool(data_item(arguments, "skipIntro").is_truthy()))
        });
        builder.add_step("intro", text, PhpArray::new(), Some(skip_intro), 0)?;

        let p = builder.create_step("p", text, PhpArray::new());
        p.set_skip(skip(true))?;
        p.add_step("p1", text, PhpArray::new(), None, 0)?;
        p.add_step("p2", text, PhpArray::new(), skip(false), 0)?;
        builder.add_step_builder(p);

        let g = builder.create_step_group("g")?;
        g.set_skip(skip(true))?;
        g.add_step("g1", text, PhpArray::new(), None, 0)?;
        builder.add_step_builder(g);

        builder.add_step("q", text, PhpArray::new(), None, 0)?;
        add_navigator(builder, PhpArray::new())?;
    },
    |resolver| set_array_flow_defaults(resolver, "skipped_parent_steps_flow")
);

/// `UserSignUpTypeExtension`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UserSignUpTypeExtension;

impl FormTypeExtensionInterface for UserSignUpTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![UserSignUpType::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let builder =
            FormFlowBuilder::expect(builder, flow_class!("Extension\\UserSignUpTypeExtension"))?;

        builder.add_step(
            "first",
            Some(form_type::CLASS),
            arr!["mapped" => false],
            None,
            1,
        )?;
        builder.add_step(
            "last",
            Some(form_type::CLASS),
            arr!["mapped" => false],
            None,
            0,
        )?;
        Ok(())
    }

    fn class(&self) -> &'static str {
        flow_class!("Extension\\UserSignUpTypeExtension")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares the data classes, their validator attributes and the types.
pub fn register() {
    for info in [&*CONTACT_CLASS, &*ORDER_CLASS, &*USER_SIGN_UP_CLASS] {
        if class_table::get(&info.name).is_none() {
            class_table::declare_class(info.clone());
        }
    }
    php2rs_rustfony_form::php::register_class(CONTACT, Data::contact);
    php2rs_rustfony_form::php::register_class(ORDER, Data::order);
    php2rs_rustfony_form::php::register_class(USER_SIGN_UP, Data::user_sign_up);
    declare_attributes();

    register_type(ContactType::CLASS, || Arc::new(ContactType));
    register_type(UserSignUpAccountType::CLASS, || {
        Arc::new(UserSignUpAccountType)
    });
    register_type(UserSignUpPersonalType::CLASS, || {
        Arc::new(UserSignUpPersonalType)
    });
    register_type(UserSignUpProfessionalType::CLASS, || {
        Arc::new(UserSignUpProfessionalType)
    });
    register_type(UserSignUpNavigatorType::CLASS, || {
        Arc::new(UserSignUpNavigatorType)
    });
    register_type(UserSignUpType::CLASS, || Arc::new(UserSignUpType));
    register_type(OrderType::CLASS, || Arc::new(OrderType));
    register_type(LastStepSkippedType::CLASS, || Arc::new(LastStepSkippedType));
    register_type(FirstStepSkippedType::CLASS, || {
        Arc::new(FirstStepSkippedType)
    });
    register_type(GroupingStepsFlowType::CLASS, || {
        Arc::new(GroupingStepsFlowType)
    });
    register_type(NestedStepsFlowType::CLASS, || Arc::new(NestedStepsFlowType));
    register_type(SkippedParentStepsFlowType::CLASS, || {
        Arc::new(SkippedParentStepsFlowType)
    });
}
