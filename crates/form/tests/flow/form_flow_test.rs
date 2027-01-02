//! Port of Flow/FormFlowTest.php.
//!
//! Upstream: symfony/form Tests/Flow/FormFlowTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::text_type;
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::flow::button_flow::ButtonFlow;
use php2rs_rustfony_form::flow::data_storage::{
    DataStorageInterface, DataStorageObject, DataStorageRef, InMemoryDataStorage,
};
use php2rs_rustfony_form::flow::form_flow::FormFlow;
use php2rs_rustfony_form::flow::form_flow_builder::FormFlowBuilder;
use php2rs_rustfony_form::flow::form_flow_cursor::FormFlowCursor;
use php2rs_rustfony_form::flow::types::{
    form_flow_type, next_flow_type, previous_flow_type, reset_flow_type,
};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_error::FormError;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{FormRef, form_of};
use php2rs_rustfony_form::forms;
use symfony_php_classes::UserClass;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use symfony_validator::mapping::loader::AttributeLoader;
use symfony_validator::validation;

use crate::common::{assert_exception, property};
use crate::fixtures::classes;
use crate::fixtures::flow::{
    self, Data, FirstStepSkippedType, GroupingStepsFlowType, LastStepSkippedType,
    NestedStepsFlowType, OrderType, SkippedParentStepsFlowType, UserSignUpType,
    UserSignUpTypeExtension, set,
};

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `setUp()`: a factory with the validator extension over the attribute
/// loader.
fn set_up() -> Result<FormFactoryRef> {
    flow::register();
    let metadata_factory: Arc<dyn MetadataFactoryInterface> = Arc::new(
        LazyLoadingMetadataFactory::new(Some(Arc::new(AttributeLoader::default()))),
    );
    let mut builder = validation::create_validator_builder();
    builder.set_metadata_factory(metadata_factory)?;
    let validator = builder.get_validator();

    let mut factory = forms::create_form_factory_builder();
    factory.add_extension(Arc::new(validator_extension(validator, None, None, None)?));
    Ok(factory.get_form_factory())
}

/// The flow a form is.
#[track_caller]
fn flow(form: &FormRef) -> &FormFlow {
    FormFlow::of(form).unwrap_or_else(|| panic!("{} is not a flow", form.class()))
}

/// The button flow a form is.
#[track_caller]
fn button(form: &FormRef) -> &ButtonFlow {
    ButtonFlow::of(form).unwrap_or_else(|| panic!("{} is not a button flow", form.class()))
}

/// `$flow->getClickedButton()`, which is not null.
#[track_caller]
fn clicked(form: &FormRef) -> FormRef {
    form.get_clicked_button()
        .unwrap_or_else(|| panic!("no clicked button"))
}

/// `$flow->getCursor()->getCurrentStep()`.
fn current_step(form: &FormRef) -> String {
    flow(form).get_cursor().get_current_step().to_owned()
}

/// `$factory->create(UserSignUpType::class, $data, $options)`.
fn create(
    factory: &FormFactoryRef,
    type_: &str,
    data: Value,
    options: PhpArray,
) -> Result<FormRef> {
    Ok(factory.create(type_, data, options)?)
}

/// `new InMemoryDataStorage('user_sign_up')` holding `$data`.
fn storage_with(data: &Value) -> Result<DataStorageRef> {
    let storage: DataStorageRef = Arc::new(InMemoryDataStorage::new("user_sign_up"));
    storage.save(data)?;
    Ok(storage)
}

/// `['data_storage' => $dataStorage]`.
fn with_storage(storage: &DataStorageRef) -> PhpArray {
    arr!["data_storage" => DataStorageObject::value(Arc::clone(storage))]
}

/// `assertSame($expected, $actual)` on objects.
#[track_caller]
fn assert_same_object(expected: &Value, actual: &Value) {
    assert!(expected.identical(actual), "{expected:?} is not {actual:?}");
}

/// `$data->$name` as a string.
fn string_property(data: &Value, name: &str) -> Value {
    property(data, name)
}

/// The user sign-up of a worker, in a step.
fn worker(first_name: &str, current_step: &str) -> Value {
    let data = Data::user_sign_up();
    set(&data, "firstName", first_name);
    set(&data, "lastName", "Doe");
    set(&data, "worker", true);
    set(&data, "currentStep", current_step);
    data
}

/// `assertSame($message, $errors->current()->getMessage())`.
#[track_caller]
fn assert_first_error(message: &str, form: &FormRef) -> Result {
    let errors = form.get_errors(true, true)?;
    let first = errors.iter().next().and_then(|item| item.error().cloned());
    assert_eq!(Some(message), first.as_ref().map(|e| e.get_message()));
    Ok(())
}

#[test]
fn testFlowConfig() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;
    let config = flow(&form).flow_config();

    let data = php2rs_rustfony_form::form_config_interface::FormConfigInterface::get_data(config);
    assert_eq!(
        Some(flow::USER_SIGN_UP),
        data.as_object().map(|o| o.class().to_owned()).as_deref()
    );
    let initial_options = config.get_initial_options();
    assert_eq!(1, initial_options.len());
    assert!(
        initial_options
            .get(&Key::from("data"))
            .is_some_and(|d| d.identical(&data))
    );
    assert_eq!(3, config.get_steps().len());
    assert!(config.has_step("personal"));
    assert!(config.has_step("professional"));
    assert!(config.has_step("account"));
    Ok(())
}

