//! Port of Symfony\Component\KeyManagement\DependencyInjection\*.php
//! (feature `dependency-injection`): the compiler passes of the component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management DependencyInjection/CheckDataKeyStoreSecretPass.php DependencyInjection/KeyManagementPass.php DependencyInjection/RegisterDoctrineDbalTypesPass.php

pub mod bridge;
mod register_doctrine_dbal_types_pass;
pub mod services;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Parameter, Reference, Result,
};

pub use self::register_doctrine_dbal_types_pass::RegisterDoctrineDbalTypesPass;
pub use self::services::register_classes;

const TRACEABLE_KMS: &str = "Symfony\\Component\\KeyManagement\\Debug\\TraceableKms";
const TRACEABLE_ENVELOPE_ENCRYPTER: &str =
    "Symfony\\Component\\KeyManagement\\Debug\\TraceableEnvelopeEncrypter";
const TRACEABLE_DATA_KEY_STORE: &str =
    "Symfony\\Component\\KeyManagement\\Debug\\TraceableDataKeyStore";
const DATA_KEY_STORE_INTERFACE: &str = "Symfony\\Component\\KeyManagement\\DataKeyStoreInterface";

fn logic(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Logic, message)
}

/// `final class CheckDataKeyStoreSecretPass`: reports a data key store
/// without a secret when the container compiles, not when the store is
/// first used.
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckDataKeyStoreSecretPass;

impl CheckDataKeyStoreSecretPass {
    /// `CheckDataKeyStoreSecretPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\DependencyInjection\\CheckDataKeyStoreSecretPass";
}

impl CompilerPassInterface for CheckDataKeyStoreSecretPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("key_management.store")
            || container.has_parameter("kernel.secret")
        {
            return Ok(());
        }
        let arguments = container
            .get_definition("key_management.store")?
            .arguments();
        if arguments
            .get(&Key::from(4))
            .and_then(Parameter::from_value)
            .is_some_and(|secret| secret.to_string() == "kernel.secret")
        {
            return Err(logic(
                "The \"key_management.store\" needs a secret to authenticate its data keys: set \"key_management.store.secret\", or define the \"kernel.secret\" parameter, for example with \"framework.secret\".",
            ));
        }
        Ok(())
    }
}

/// `final class KeyManagementPass`: traces the KMS clients, their envelope
/// encrypters and the data key store for the profiler.
///
/// The clients are decorated, so their tag follows. The store is wrapped:
/// with a decoration, its `kernel.reset` tag would go to the decorator,
/// which has no `forget()`, and the data keys in plaintext would stay
/// after a unit of work.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyManagementPass;

impl KeyManagementPass {
    /// `KeyManagementPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\DependencyInjection\\KeyManagementPass";
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// Registers an encrypter's decorator.
fn trace_encrypter(
    container: &mut ContainerBuilder,
    id: &str,
    collector: &Value,
    name: Value,
) -> Result<()> {
    container
        .register(&format!("debug.{id}"), Some(TRACEABLE_ENVELOPE_ENCRYPTER))?
        .set_arguments(php_array![reference(".inner"), collector.clone(), name])
        .set_decorated_service(Some(id), None, 0, InvalidBehavior::Exception)?;
    Ok(())
}

impl CompilerPassInterface for KeyManagementPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("key_management.data_collector") {
            return Ok(());
        }

        let collector = reference("key_management.data_collector");
        let mut clients = Vec::new();
        for (id, tags) in container
            .find_tagged_service_ids("key_management.client", true)?
            .iter()
        {
            let name = tags
                .get(&Key::from(0))
                .and_then(Value::as_array)
                .and_then(|tag| tag.get(&Key::from("key")))
                .filter(|key| !key.is_null())
                .cloned()
                .unwrap_or_else(|| Value::string(id));
            clients.push(name.clone());

            container
                .register(&format!("debug.{id}"), Some(TRACEABLE_KMS))?
                .set_factory(php_array![TRACEABLE_KMS, "wrap"])
                .set_arguments(php_array![
                    reference(".inner"),
                    collector.clone(),
                    name.clone()
                ])
                .set_decorated_service(Some(id), None, 0, InvalidBehavior::Exception)?;

            let envelope_id = format!(
                "key_management.envelope_encrypter.{}",
                name.to_php_string().unwrap_or_default().to_string_lossy()
            );
            if container.has_definition(&envelope_id) {
                trace_encrypter(container, &envelope_id, &collector, name)?;
            }
        }
        container
            .get_definition("key_management.data_collector")?
            .set_argument(0, PhpArray::list(clients));

        if !container.has_definition("key_management.store") {
            return Ok(());
        }
        container
            .register("debug.key_management.store", Some(TRACEABLE_DATA_KEY_STORE))?
            .set_arguments(php_array![
                reference("key_management.store"),
                collector.clone(),
                "store"
            ]);
        container.set_alias(DATA_KEY_STORE_INTERFACE, "debug.key_management.store")?;

        let stored = container.get_definition("key_management.stored_envelope_encrypter")?;
        stored.replace_argument(0, reference("debug.key_management.store"))?;
        // The fallback for self-contained envelopes is an encrypter that is
        // decorated above: through its decorator, one read would count twice.
        if let Some(fallback) = Reference::from_value(&stored.argument(1)?)
            && container.has_definition(&format!("debug.{fallback}"))
        {
            stored.replace_argument(1, reference(&format!("debug.{fallback}.inner")))?;
        }
        trace_encrypter(
            container,
            "key_management.stored_envelope_encrypter",
            &collector,
            Value::string("stored"),
        )
    }
}
