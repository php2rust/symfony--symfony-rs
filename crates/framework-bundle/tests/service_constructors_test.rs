//! The constructors of the `filesystem`, `session.marshaller`,
//! `session.marshalling_handler`, `controller.helper` and
//! `console.command.error_dumper` services, of the expression validators
//! and of the listener of the console questions.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::services::ERROR_DUMP_COMMAND;
use php2rs_rustfony_framework_bundle::controller::controller_helper;
use php2rs_rustfony_framework_bundle::controller::services::controller_helper_of;
use php2rs_rustfony_framework_bundle::filesystem_services::{FILESYSTEM, filesystem_of};
use php2rs_rustfony_framework_bundle::run_time_classes;
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_error_handler::error_handler::ErrorHandler;
use symfony_error_handler::error_renderer::html_error_renderer::{Debug, HtmlErrorRenderer};
use symfony_http_foundation::session::storage::handler::{
    identity_marshaller, marshalling_session_handler, native_file_session_handler,
    strict_session_handler,
};
use symfony_http_foundation::session_object::SessionHandlerObject;
use symfony_http_kernel::services::ErrorRendererObject;
use symfony_validator::console_question::ValidateQuestionInputListener;
use symfony_validator::dependency_injection::ConstraintValidatorObject;

fn construct(class: &str, arguments: &PhpArray) -> Result<Value> {
    let registry = run_time_classes();
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments)
}

#[test]
fn the_filesystem_service_holds_a_filesystem() {
    let filesystem = construct(FILESYSTEM, &PhpArray::new()).unwrap();
    assert_eq!(filesystem.debug_type(), FILESYSTEM);
    assert!(filesystem_of(&filesystem).is_some());
}

#[test]
fn the_methods_of_the_filesystem_service_are_called_by_name() {
    let filesystem = construct(FILESYSTEM, &PhpArray::new()).unwrap();
    let filesystem = filesystem.as_object().unwrap();
    let answer = filesystem.call_method("isAbsolutePath", &["/a".into()]);
    assert_eq!(answer.unwrap().unwrap(), true.into());
}

#[test]
fn the_error_handler_configurator_configures_a_handler() {
    use symfony_http_kernel::services::error_handler_configurator::{
        CLASS, error_handler_configurator_of,
    };
    // the arguments of `debug_prod.php`
    let levels = php_array![8 => "debug"];
    let arguments = php_array![Value::Null, levels, 256, true, true, Value::Null];
    let configurator = construct(CLASS, &arguments).unwrap();
    let handler = ErrorHandler::new(None, false);

    error_handler_configurator_of(&configurator)
        .unwrap()
        .configure(&handler)
        .unwrap();

    // `throwAt()` gives the previous value and adds the fatal errors
    assert_eq!(256, handler.throw_at(0, true) & 256);
    let refused = construct(CLASS, &php_array!["logger"]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
    let refused = construct(CLASS, &php_array![Value::Null, php_array![8 => "loud"]]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

#[test]
fn the_marshalling_handler_takes_the_marshallers_of_both_components() {
    let dir = std::env::temp_dir();
    let native = construct(
        native_file_session_handler::CLASS,
        &php_array![dir.to_str().unwrap()],
    )
    .unwrap();
    // `NativeFileSessionHandler` is no `AbstractSessionHandler`.
    let handler = construct(strict_session_handler::CLASS, &php_array![native]).unwrap();
    for class in [
        identity_marshaller::CLASS,
        "Symfony\\Component\\Cache\\Marshaller\\DefaultMarshaller",
    ] {
        let marshaller = construct(class, &PhpArray::new()).unwrap();
        let marshalling = construct(
            marshalling_session_handler::CLASS,
            &php_array![handler.clone(), marshaller],
        );
        assert!(SessionHandlerObject::handler(&marshalling.unwrap()).is_some());
    }
    let refused = construct(
        marshalling_session_handler::CLASS,
        &php_array![handler, "marshaller"],
    );
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

#[test]
fn the_controller_helper_reads_its_services_in_the_locator() {
    let locator = ServiceLocator::new(vec![(
        "parameter_bag".to_owned(),
        LocatorEntry::new(|_| Ok(Value::Null)),
    )]);
    let helper = construct(controller_helper::CLASS, &php_array![locator.into_value()]).unwrap();
    assert_eq!(helper.debug_type(), controller_helper::CLASS);
    let helper = controller_helper_of(&helper).unwrap();
    // the locator has no router
    assert!(helper.generate_url("home", PhpArray::new(), 1).is_err());

    let registry = run_time_classes();
    let class = registry.class(controller_helper::CLASS).unwrap();
    assert!(class.declared_method("getSubscribedServices").is_some());
}

#[test]
fn the_error_dump_command_is_a_command() {
    let filesystem = construct(FILESYSTEM, &PhpArray::new()).unwrap();
    let renderer = ErrorRendererObject::html_value(
        "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer",
        Arc::new(HtmlErrorRenderer::new(Debug::Bool(false))),
    );
    let command = construct(
        ERROR_DUMP_COMMAND,
        &php_array![filesystem.clone(), renderer, Value::Null],
    )
    .unwrap();
    assert!(SharedCommand::from_value(&command).is_some());
    let refused = construct(ERROR_DUMP_COMMAND, &php_array![filesystem, Value::Null]);
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}

#[test]
fn the_expression_validators_take_an_optional_language() {
    for name in ["ExpressionValidator", "WhenValidator"] {
        let class = format!("Symfony\\Component\\Validator\\Constraints\\{name}");
        let validator = construct(&class, &php_array![Value::Null]).unwrap();
        assert_eq!(validator.debug_type(), class);
        assert!(ConstraintValidatorObject::of(&validator).is_some());
        let refused = construct(&class, &php_array!["language"]);
        assert_eq!(refused.unwrap_err().class(), "TypeError");
    }
}

#[test]
fn the_question_listener_needs_a_validator() {
    let refused = construct(
        ValidateQuestionInputListener::CLASS,
        &php_array!["validator"],
    );
    assert_eq!(refused.unwrap_err().class(), "TypeError");
}