#[test]
fn testFlowCursor() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;
    let cursor = flow(&form).get_cursor();

    assert_eq!("personal", cursor.get_current_step());
    assert!(cursor.is_first_step()?);
    assert!(!cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step()?);
    assert_eq!(None, cursor.get_previous_step());
    assert_eq!(Some("professional"), cursor.get_next_step().as_deref());
    assert_eq!("account", cursor.get_last_step()?);
    assert_eq!(
        ["personal", "professional", "account"].as_slice(),
        cursor.get_steps()
    );
    assert_eq!(0, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(!cursor.can_move_back()?);
    assert!(cursor.can_move_next());

    let cursor = cursor.with_current_step("professional")?;

    assert_eq!("professional", cursor.get_current_step());
    assert!(!cursor.is_first_step()?);
    assert!(!cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step()?);
    assert_eq!(Some("personal"), cursor.get_previous_step().as_deref());
    assert_eq!(Some("account"), cursor.get_next_step().as_deref());
    assert_eq!("account", cursor.get_last_step()?);
    assert_eq!(1, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(cursor.can_move_back()?);
    assert!(cursor.can_move_next());

    let cursor = cursor.with_current_step("account")?;

    assert_eq!("account", cursor.get_current_step());
    assert!(!cursor.is_first_step()?);
    assert!(cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step()?);
    assert_eq!(Some("professional"), cursor.get_previous_step().as_deref());
    assert_eq!(None, cursor.get_next_step());
    assert_eq!("account", cursor.get_last_step()?);
    assert_eq!(2, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(cursor.can_move_back()?);
    assert!(!cursor.can_move_next());
    Ok(())
}

/// A step's view vars.
#[derive(Debug, Clone, Default)]
#[expect(clippy::struct_excessive_bools, reason = "the keys of the vars")]
struct StepVars {
    name: &'static str,
    level: i64,
    index: i64,
    position: i64,
    before: bool,
    current: bool,
    current_descendant: bool,
    after: bool,
    /// `can_be_skipped` and `is_skipped`.
    skipped: bool,
    group: bool,
    /// `children` and `visible_children`.
    children: Vec<Self>,
}

impl StepVars {
    fn array(&self) -> PhpArray {
        let mut children = PhpArray::new();
        for child in &self.children {
            children.insert(child.name, Value::Array(child.array()));
        }
        arr![
            "name" => self.name,
            "level" => self.level,
            "index" => self.index,
            "position" => self.position,
            "is_before_current_step" => self.before,
            "is_current_step" => self.current,
            "has_current_step_descendant" => self.current_descendant,
            "is_after_current_step" => self.after,
            "can_be_skipped" => self.skipped,
            "is_skipped" => self.skipped,
            "is_group" => self.group,
            "children" => children.clone(),
            "visible_children" => children,
        ]
    }
}

/// `$view->vars[$var]` as an array.
fn var_array(vars: &PhpArray, var: &str) -> PhpArray {
    match vars.get(&Key::from(var)) {
        Some(Value::Array(array)) => array.clone(),
        other => panic!("{var} is {other:?}"),
    }
}

#[test]
fn testFlowViewVars() -> Result {
    let factory = set_up()?;
    let view = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?
    .create_view(None)?;
    let vars = view.vars();

    assert!(vars.contains_key(&Key::from("steps")));
    assert!(vars.contains_key(&Key::from("visible_steps")));

    let steps = var_array(&vars, "steps");
    let visible_steps = var_array(&vars, "visible_steps");
    assert_eq!(3, steps.len());
    assert_eq!(2, visible_steps.len());

    assert!(steps.contains_key(&Key::from("personal")));
    assert!(steps.contains_key(&Key::from("professional")));
    assert!(steps.contains_key(&Key::from("account")));
    assert!(visible_steps.contains_key(&Key::from("personal")));
    assert!(visible_steps.contains_key(&Key::from("account")));

    let personal = StepVars {
        name: "personal",
        position: 1,
        current: true,
        ..StepVars::default()
    }
    .array();
    let professional = StepVars {
        name: "professional",
        index: 1,
        position: -1,
        after: true,
        skipped: true,
        ..StepVars::default()
    }
    .array();
    let account = StepVars {
        name: "account",
        index: 2,
        position: 2,
        after: true,
        ..StepVars::default()
    }
    .array();

    let get = |array: &PhpArray, key: &str| var_array(array, key);
    crate::common::assert_same(&personal, &get(&steps, "personal"));
    crate::common::assert_same(&professional, &get(&steps, "professional"));
    crate::common::assert_same(&account, &get(&steps, "account"));
    crate::common::assert_same(&personal, &get(&visible_steps, "personal"));
    crate::common::assert_same(&account, &get(&visible_steps, "account"));
    Ok(())
}

#[test]
#[expect(clippy::too_many_lines, reason = "the upstream test")]
fn testWholeStepsFlow() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data.clone(),
        PhpArray::new(),
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("personal"));
    assert!(form.has("navigator"));

    let step_form = form.get("personal")?;
    assert_eq!(3, step_form.count());
    assert!(step_form.has("firstName"));
    assert!(step_form.has("lastName"));
    assert!(step_form.has("worker"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(2, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("next"));

    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "John", "lastName" => "Doe", "worker" => "1"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    let form = flow(&form).get_step_form()?;

    assert_eq!(Value::from("professional"), property(&data, "currentStep"));
    assert_eq!("professional", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("professional"));
    assert!(form.has("navigator"));

    let step_form = form.get("professional")?;
    assert_eq!(2, step_form.count());
    assert!(step_form.has("company"));
    assert!(step_form.has("role"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(4, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("previous"));
    assert!(navigator_form.has("skip"));
    assert!(navigator_form.has("next"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    let form = flow(&form).get_step_form()?;

    let data = form.get_view_data()?;
    assert_eq!(Value::from("account"), property(&data, "currentStep"));
    assert_eq!("account", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("account"));
    assert!(form.has("navigator"));

    let step_form = form.get("account")?;
    assert_eq!(2, step_form.count());
    assert!(step_form.has("email"));
    assert!(step_form.has("password"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(3, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("previous"));
    assert!(navigator_form.has("finish"));

    form.submit(
        Value::from(arr![
            "account" => arr!["email" => "john@acme.com", "password" => "eBvU2vBLfSXqf36"],
            "navigator" => arr!["finish" => ""],
        ]),
        true,
    )?;

    assert_eq!("account", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_finish_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    assert_same_object(&data, &form.get_view_data()?);
    assert_eq!(Value::from("John"), string_property(&data, "firstName"));
    assert_eq!(Value::from("Doe"), string_property(&data, "lastName"));
    assert_eq!(Value::Bool(true), property(&data, "worker"));
    assert_eq!(Value::from("Acme"), string_property(&data, "company"));
    assert_eq!(
        Value::from("ROLE_DEVELOPER"),
        string_property(&data, "role")
    );
    assert_eq!(
        Value::from("john@acme.com"),
        string_property(&data, "email")
    );
    assert_eq!(
        Value::from("eBvU2vBLfSXqf36"),
        string_property(&data, "password")
    );
    Ok(())
}

#[test]
fn testPreviousActionWithPurgeSubmission() -> Result {
    let factory = set_up()?;
    let data = worker("John", "professional");
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data.clone(),
        PhpArray::new(),
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["previous" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    assert!(button(&clicked(&form)).is_previous_action());

    let form = flow(&form).get_step_form()?;

    assert_eq!("personal", current_step(&form));
    assert!(
        form.has("personal"),
        "back action should move the flow one step back"
    );
    assert_eq!(
        Value::Null,
        property(&data, "company"),
        "pro step should be silenced on submit"
    );
    assert_eq!(
        Value::Null,
        property(&data, "role"),
        "pro step should be silenced on submit"
    );
    Ok(())
}

#[test]
fn testPreviousActionWithoutPurgeSubmission() -> Result {
    let factory = set_up()?;
    let data = worker("John", "professional");

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data.clone(),
        PhpArray::new(),
    )?;
    // previous action without purge submission
    form.get("navigator")?.add(
        "previous".into(),
        Some(previous_flow_type::CLASS),
        &arr![
            "validate" => false,
            "validation_groups" => false,
            "clear_submission" => false,
            "include_if" => Callable::new(|arguments| {
                arguments
                    .first()
                    .and_then(FormFlowCursor::of)
                    .map_or(Ok(false), |cursor| cursor.can_move_back())
                    .map(Value::Bool)
            })
            .to_value(),
        ],
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["previous" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    assert!(button(&clicked(&form)).is_previous_action());

    let form = flow(&form).get_step_form()?;

    assert_eq!("personal", current_step(&form));
    assert!(
        form.has("personal"),
        "previous action should move the flow one step back"
    );
    assert_eq!(
        Value::from("Acme"),
        property(&data, "company"),
        "pro step should NOT be silenced on submit"
    );
    assert_eq!(
        Value::from("ROLE_DEVELOPER"),
        property(&data, "role"),
        "pro step should NOT be silenced on submit"
    );
    Ok(())
}

#[test]
fn testSkipStepBasedOnData() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));

    form.submit(
        Value::from(arr![
            // worker checkbox was not clicked
            "personal" => arr!["firstName" => "John", "lastName" => "Doe"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    assert!(button(&clicked(&form)).is_next_action());

    let form = flow(&form).get_step_form()?;

    assert!(!form.has("professional"), "pro step should be skipped");
    assert_eq!("account", current_step(&form));
    assert!(form.has("account"));
    Ok(())
}

#[test]
fn testResetAction() -> Result {
    let factory = set_up()?;
    let data_storage = storage_with(&worker("John", "professional"))?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["reset" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    assert!(button(&clicked(&form)).is_reset_action());

    let form = flow(&form).get_step_form()?;
    let data = form.get_view_data()?;

    assert_eq!("personal", current_step(&form));
    assert!(
        form.has("personal"),
        "reset action should move the flow to the initial step"
    );
    assert_eq!(Value::Null, property(&data, "firstName"));
    assert_eq!(Value::Null, property(&data, "lastName"));
    assert_eq!(Value::Bool(false), property(&data, "worker"));
    assert_eq!(Value::Null, property(&data, "company"));
    assert_eq!(Value::Null, property(&data, "role"));
    Ok(())
}

#[test]
fn testResetActionWithoutInitialData() -> Result {
    let factory = set_up()?;
    let data = worker("John", "account");
    set(&data, "company", "Acme");
    let data_storage = storage_with(&data)?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::Null,
        with_storage(&data_storage),
    )?;

    assert_eq!("account", current_step(&form));

    form.submit(
        Value::from(arr![
            "account" => arr![],
            "navigator" => arr!["reset" => ""],
        ]),
        true,
    )?;

    let form = flow(&form).get_step_form()?;
    let data = form.get_data()?;

    assert_eq!("personal", current_step(&form));
    assert!(
        form.has("personal"),
        "reset action should restart the flow from empty data"
    );
    assert_eq!(Value::Null, property(&data, "firstName"));
    assert_eq!(Value::Null, property(&data, "company"));
    assert_eq!(Value::from("personal"), property(&data, "currentStep"));
    assert_eq!(Value::Null, data_storage.load(Value::Null)?);
    Ok(())
}

#[test]
fn testFinishActionWithoutInitialData() -> Result {
    let factory = set_up()?;
    let data = worker("John", "account");
    set(&data, "company", "Acme");
    set(&data, "role", "ROLE_DEVELOPER");
    let data_storage = storage_with(&data)?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::Null,
        with_storage(&data_storage),
    )?;

    form.submit(
        Value::from(arr![
            "account" => arr!["email" => "john@acme.com", "password" => "eBvU2vBLfSXqf36"],
            "navigator" => arr!["finish" => ""],
        ]),
        true,
    )?;

    assert!(flow(&form).is_finished());
    assert_eq!("personal", current_step(&form));

    let data = form.get_data()?;
    assert_eq!(
        Value::from("John"),
        property(&data, "firstName"),
        "the finished data must stay available"
    );
    assert_eq!(Value::from("john@acme.com"), property(&data, "email"));

    let next_flow = flow(&form).get_step_form()?;

    assert!(!Arc::ptr_eq(&form, &next_flow));
    assert_eq!("personal", current_step(&next_flow));
    assert!(!data.identical(&next_flow.get_data()?));
    assert_eq!(Value::Null, property(&next_flow.get_data()?, "firstName"));
    Ok(())
}

#[test]
fn testResetManually() -> Result {
    let factory = set_up()?;
    let data_storage = storage_with(&worker("John", "professional"))?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    assert_eq!("professional", current_step(&form));

    flow(&form).reset()?;

    assert_eq!("personal", current_step(&form));
    Ok(())
}

#[test]
fn testSkipAction() -> Result {
    let factory = set_up()?;
    let data_storage = storage_with(&worker("John", "professional"))?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["skip" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!("skip", clicked_button.get_name());

    let form = flow(&form).get_step_form()?;
    let data = form.get_view_data()?;

    assert_eq!("account", current_step(&form));
    assert!(
        form.has("account"),
        "skip action should move the flow to the next step but skip submitted data and clear"
    );
    assert_eq!(Value::from("John"), property(&data, "firstName"));
    assert_eq!(Value::from("Doe"), property(&data, "lastName"));
    assert_eq!(Value::Bool(true), property(&data, "worker"));
    assert_eq!(Value::Null, property(&data, "company"));
    assert_eq!(Value::Null, property(&data, "role"));
    Ok(())
}

#[test]
fn testTypeExtensionAndStepsPriority() -> Result {
    set_up()?;
    let factory: FormFactoryRef = forms::create_form_factory_builder()
        .add_type_extension(&(Arc::new(UserSignUpTypeExtension) as _))
        .get_form_factory();

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_eq!("first", current_step(&form));
    assert_eq!(
        ["first", "personal", "professional", "account", "last"].as_slice(),
        flow(&form).get_cursor().get_steps()
    );
    Ok(())
}

#[test]
fn testMoveBackToStep() -> Result {
    let factory = set_up()?;
    let data = worker("John", "account");
    set(&data, "company", "Acme");
    set(&data, "role", "ROLE_DEVELOPER");

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data.clone(),
        PhpArray::new(),
    )?;
    form.get("navigator")?.add(
        "back_to_step".into(),
        Some(previous_flow_type::CLASS),
        &arr![
            "validate" => false,
            "validation_groups" => false,
            "clear_submission" => false,
        ],
    )?;

    assert_eq!("account", current_step(&form));

    form.submit(
        Value::from(arr![
            "account" => arr!["email" => "jdoe@acme.com", "password" => "$ecret"],
            "navigator" => arr!["back_to_step" => "personal"],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_previous_action());
    assert_eq!(Value::from("personal"), clicked_button.get_view_data()?);

    let form = flow(&form).get_step_form()?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));
    assert_eq!(Value::from("John"), property(&data, "firstName"));
    assert_eq!(Value::from("Acme"), property(&data, "company"));
    assert_eq!(Value::from("jdoe@acme.com"), property(&data, "email"));
    Ok(())
}

#[test]
fn testMoveManually() -> Result {
    let factory = set_up()?;
    let data_storage = storage_with(&worker("John", "professional"))?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));

    flow(&form).move_previous(None)?;
    let form = flow(&form).new_step_form()?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));

    flow(&form).move_next()?;
    let form = flow(&form).new_step_form()?;

    assert_eq!("professional", current_step(&form));
    assert!(form.has("professional"));
    Ok(())
}

/// `expectException()` and `expectExceptionMessage()`.
#[track_caller]
fn assert_error<T: std::fmt::Debug>(
    class: &str,
    message: &str,
    result: std::result::Result<T, Error>,
) {
    assert_eq!(
        Some(message.to_owned()),
        result.as_ref().err().map(|e| e.message.clone())
    );
    assert_exception(class, result);
}

#[test]
fn testInvalidMovePreviousUntilAheadStep() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "currentStep", "personal");
    let form = create(&factory, UserSignUpType::CLASS, data, PhpArray::new())?;

    assert_error(
        "RuntimeException",
        "Cannot move back to step \"account\" because it is ahead of the current step \"personal\".",
        flow(&form).move_previous(Some("account")),
    );
    Ok(())
}

#[test]
fn testInvalidMovePreviousUntilSkippedStep() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "worker", false);
    set(&data, "currentStep", "account");
    let data_storage = storage_with(&data)?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    assert_error(
        "RuntimeException",
        "Cannot move back to step \"professional\" because it is a skipped step.",
        flow(&form).move_previous(Some("professional")),
    );

    assert_eq!(
        "account",
        current_step(&form),
        "the cursor must not move when the target is skipped"
    );
    assert_eq!(
        Value::from("account"),
        property(&data_storage.load(Value::Null)?, "currentStep"),
        "the storage must not change when the target is skipped"
    );
    Ok(())
}

/// The anonymous `InMemoryDataStorage` subclass of
/// `testMovePreviousToStepSavesOnce()`: it records the saved steps.
#[derive(Debug)]
struct RecordingDataStorage {
    storage: InMemoryDataStorage,
    saved_steps: Mutex<Vec<Value>>,
}

impl DataStorageInterface for RecordingDataStorage {
    fn save(&self, data: &Value) -> std::result::Result<(), Error> {
        self.saved_steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(match data {
                Value::Array(_) => item(data, "currentStep"),
                _ => property(data, "currentStep"),
            });

        self.storage.save(data)
    }

    fn load(&self, default: Value) -> std::result::Result<Value, Error> {
        self.storage.load(default)
    }

    fn clear(&self) -> std::result::Result<(), Error> {
        self.storage.clear()
    }

    fn classes(&self) -> &'static [&'static str] {
        self.storage.classes()
    }
}

#[test]
fn testMovePreviousToStepSavesOnce() -> Result {
    let factory = set_up()?;
    let recording = Arc::new(RecordingDataStorage {
        storage: InMemoryDataStorage::new("user_sign_up"),
        saved_steps: Mutex::default(),
    });

    let data = Data::user_sign_up();
    set(&data, "worker", true);
    set(&data, "currentStep", "account");
    recording.save(&data)?;
    recording
        .saved_steps
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();

    let data_storage: DataStorageRef = recording.clone();
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    flow(&form).move_previous(Some("personal"))?;

    assert_eq!("personal", current_step(&form));
    assert_eq!(
        vec![Value::from("personal")],
        *recording
            .saved_steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        "only the target step must be persisted"
    );
    assert_eq!("personal", current_step(&flow(&form).new_step_form()?));
    Ok(())
}

/// A storage that holds `['currentStep' => $step]`.
fn nested_storage(step: &str) -> Result<DataStorageRef> {
    let storage: DataStorageRef = Arc::new(InMemoryDataStorage::new("nested_steps_flow"));
    storage.save(&Value::from(arr!["currentStep" => step]))?;
    Ok(storage)
}

#[test]
fn testInvalidMovePreviousToGroupStep() -> Result {
    let factory = set_up()?;
    let data_storage = nested_storage("stepC")?;
    let form = create(
        &factory,
        NestedStepsFlowType::CLASS,
        Value::from(PhpArray::new()),
        with_storage(&data_storage),
    )?;

    assert_error(
        "RuntimeException",
        "Cannot move back to step \"stepA\" because it is a group.",
        flow(&form).move_previous(Some("stepA")),
    );

    assert_eq!(
        "stepC",
        current_step(&form),
        "the cursor must not move when the target is a group"
    );
    assert_eq!(
        Value::from("stepC"),
        item(&data_storage.load(Value::Null)?, "currentStep"),
        "the storage must not change when the target is a group"
    );
    Ok(())
}

#[test]
fn testMovePreviousToNestedStepSavesOnce() -> Result {
    let factory = set_up()?;
    let recording = Arc::new(RecordingDataStorage {
        storage: InMemoryDataStorage::new("nested_steps_flow"),
        saved_steps: Mutex::default(),
    });
    recording
        .storage
        .save(&Value::from(arr!["currentStep" => "stepC"]))?;

    let data_storage: DataStorageRef = recording.clone();
    let form = create(
        &factory,
        NestedStepsFlowType::CLASS,
        Value::from(PhpArray::new()),
        with_storage(&data_storage),
    )?;

    flow(&form).move_previous(Some("stepA2"))?;

    assert_eq!("stepA2", current_step(&form));
    assert_eq!(
        vec![Value::from("stepA2")],
        *recording
            .saved_steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        "only the target step must be persisted"
    );
    assert_eq!("stepA2", current_step(&flow(&form).new_step_form()?));
    Ok(())
}

#[test]
fn testInvalidStepForm() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));

    form.submit(
        Value::from(arr![
            // This value should not be blank
            "personal" => arr!["firstName" => "", "lastName" => "Doe"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert!(button(&clicked(&form)).is_next_action());
    assert!(Arc::ptr_eq(&form, &flow(&form).get_step_form()?));
    assert_first_error("This value should not be blank.", &form)
}

#[test]
fn testInvalidStepData() -> Result {
    let factory = set_up()?;
    let form = create(&factory, OrderType::CLASS, Data::order(), PhpArray::new())?;

    form.submit(
        Value::from(arr![
            "buyer" => arr!["name" => ""],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(!form.is_valid()?);
    let errors = form.get("buyer")?.get("name")?.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    assert_eq!(
        Some("This value should not be blank."),
        errors.offset_get(0)?.error().map(|e| e.get_message())
    );
    assert_eq!(1, form.get_errors(true, true)?.count());
    Ok(())
}

#[test]
fn testDataOfOtherStepsIsNotValidated() -> Result {
    let factory = set_up()?;
    let form = create(&factory, OrderType::CLASS, Data::order(), PhpArray::new())?;

    form.submit(
        Value::from(arr![
            "buyer" => arr!["name" => "John"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_valid()?);
    assert_eq!("recipient", current_step(&flow(&form).get_step_form()?));
    Ok(())
}

#[test]
fn testCannotModifyStepConfigAfterFormBuilding() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_error(
        "BadMethodCallException",
        "StepFlowBuilder methods cannot be accessed anymore once the builder is turned into a StepFlowConfigInterface instance.",
        flow(&form)
            .flow_config()
            .get_step("personal")?
            .set_priority(0)
            .map(|_| ()),
    );
    Ok(())
}

#[test]
fn testIgnoreSubmissionIfStepIsMissing() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));

    form.submit(
        Value::from(arr![
            "account" => arr!["firstName" => "", "lastName" => ""],
            "navigator" => arr!["previous" => ""],
        ]),
        true,
    )?;

    assert!(!form.is_submitted());
    Ok(())
}

#[test]
fn testViewVars() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;
    let vars = form.create_view(None)?.vars();

    assert!(
        vars.get(&Key::from("cursor"))
            .and_then(FormFlowCursor::of)
            .is_some()
    );
    let steps = var_array(&vars, "steps");
    assert_eq!(3, steps.len());
    assert_eq!(
        vec![
            Key::from("personal"),
            Key::from("professional"),
            Key::from("account")
        ],
        steps.keys().cloned().collect::<Vec<_>>()
    );
    let step = |name: &str, var: &str| var_array(&steps, name).get(&Key::from(var)).cloned();
    assert_eq!(Some(Value::from("personal")), step("personal", "name"));
    assert_eq!(Some(Value::Bool(true)), step("personal", "is_current_step"));
    assert_eq!(Some(Value::Bool(false)), step("personal", "is_skipped"));
    assert_eq!(
        Some(Value::from("professional")),
        step("professional", "name")
    );
    assert_eq!(
        Some(Value::Bool(false)),
        step("professional", "is_current_step")
    );
    assert_eq!(Some(Value::Bool(true)), step("professional", "is_skipped"));
    assert_eq!(Some(Value::from("account")), step("account", "name"));
    assert_eq!(Some(Value::Bool(false)), step("account", "is_current_step"));
    assert_eq!(Some(Value::Bool(false)), step("account", "is_skipped"));
    Ok(())
}

#[test]
fn testFallbackCurrentStep() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    let data = form.get_view_data()?;

    assert_eq!(
        "personal",
        current_step(&form),
        "The current step should be the first one depending on the step priority"
    );
    assert_eq!(Value::from("personal"), property(&data, "currentStep"));
    Ok(())
}

#[test]
fn testInitialCurrentStep() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "currentStep", "professional");
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data.clone(),
        PhpArray::new(),
    )?;

    assert_eq!(
        "professional",
        current_step(&form),
        "The current step should be the one set in the initial data"
    );
    assert_eq!(Value::from("professional"), property(&data, "currentStep"));
    Ok(())
}

