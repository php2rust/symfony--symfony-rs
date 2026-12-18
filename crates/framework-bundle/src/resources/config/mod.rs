//! `FrameworkBundle`'s service files (`Resources/config/*.php`): each file
//! is embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and
//! its Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! What a file asks PHP (`class_exists(LazyString::class)` in
//! `messenger.php`, `EmailValidator`'s file in `validator.php`) is asked
//! of the container's class registry.
//!
//! Upstream: none

mod asset_mapper;
mod assets;
mod cache;
mod cache_debug;
mod collectors;
mod console;
mod debug;
mod debug_prod;
mod error_renderer;
mod esi;
mod form;
mod form_csrf;
mod form_debug;
mod fragment_listener;
mod fragment_renderer;
mod html_sanitizer;
mod http_client;
mod http_client_debug;
mod identity_translator;
mod json_path;
mod json_streamer;
mod lock;
mod mailer;
mod mailer_debug;
mod mailer_transports;
mod mailer_webhook;
mod messenger;
mod messenger_debug;
mod mime_type;
mod notifier;
mod notifier_debug;
mod notifier_transports;
mod notifier_webhook;
mod object_mapper;
mod process;
mod profiling;
mod property_access;
mod property_info;
mod rate_limiter;
mod remote_event;
mod request;
pub mod routes;
mod routing;
mod scheduler;
mod secrets;
mod security_csrf;
mod semaphore;
mod serializer;
mod serializer_debug;
mod services;
mod session;
mod ssi;
mod test;
mod translation;
mod translation_debug;
mod translation_providers;
mod type_info;
mod uid;
mod validator;
mod validator_debug;
mod web;
mod web_link;
mod webhook;
mod workflow;
mod workflow_debug;

use std::sync::PoisonError;

use symfony_dependency_injection::class_metadata::ClassKind;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile, SharedContainer};
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// `vendor/symfony/framework-bundle/Resources/config`, relative to the
/// embedded vendor directory.
pub const CONFIG_DIR: &str = "symfony/framework-bundle/Resources/config";

/// `LazyString::class`, which `messenger.php` asks about.
const LAZY_STRING: &str = "Symfony\\Component\\String\\LazyString";

type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The files whose port needs only the configurator.
const FILES: &[(&str, Configure)] = &[
    ("asset_mapper.php", asset_mapper::configure),
    ("assets.php", assets::configure),
    ("cache.php", cache::configure),
    ("cache_debug.php", cache_debug::configure),
    ("collectors.php", collectors::configure),
    ("console.php", console::configure),
    ("debug.php", debug::configure),
    ("debug_prod.php", debug_prod::configure),
    ("error_renderer.php", error_renderer::configure),
    ("esi.php", esi::configure),
    ("form.php", form::configure),
    ("form_csrf.php", form_csrf::configure),
    ("form_debug.php", form_debug::configure),
    ("fragment_listener.php", fragment_listener::configure),
    ("fragment_renderer.php", fragment_renderer::configure),
    ("html_sanitizer.php", html_sanitizer::configure),
    ("http_client.php", http_client::configure),
    ("http_client_debug.php", http_client_debug::configure),
    ("identity_translator.php", identity_translator::configure),
    ("json_path.php", json_path::configure),
    ("json_streamer.php", json_streamer::configure),
    ("lock.php", lock::configure),
    ("mailer.php", mailer::configure),
    ("mailer_debug.php", mailer_debug::configure),
    ("mailer_transports.php", mailer_transports::configure),
    ("mailer_webhook.php", mailer_webhook::configure),
    ("messenger_debug.php", messenger_debug::configure),
    ("mime_type.php", mime_type::configure),
    ("notifier.php", notifier::configure),
    ("notifier_debug.php", notifier_debug::configure),
    ("notifier_transports.php", notifier_transports::configure),
    ("notifier_webhook.php", notifier_webhook::configure),
    ("object_mapper.php", object_mapper::configure),
    ("process.php", process::configure),
    ("profiling.php", profiling::configure),
    ("property_access.php", property_access::configure),
    ("property_info.php", property_info::configure),
    ("rate_limiter.php", rate_limiter::configure),
    ("remote_event.php", remote_event::configure),
    ("request.php", request::configure),
    ("routing.php", routing::configure),
    ("scheduler.php", scheduler::configure),
    ("secrets.php", secrets::configure),
    ("security_csrf.php", security_csrf::configure),
    ("semaphore.php", semaphore::configure),
    ("serializer.php", serializer::configure),
    ("serializer_debug.php", serializer_debug::configure),
    ("services.php", services::configure),
    ("session.php", session::configure),
    ("ssi.php", ssi::configure),
    ("test.php", test::configure),
    ("translation.php", translation::configure),
    ("translation_debug.php", translation_debug::configure),
    (
        "translation_providers.php",
        translation_providers::configure,
    ),
    ("type_info.php", type_info::configure),
    ("uid.php", uid::configure),
    ("validator_debug.php", validator_debug::configure),
    ("web.php", web::configure),
    ("web_link.php", web_link::configure),
    ("webhook.php", webhook::configure),
    ("workflow.php", workflow::configure),
    ("workflow_debug.php", workflow_debug::configure),
];

/// `class_exists($class)` through the container's class registry.
fn class_exists(container: &SharedContainer, class: &str) -> bool {
    let registry = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class_registry();
    registry
        .class(class)
        .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
}

/// Embeds the service files (an empty file each), so that `is_file()`
/// sees them before the extension loads them, as PHP sees the files of
/// the installed package: `StimulusExtension::prepend()` and the other
/// UX extensions' look for `Resources/config/asset_mapper.php` while
/// the extensions prepend their configuration. `FrameworkBundle::new()`
/// calls it.
pub fn embed_files() {
    for (name, _) in FILES {
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/{name}"), b"");
    }
    for name in ["messenger.php", "validator.php"] {
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/{name}"), b"");
    }
    routes::install();
}

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/framework-bundle/Resources/config/<name>.php`) and
/// the port, for `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    let mut files: Vec<(String, PhpFile)> = FILES
        .iter()
        .map(|&(name, configure)| {
            (
                symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/{name}"), b""),
                PhpFile::callable(ConfigCallable::new(move |arguments| {
                    configure(&arguments.configurator)
                })),
            )
        })
        .collect();
    files.push((
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/messenger.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            let lazy_string = class_exists(&arguments.container, LAZY_STRING);
            messenger::configure(&arguments.configurator, lazy_string)
        })),
    ));
    files.push((
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/validator.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            let dir = validators_dir(&arguments.container)?;
            validator::configure(&arguments.configurator, &dir)
        })),
    ));
    files
}

/// `\dirname((new \ReflectionClass(EmailValidator::class))->getFileName())`.
fn validators_dir(container: &SharedContainer) -> Result<String> {
    let registry = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class_registry();
    let Some(class) = registry.class(validator::EMAIL_VALIDATOR) else {
        return Err(Error::new(
            ErrorKind::Other("ReflectionException".to_owned()),
            format!("Class \"{}\" does not exist", validator::EMAIL_VALIDATOR),
        ));
    };
    // getFileName() is false for an internal class: dirname('') is ''.
    let file = class.file.clone().unwrap_or_default();
    Ok(php_value::path::dirname_str(&file))
}
