//! Port of Flow/FormFlowTest.php.
//!
//! Upstream: symfony/form Tests/Flow/FormFlowTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_form::callable::Callable;
use symfony_form::exception::Error;
use symfony_form::extension::validator::validator_extension::validator_extension;
use symfony_form::flow::button_flow::ButtonFlow;
use symfony_form::flow::data_storage::{
    DataStorageInterface, DataStorageObject, DataStorageRef, InMemoryDataStorage,
};
use symfony_form::flow::form_flow::FormFlow;
use symfony_form::flow::form_flow_cursor::FormFlowCursor;
use symfony_form::flow::types::{next_flow_type, previous_flow_type};
use symfony_form::form_error::FormError;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_interface::{FormRef, form_of};
use symfony_form::forms;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use symfony_validator::mapping::loader::AttributeLoader;
use symfony_validator::validation;

use crate::common::{assert_exception, property};
use crate::fixtures::flow::{
    self, Data, LastStepSkippedType, OrderType, UserSignUpType, UserSignUpTypeExtension, set,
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

    let data = symfony_form::form_config_interface::FormConfigInterface::get_data(config);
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
    assert!(cursor.is_first_step());
    assert!(!cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step());
    assert_eq!(None, cursor.get_previous_step());
    assert_eq!(Some("professional"), cursor.get_next_step());
    assert_eq!("account", cursor.get_last_step());
    assert_eq!(
        ["personal", "professional", "account"].as_slice(),
        cursor.get_steps()
    );
    assert_eq!(0, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(!cursor.can_move_back());
    assert!(cursor.can_move_next());

    let cursor = cursor.with_current_step("professional")?;

    assert_eq!("professional", cursor.get_current_step());
    assert!(!cursor.is_first_step());
    assert!(!cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step());
    assert_eq!(Some("personal"), cursor.get_previous_step());
    assert_eq!(Some("account"), cursor.get_next_step());
    assert_eq!("account", cursor.get_last_step());
    assert_eq!(1, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(cursor.can_move_back());
    assert!(cursor.can_move_next());

    let cursor = cursor.with_current_step("account")?;

    assert_eq!("account", cursor.get_current_step());
    assert!(!cursor.is_first_step());
    assert!(cursor.is_last_step());
    assert_eq!("personal", cursor.get_first_step());
    assert_eq!(Some("professional"), cursor.get_previous_step());
    assert_eq!(None, cursor.get_next_step());
    assert_eq!("account", cursor.get_last_step());
    assert_eq!(2, cursor.get_step_index());
    assert_eq!(3, cursor.get_total_steps());
    assert!(cursor.can_move_back());
    assert!(!cursor.can_move_next());
    Ok(())
}

/// A step's view vars.
#[expect(clippy::fn_params_excessive_bools, reason = "the keys of the vars")]
fn step_vars(
    name: &str,
    index: i64,
    position: i64,
    current: bool,
    can_be_skipped: bool,
    skipped: bool,
) -> PhpArray {
    arr![
        "name" => name,
        "index" => index,
        "position" => position,
        "is_current_step" => current,
        "can_be_skipped" => can_be_skipped,
        "is_skipped" => skipped,
    ]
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

    let personal = step_vars("personal", 0, 1, true, false, false);
    let professional = step_vars("professional", 1, -1, false, true, true);
    let account = step_vars("account", 2, 2, false, false, false);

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
                Ok(Value::Bool(
                    arguments
                        .first()
                        .and_then(FormFlowCursor::of)
                        .is_some_and(|cursor| cursor.can_move_back()),
                ))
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
            .push(property(data, "currentStep"));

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
        LastStepSkippedType::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;

    assert_eq!(
        Value::from(arr!["currentStep" => "step1"]),
        form.get_data()?
    );
    assert_eq!("step1", current_step(&form));
    assert!(form.has("step1"));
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
    let option = symfony_form::form_config_interface::FormConfigInterface::get_option(
        flow(form).flow_config(),
        "validation_groups",
        Value::Null,
    );
    let callable = Callable::from_value(&option).ok_or("not a callable")?;
    Ok(callable.call(&[symfony_form::form_interface::form_object(form)])?)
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