#[test]
fn testCreateWithoutInitialData() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;

    let data = form.get_data()?;

    assert_eq!(
        Some(flow::USER_SIGN_UP),
        data.as_object().map(|o| o.class().to_owned()).as_deref()
    );
    assert_eq!(Value::from("personal"), property(&data, "currentStep"));
    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));
    assert!(
        !flow(&form)
            .flow_config()
            .get_initial_options()
            .contains_key(&Key::from("data"))
    );

    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "John", "lastName" => "Doe", "worker" => "1"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_valid()?);

    let form = flow(&form).get_step_form()?;

    assert_eq!("professional", current_step(&form));
    assert_same_object(&data, &form.get_data()?);
    assert_eq!(Value::from("John"), property(&data, "firstName"));
    Ok(())
}

#[test]
fn testCreateWithoutInitialDataAndWithoutDataClass() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        FirstStepSkippedType::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;

    assert_eq!(
        Value::from(arr!["currentStep" => "step2"]),
        form.get_data()?
    );
    assert_eq!("step2", current_step(&form));
    assert!(form.has("step2"));
    Ok(())
}

#[test]
fn testCreateWithoutInitialDataUsesEmptyDataClosureOnNestedSteps() -> Result {
    let factory = set_up()?;
    let cursor = Arc::new(Mutex::new(None::<FormFlowCursor>));
    let seen = Arc::clone(&cursor);

    let form = create(
        &factory,
        NestedStepsFlowType::CLASS,
        Value::Null,
        arr!["empty_data" => Callable::new(move |arguments| {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = arguments
                .first()
                .and_then(form_of)
                .and_then(|form| FormFlow::of(&form).map(FormFlow::get_cursor));

            Ok(Value::from(arr!["currentStep" => "stepB2"]))
        }).to_value()],
    )?;

    let cursor = cursor
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or("the closure did not get the flow")?;
    assert_eq!(
        "stepA1",
        cursor.get_current_step(),
        "the provisional flow must start on the first step that is not a group"
    );
    assert!(
        cursor.get_steps().iter().any(|step| step == "stepB11"),
        "the provisional cursor must carry the nested steps"
    );
    assert_eq!("stepB2", current_step(&form));
    Ok(())
}

