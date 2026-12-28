//! Port of ProcessBundleTest.php.
//!
//! Upstream: symfony/process Tests/ProcessBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_process_dependency_injection::{ProcessBundle, services};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_process::messenger::{RunProcessContext, RunProcessMessage, RunProcessMessageHandler};

const HANDLER: &str = "test.process.messenger.process_message_handler";

fn kernel() -> TestKernel {
    TestKernel::new(
        "Symfony\\Component\\Process\\Tests\\TestProcessKernel",
        &registry(services::register_classes),
        || [Arc::new(ProcessBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        public_aliases(
            container,
            &[(HANDLER, "process.messenger.process_message_handler")],
        )
    })
}

#[test]
fn testProcessMessageHandlerIsRegistered() {
    let kernel = kernel().boot();

    assert_instance_of(RunProcessMessageHandler::CLASS, &get(&kernel, HANDLER));
}

#[test]
fn testProcessMessageHandlerRunsTheCommand() {
    let kernel = kernel().boot();

    let mut message = RunProcessMessage::new(vec!["ls".to_owned()]);
    message.cwd = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/tests").to_owned());
    let context = get(&kernel, HANDLER)
        .as_object()
        .unwrap()
        .call_method("__invoke", &[Value::new_object(message)])
        .unwrap()
        .unwrap();
    let context = context
        .as_object()
        .unwrap()
        .downcast_ref::<RunProcessContext>()
        .unwrap();

    assert_eq!(Some(0), context.exit_code);
    assert!(
        context
            .output
            .as_deref()
            .unwrap()
            .contains("process_bundle_test.rs")
    );
}