#[test]
fn testCreateWithoutInitialDataUsesEmptyDataClosure() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::Null,
        arr![
            "empty_data" => Callable::new(|arguments| {
                assert!(arguments.first().and_then(form_of).is_some());
                let data = Data::user_sign_up();
                set(&data, "worker", true);

                Ok(data)
            })
            .to_value(),
        ],
    )?;

    let data = form.get_data()?;

    assert!(FormFlow::of(&form).is_some());
    assert_eq!(Value::Bool(true), property(&data, "worker"));
    assert_eq!(Value::from("personal"), property(&data, "currentStep"));
    Ok(())
}

#[test]
fn testCreateWithoutInitialDataClonesEmptyDataObject() -> Result {
    let factory = set_up()?;
    let empty_data = Data::user_sign_up();
    set(&empty_data, "worker", true);

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::Null,
        arr!["empty_data" => empty_data.clone()],
    )?;

    let data = form.get_data()?;

    assert!(!empty_data.identical(&data));
    assert_eq!(Value::Bool(true), property(&data, "worker"));
    assert_eq!(Value::from("personal"), property(&data, "currentStep"));
    assert_eq!(
        Value::from(""),
        property(&empty_data, "currentStep"),
        "The empty_data instance must not be mutated"
    );
    Ok(())
}

#[test]
fn testUnknownStoredStepFallsBackToFirstStep() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "firstName", "John");
    set(&data, "worker", true);
    set(&data, "currentStep", "removed_step");
    let data_storage = storage_with(&data)?;

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        with_storage(&data_storage),
    )?;

    let data = form.get_data()?;

    assert_eq!("personal", current_step(&form));
    assert!(form.has("personal"));
    assert_eq!(
        Value::from("personal"),
        property(&data, "currentStep"),
        "the stored step must be corrected"
    );
    assert_eq!(
        Value::from("John"),
        property(&data, "firstName"),
        "the stored data must be preserved"
    );
    Ok(())
}

#[test]
fn testUnknownInitialStepFallsBackToFirstStep() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::from(arr!["currentStep" => "removed_step"]),
        arr![
            "data_class" => Value::Null,
            "step_property_path" => "[currentStep]",
        ],
    )?;

    assert_eq!("personal", current_step(&form));
    assert_eq!("personal", flow(&form).flow_config().get_initial_step()?);

    flow(&form).reset()?;

    assert_eq!("personal", current_step(&form));
    Ok(())
}

/// `$data[$key]`.
fn item(data: &Value, key: &str) -> Value {
    match data {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "the upstream test")]
fn testFormFlowWithArrayData() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Value::from(PhpArray::new()),
        arr![
            "data_class" => Value::Null,
            "step_property_path" => "[currentStep]",
        ],
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("personal"));
    assert!(form.has("navigator"));

    let step_form = form.get("personal")?;
    assert_eq!(3, step_form.count());
    assert!(step_form.has("firstName"));
    assert!(step_form.has("lastName"));
    assert!(step_form.has("worker"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(2, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("next"));

    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "John", "lastName" => "Doe", "worker" => "1"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert_eq!("personal", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    let form = flow(&form).get_step_form()?;

    let data = form.get_data()?;
    assert_eq!(Value::from("professional"), item(&data, "currentStep"));
    assert_eq!("professional", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("professional"));
    assert!(form.has("navigator"));

    let step_form = form.get("professional")?;
    assert_eq!(2, step_form.count());
    assert!(step_form.has("company"));
    assert!(step_form.has("role"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(4, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("previous"));
    assert!(navigator_form.has("skip"));
    assert!(navigator_form.has("next"));

    form.submit(
        Value::from(arr![
            "professional" => arr!["company" => "Acme", "role" => "ROLE_DEVELOPER"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert_eq!("professional", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    let form = flow(&form).get_step_form()?;

    let data = form.get_data()?;
    assert_eq!(Value::from("account"), item(&data, "currentStep"));
    assert_eq!("account", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("account"));
    assert!(form.has("navigator"));

    let step_form = form.get("account")?;
    assert_eq!(2, step_form.count());
    assert!(step_form.has("email"));
    assert!(step_form.has("password"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(3, navigator_form.count());
    assert!(navigator_form.has("reset"));
    assert!(navigator_form.has("previous"));
    assert!(navigator_form.has("finish"));

    form.submit(
        Value::from(arr![
            "account" => arr!["email" => "john@acme.com", "password" => "eBvU2vBLfSXqf36"],
            "navigator" => arr!["finish" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_finish_action());
    assert_eq!(Some(true), clicked_button.is_clicked());
    assert_eq!("personal", current_step(&form));

    let data = form.get_data()?;
    assert_eq!(Value::from("John"), item(&data, "firstName"));
    assert_eq!(Value::from("Doe"), item(&data, "lastName"));
    assert_eq!(Value::Bool(true), item(&data, "worker"));
    assert_eq!(Value::from("Acme"), item(&data, "company"));
    assert_eq!(Value::from("ROLE_DEVELOPER"), item(&data, "role"));
    assert_eq!(Value::from("john@acme.com"), item(&data, "email"));
    assert_eq!(Value::from("eBvU2vBLfSXqf36"), item(&data, "password"));
    Ok(())
}

#[test]
fn testHandleActionManually() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;

    assert_eq!("personal", current_step(&form));

    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "John", "lastName" => "Doe", "worker" => "1"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    let action_button = clicked(&form);
    assert_eq!("personal", current_step(&form));

    button(&action_button).handle()?;

    assert_eq!("professional", current_step(&form));
    Ok(())
}

#[test]
fn testAddFormErrorOnActionHandling() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        UserSignUpType::CLASS,
        Data::user_sign_up(),
        PhpArray::new(),
    )?;
    form.get("navigator")?.add(
        "next".into(),
        Some(next_flow_type::CLASS),
        &arr![
            "handler" => Callable::new(|arguments| {
                if let Some(flow) = arguments.get(2).and_then(form_of) {
                    flow.add_error(FormError::new("Action error", None, PhpArray::new(), None, Value::Null))?;
                }
                Ok(Value::Null)
            })
            .to_value(),
        ],
    )?;

    assert_eq!("personal", current_step(&form));

    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "John", "lastName" => "Doe"],
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    let action_button = clicked(&form);
    assert_eq!("personal", current_step(&form));

    button(&action_button).handle()?;
    let form = flow(&form).get_step_form()?;
    let errors = form.get_errors(true, true)?;

    assert!(!form.is_valid()?);
    assert_eq!(1, errors.count());
    assert_first_error("Action error", &form)?;
    assert_eq!("personal", current_step(&form));
    Ok(())
}

/// `$flow->getConfig()->getOption('validation_groups')($flow)`.
fn validation_groups(form: &FormRef) -> Result<Value> {
    let option = php2rs_rustfony_form::form_config_interface::FormConfigInterface::get_option(
        flow(form).flow_config(),
        "validation_groups",
        Value::Null,
    );
    let callable = Callable::from_value(&option).ok_or("not a callable")?;
    Ok(callable.call(&[php2rs_rustfony_form::form_interface::form_object(form)])?)
}

#[test]
fn testStepValidationGroups() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "worker", true);
    let form = create(&factory, UserSignUpType::CLASS, data, PhpArray::new())?;

    // Check that validation groups include the current step name
    assert_eq!(
        Value::from(list!["Default", "personal"]),
        validation_groups(&form)?
    );

    // Move to next step
    flow(&form).move_next()?;
    let form = flow(&form).new_step_form()?;

    // Check that validation groups are updated
    assert_eq!(
        Value::from(list!["Default", "professional"]),
        validation_groups(&form)?
    );
    Ok(())
}

#[test]
fn testLastStepSkippedMarkFlowAsFinished() -> Result {
    let factory = set_up()?;
    let form = create(
        &factory,
        LastStepSkippedType::CLASS,
        Value::from(arr!["currentStep" => "step1"]),
        PhpArray::new(),
    )?;

    assert_eq!("step1", current_step(&form));
    assert!(!form.is_submitted());
    assert!(form.get_clicked_button().is_none());
    assert!(form.has("step1"));
    assert!(form.has("navigator"));

    let navigator_form = form.get("navigator")?;
    assert_eq!(2, navigator_form.count());
    assert!(navigator_form.has("next"));
    assert!(navigator_form.has("reset"));

    form.submit(
        Value::from(arr![
            "step1" => "foo",
            "navigator" => arr!["next" => ""],
        ]),
        true,
    )?;

    assert_eq!("step1", current_step(&form));
    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(!flow(&form).is_finished());
    let clicked_button = clicked(&form);
    assert!(button(&clicked_button).is_next_action());
    assert_eq!(Some(true), clicked_button.is_clicked());

    button(&clicked_button).handle()?; // $flow->moveNext() is called internally

    assert!(flow(&form).is_finished());
    assert!(!Arc::ptr_eq(&form, &flow(&form).get_step_form()?));
    assert_eq!(
        Value::from(arr!["currentStep" => "step1", "step1" => "foo"]),
        form.get_data()?
    );
    Ok(())
}

/// `$this->factory->create($type, $data)`.
fn create_flow(type_: &str, data: PhpArray) -> Result<FormRef> {
    create(&set_up()?, type_, Value::from(data), PhpArray::new())
}

/// Submits a step with a button of the navigator, then asserts the step of
/// `$flow->getStepForm()`.
fn go(form: &FormRef, step: &str, data: Value, button: &str, expected: &str) -> Result<FormRef> {
    form.submit(
        Value::from(arr![step => data, "navigator" => arr![button => ""]]),
        true,
    )?;
    let form = flow(form).get_step_form()?;

    assert_eq!(expected, current_step(&form));
    assert!(form.has(expected));
    Ok(form)
}

/// The view vars at a path of names.
#[track_caller]
fn at(vars: &PhpArray, path: &[&str]) -> Value {
    let (last, parents) = path.split_last().expect("a path");
    let mut array = vars.clone();
    for name in parents {
        array = var_array(&array, name);
    }
    array
        .get(&Key::from(*last))
        .cloned()
        .unwrap_or_else(|| panic!("no {path:?}"))
}

/// The keys of an array of the view vars.
fn keys(vars: &PhpArray, path: &[&str]) -> Vec<String> {
    match at(vars, path) {
        Value::Array(array) => array
            .iter()
            .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect(),
        other => panic!("{path:?} is {other:?}"),
    }
}

#[test]
fn testNestedStepsFlowConfig() -> Result {
    let form = create_flow(NestedStepsFlowType::CLASS, PhpArray::new())?;
    let config = flow(&form).flow_config();

    for step in [
        "stepA", "stepA1", "stepA2", "stepA3", "stepB", "stepB1", "stepB11", "stepB12", "stepB2",
        "stepC",
    ] {
        assert!(config.has_step(step), "{step}");
    }
    Ok(())
}

#[test]
fn testNestedStepsFlowNavigation() -> Result {
    let form = create_flow(NestedStepsFlowType::CLASS, PhpArray::new())?;

    // stepA is group, so the initial step is its first child
    assert_eq!("stepA1", current_step(&form));
    assert!(form.has("stepA1"));

    let form = go(&form, "stepA1", Value::from("value1"), "next", "stepA2")?;
    let form = go(&form, "stepA2", Value::from("value2"), "next", "stepA3")?;
    let form = go(&form, "stepA3", Value::from("value3"), "next", "stepB")?;

    // With value 2 (SkipB2), stepB1 is NOT skipped: it's a FormType container
    let form = go(&form, "stepB", Value::from("2"), "next", "stepB1")?;
    let form = go(
        &form,
        "stepB1",
        Value::from(PhpArray::new()),
        "next",
        "stepB11",
    )?;
    let form = go(&form, "stepB11", Value::from("valueB11"), "next", "stepB12")?;
    let form = go(&form, "stepB12", Value::from("valueB12"), "next", "stepB2")?;
    let form = go(&form, "stepB2", Value::from("valueB2"), "next", "stepC")?;
    assert!(flow(&form).get_cursor().is_last_step());

    // Finish the flow
    form.submit(
        Value::from(arr![
            "stepC" => "valueC",
            "navigator" => arr!["finish" => ""],
        ]),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    assert!(flow(&form).is_finished());

    // Verify all data was collected
    let data = form.get_data()?;
    for (step, value) in [
        ("stepA1", Value::from("value1")),
        ("stepA2", Value::from("value2")),
        ("stepA3", Value::from("value3")),
        ("stepB", Value::Int(2)), // ChoiceType converts to int
        ("stepB11", Value::from("valueB11")),
        ("stepB12", Value::from("valueB12")),
        ("stepB2", Value::from("valueB2")),
        ("stepC", Value::from("valueC")),
    ] {
        assert_eq!(value, item(&data, step), "{step}");
    }
    Ok(())
}

#[test]
fn testNestedStepsFlowNavigationWithSkippedParent() -> Result {
    let form = create_flow(NestedStepsFlowType::CLASS, PhpArray::new())?;

    // Navigate quickly to stepB
    let submit = |form: &FormRef, step: &str, data: Value| -> Result<FormRef> {
        form.submit(
            Value::from(arr![step => data, "navigator" => arr!["next" => ""]]),
            true,
        )?;
        Ok(flow(form).get_step_form()?)
    };
    let form = submit(&form, "stepA", Value::from(PhpArray::new()))?;
    let form = submit(&form, "stepA1", Value::from("v1"))?;
    let form = submit(&form, "stepA2", Value::from("v2"))?;
    let form = submit(&form, "stepA3", Value::from("v3"))?;

    assert_eq!("stepB", current_step(&form));

    // stepB1 is skipped via skip func, so its children (stepB11, stepB12) are also skipped
    let form = go(&form, "stepB", Value::from("1"), "next", "stepB2")?;
    let form = go(&form, "stepB2", Value::from("valueB2"), "next", "stepC")?;

    assert!(flow(&form).get_cursor().is_last_step());
    Ok(())
}

#[test]
fn testNestedStepsViewVars() -> Result {
    let form = create_flow(NestedStepsFlowType::CLASS, PhpArray::new())?;
    let vars = form.create_view(None)?.vars();

    assert_eq!(vec!["stepA", "stepB", "stepC"], keys(&vars, &["steps"]));

    // index and position are level-specific
    let a = ["steps", "stepA"].as_slice();
    let b = ["steps", "stepB"].as_slice();
    let c = ["steps", "stepC"].as_slice();
    let b1 = ["steps", "stepB", "children", "stepB1"].as_slice();
    let var = |step: &[&str], name: &str| at(&vars, &[step, &[name]].concat());
    let child = |step: &[&str], child: &str, name: &str| {
        at(&vars, &[step, &["children", child, name]].concat())
    };

    for (index, step, descendant) in [(0, a, true), (1, b, false), (2, c, false)] {
        assert_eq!(Value::Int(index), var(step, "index"));
        assert_eq!(Value::Int(index + 1), var(step, "position"));
        assert_eq!(Value::Bool(false), var(step, "is_skipped"));
        assert_eq!(
            Value::Bool(descendant),
            var(step, "has_current_step_descendant")
        );
    }

    for (step, names) in [
        (a, ["stepA1", "stepA2", "stepA3"].as_slice()),
        (b, &["stepB1", "stepB2"]),
        (b1, &["stepB11", "stepB12"]),
    ] {
        assert_eq!(names, keys(&vars, &[step, &["children"]].concat()));
        for (index, name) in (0..).zip(names) {
            assert_eq!(Value::Int(index), child(step, name, "index"));
            assert_eq!(Value::Int(index + 1), child(step, name, "position"));
            assert_eq!(Value::Bool(false), child(step, name, "is_skipped"));
        }
    }
    Ok(())
}

#[test]
fn testNestedStepsViewVarsWithDeeplyNestedCurrentStep() -> Result {
    // Set current step to a deeply nested child (stepB11)
    let form = create_flow(NestedStepsFlowType::CLASS, arr!["currentStep" => "stepB11"])?;
    let vars = form.create_view(None)?.vars();

    let steps = ["steps"].as_slice();
    let b = ["steps", "stepB", "children"].as_slice();
    let b1 = ["steps", "stepB", "children", "stepB1", "children"].as_slice();
    for (parents, step, var, expected) in [
        // All ancestors should have has_current_step_descendant=true
        (steps, "stepA", "has_current_step_descendant", false),
        (steps, "stepB", "has_current_step_descendant", true),
        (steps, "stepC", "has_current_step_descendant", false),
        (b, "stepB1", "has_current_step_descendant", true),
        (b, "stepB2", "has_current_step_descendant", false),
        // stepB11 should have is_current_step=true
        (b1, "stepB11", "is_current_step", true),
        (b1, "stepB12", "is_current_step", false),
    ] {
        assert_eq!(
            Value::Bool(expected),
            at(&vars, &[parents, &[step, var]].concat()),
            "{step} {var}"
        );
    }
    Ok(())
}

#[test]
fn testGroupViewVars() -> Result {
    let form = create_flow(GroupingStepsFlowType::CLASS, PhpArray::new())?;
    let vars = form.create_view(None)?.vars();

    // Current step is 'a1' (first visitable child of group 'a')
    assert_eq!("a1", current_step(&form));

    // Top-level: a(group), b, c(group)
    let steps = var_array(&vars, "steps");
    assert_eq!(vec!["a", "b", "c"], keys(&vars, &["steps"]));

    // Group 'a': level 0, before current step, has_current_step_descendant (a1 is current)
    let a = StepVars {
        name: "a",
        position: 1,
        before: true,
        current_descendant: true,
        group: true,
        children: vec![
            StepVars {
                name: "a1",
                level: 1,
                position: 1,
                current: true,
                ..StepVars::default()
            },
            StepVars {
                name: "a2",
                level: 1,
                index: 1,
                position: 2,
                after: true,
                ..StepVars::default()
            },
        ],
        ..StepVars::default()
    };
    // Step 'b': level 0, after current step
    let b = StepVars {
        name: "b",
        index: 1,
        position: 2,
        after: true,
        ..StepVars::default()
    };
    // Group 'c': level 0, after current step
    let c = StepVars {
        name: "c",
        index: 2,
        position: 3,
        after: true,
        group: true,
        children: vec![StepVars {
            name: "c1",
            level: 1,
            position: 1,
            after: true,
            ..StepVars::default()
        }],
        ..StepVars::default()
    };
    for step in [a, b, c] {
        crate::common::assert_same(&step.array(), &var_array(&steps, step.name));
    }
    Ok(())
}

#[test]
fn testGroupFirstRootResolvesToFirstChild() -> Result {
    let form = create_flow(GroupingStepsFlowType::CLASS, PhpArray::new())?;

    // 'a' is group, initial step is 'a1' (first child)
    assert_eq!("a1", current_step(&form));
    assert!(form.has("a1"));
    Ok(())
}

/// The grouped flow at step `b`.
fn group_flow_at_b() -> Result<FormRef> {
    let form = create_flow(GroupingStepsFlowType::CLASS, PhpArray::new())?;

    // Start at a1 (skipping group 'a')
    assert_eq!("a1", current_step(&form));

    let form = go(&form, "a1", Value::from("v1"), "next", "a2")?;
    go(&form, "a2", Value::from("v2"), "next", "b")
}

#[test]
fn testGroupForwardNavigationSkipsToChildren() -> Result {
    group_flow_at_b()?;
    Ok(())
}

#[test]
fn testGroupForwardFromLastNonGroupStepToGroupChild() -> Result {
    let form = group_flow_at_b()?;

    // Move forward from 'b': next is 'c' (group/skipped) → 'c1' (first child)
    go(&form, "b", Value::from("v3"), "next", "c1")?;
    Ok(())
}

#[test]
fn testGroupBackwardNavigationSkipsParent() -> Result {
    let form = group_flow_at_b()?;

    // Move backward from 'b': previous in DFS is 'a2' (deepest last descendant of 'a')
    // 'a' is group/skipped, so move() lands on 'a2'
    go(&form, "b", Value::from("v3"), "previous", "a2")?;
    Ok(())
}

#[test]
fn testGroupBackwardFromFirstChildOfGroupRootThrows() -> Result {
    let form = create_flow(GroupingStepsFlowType::CLASS, PhpArray::new())?;

    assert_eq!("a1", current_step(&form));

    // Structurally there is a previous step ('a'), but it's group
    // and there's nothing before it, so moving backward fails
    assert_error(
        "RuntimeException",
        "Cannot determine previous step.",
        flow(&form).move_previous(None),
    );
    Ok(())
}

#[test]
fn testSkippedParentSkipsItsWholeSubtree() -> Result {
    let form = create_flow(SkippedParentStepsFlowType::CLASS, PhpArray::new())?;

    assert_eq!("intro", current_step(&form));

    // p, p1, p2 (skip => false), g and g1 are all skipped
    let form = go(&form, "intro", Value::from("value"), "next", "q")?;
    assert!(flow(&form).get_cursor().is_last_step());

    // and moving back from q goes to intro
    go(&form, "q", Value::from("value"), "previous", "intro")?;
    Ok(())
}

#[test]
fn testSkippedParentIsNotResolvedAsInitialStep() -> Result {
    let form = create_flow(SkippedParentStepsFlowType::CLASS, arr!["skipIntro" => true])?;

    assert_eq!("q", current_step(&form));
    assert!(form.has("q"));
    assert!(flow(&form).get_cursor().is_first_step()?);
    assert!(!form.get("navigator")?.has("previous"));
    Ok(())
}

#[test]
fn testSkippedParentViewVars() -> Result {
    let form = create_flow(SkippedParentStepsFlowType::CLASS, PhpArray::new())?;
    let vars = form.create_view(None)?.vars();
    let steps = var_array(&vars, "steps");

    assert_eq!(vec!["intro", "q"], keys(&vars, &["visible_steps"]));

    for (path, expected) in [
        (["p", "is_skipped"].as_slice(), Value::Bool(true)),
        (&["p", "position"], Value::Int(-1)),
        (&["p", "children", "p1", "is_skipped"], Value::Bool(true)),
        (&["p", "children", "p1", "position"], Value::Int(-1)),
        // a child skip closure cannot cancel the skipped parent
        (&["p", "children", "p2", "is_skipped"], Value::Bool(true)),
        (
            &["p", "children", "p2", "can_be_skipped"],
            Value::Bool(true),
        ),
        (&["p", "visible_children"], Value::from(PhpArray::new())),
        (&["g", "is_skipped"], Value::Bool(true)),
        (&["g", "children", "g1", "is_skipped"], Value::Bool(true)),
        (&["g", "visible_children"], Value::from(PhpArray::new())),
        (&["q", "is_skipped"], Value::Bool(false)),
        (&["q", "position"], Value::Int(2)),
    ] {
        assert_eq!(expected, at(&steps, path), "{path:?}");
    }
    Ok(())
}

#[test]
fn testNestedStepsViewVarsWithSkippedParent() -> Result {
    let form = create_flow(
        NestedStepsFlowType::CLASS,
        arr!["stepB" => 1, "currentStep" => "stepB2"],
    )?;
    let vars = form.create_view(None)?.vars();
    let step = var_array(&var_array(&vars, "steps"), "stepB");
    let child = var_array(&var_array(&step, "children"), "stepB1");

    for path in [
        ["is_skipped"].as_slice(),
        &["children", "stepB11", "is_skipped"],
        &["children", "stepB12", "is_skipped"],
    ] {
        assert_eq!(Value::Bool(true), at(&child, path), "{path:?}");
    }
    assert_eq!(Vec::<String>::new(), keys(&child, &["visible_children"]));
    assert_eq!(vec!["stepB2"], keys(&step, &["visible_children"]));
    Ok(())
}

#[test]
fn testFirstStepSkippedResolvesToSecondStep() -> Result {
    let form = create_flow(FirstStepSkippedType::CLASS, PhpArray::new())?;

    // step1 is skipped, initial step resolves to step2
    assert_eq!("step2", current_step(&form));
    assert!(form.has("step2"));
    Ok(())
}

#[test]
fn testFirstStepSkippedHidesPreviousButton() -> Result {
    let form = create_flow(FirstStepSkippedType::CLASS, PhpArray::new())?;
    let cursor = flow(&form).get_cursor();

    assert_eq!("step2", cursor.get_current_step());
    assert!(cursor.is_first_step()?);
    assert!(!cursor.can_move_back()?);
    assert_eq!("step2", cursor.get_first_step()?);
    let navigator = form.get("navigator")?;
    assert!(
        !navigator.has("previous"),
        "the previous button must not be offered when every previous step is skipped"
    );
    assert!(navigator.has("next"));

    let vars = form.create_view(None)?.vars();

    assert_eq!(
        Value::Bool(true),
        at(&vars, &["steps", "step1", "is_skipped"])
    );
    assert_eq!(
        Value::Bool(true),
        at(&vars, &["steps", "step2", "is_current_step"])
    );
    Ok(())
}

#[test]
fn testResetActionKeepsTheInitialData() -> Result {
    let factory = set_up()?;
    let data = Data::user_sign_up();
    set(&data, "firstName", "John");
    set(&data, "worker", true);
    let data_storage: DataStorageRef = Arc::new(InMemoryDataStorage::new("user_sign_up"));

    let form = create(
        &factory,
        UserSignUpType::CLASS,
        data,
        with_storage(&data_storage),
    )?;
    form.submit(
        Value::from(arr![
            "personal" => arr!["firstName" => "Jane"],
            "navigator" => arr!["reset" => ""],
        ]),
        true,
    )?;

    assert!(form.is_valid()?);

    let data = flow(&form).get_step_form()?.get_view_data()?;

    assert_eq!(Value::from("John"), property(&data, "firstName"));
    assert_eq!(Value::Bool(true), property(&data, "worker"));
    Ok(())
}

#[test]
fn testResetActionWithNonNullableProperties() -> Result {
    let class = "NonNullableStepData@anonymous";
    let text = |name: &str, default: &str| {
        PropertyInfo::new(name)
            .typed("string")
            .default_value(Value::from(default))
    };
    classes::declare(
        UserClass::new(
            ClassInfo::new(class)
                .property(text("name", ""))
                .property(text("currentStep", "name")),
        ),
        &[],
    );
    let data = classes::new(class, PhpArray::new());

    let builder = set_up()?.create_builder(
        form_flow_type::CLASS,
        data,
        arr!["data_class" => class, "step_property_path" => "currentStep"],
    )?;
    FormFlowBuilder::of(builder.as_ref())
        .ok_or("no flow builder")?
        .add_step("name", Some(text_type::CLASS), PhpArray::new(), None, 0)?;
    builder.add(
        BuilderChild::from("reset"),
        Some(reset_flow_type::CLASS),
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from(arr!["name" => "Jane", "reset" => ""]), true)?;

    assert!(form.is_valid()?);
    assert!(button(&clicked(&form)).is_reset_action());
    Ok(())
}
