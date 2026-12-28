//! The PGP/MIME listeners and the key repository of `mailer.php` for a
//! container's class registry (features `dependency-injection` and
//! `pgp`).
//!
//! The listeners take the closure of a `PgpSigner` or a `PgpEncrypter`
//! service (`closure([service('mailer.pgp_signer'), 'sign'])`): a message
//! is no PHP value here, so another closure is refused.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_object::call_method;
use symfony_event_dispatcher::Subscription;
use symfony_event_dispatcher::dependency_injection::{CallableObject, declare_subscriber};
use symfony_mime::dependency_injection::mailer_objects::{PgpEncrypterObject, PgpSignerObject};

use super::{
    EVENT_SUBSCRIBER_INTERFACE, IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY,
    PGP_PUBLIC_KEY_REPOSITORY_INTERFACE, add, argument, in_memory_repository, paths, text,
    type_error,
};
use crate::event::MessageEvent;
use crate::event_listener::in_memory_pgp_public_key_repository::InMemoryPgpPublicKeyRepository;
use crate::event_listener::pgp_mime_encrypted_message_listener::{
    OnMissingKey, PgpMimeEncryptedMessageListener,
};
use crate::event_listener::pgp_mime_signed_message_listener::PgpMimeSignedMessageListener;
use crate::event_listener::pgp_public_key_repository_interface::PgpPublicKeyRepositoryInterface;

const PGP_MIME_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\PgpMimeSignedMessageListener";
const PGP_MIME_ENCRYPTED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\PgpMimeEncryptedMessageListener";

/// The service whose `method` the closure `value` calls.
fn callable_service(value: &Value, method: &str) -> Option<Value> {
    let callable = Closure::from_value(value)?.callable()?.as_array()?;
    let name = text(callable.get(&Key::Int(1))?)?;
    name.eq_ignore_ascii_case(method)
        .then(|| callable.get(&Key::Int(0)).cloned())
        .flatten()
}

/// `new PgpMimeSignedMessageListener($signer)`.
fn new_signed_listener(arguments: &PhpArray) -> Result<Value> {
    let signer_value = argument(arguments, 0, "signer");
    let signer = callable_service(&signer_value, "sign")
        .and_then(|service| PgpSignerObject::of(&service))
        .ok_or_else(|| {
            type_error(
                &format!("{PGP_MIME_SIGNED_MESSAGE_LISTENER}::__construct"),
                1,
                "signer",
                "Closure",
                &signer_value,
            )
        })?;
    let listener = PgpMimeSignedMessageListener::with_signer(signer);
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// The key repository a service is: its `findPublicKeyPathFor()` method,
/// called by name.
struct ObjectKeyRepository(Value);

impl PgpPublicKeyRepositoryInterface for ObjectKeyRepository {
    fn find_public_key_path_for(&self, email: &str) -> crate::exception::Result<Option<String>> {
        let path = call_method(
            &self.0,
            "findPublicKeyPathFor",
            &[Value::from(email.to_owned())],
        )
        .map_err(|e| {
            symfony_mime::Error::foreign(
                vec![e.class(), "Exception".to_owned(), "Throwable".to_owned()],
                e.message(),
            )
        })?;
        Ok(if path.is_null() { None } else { text(&path) })
    }
}

/// `new PgpMimeEncryptedMessageListener($pgpRepository, $encrypter,
/// $onMissingKey, $encryptForSender, $logger)`.
fn new_encrypted_listener(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{PGP_MIME_ENCRYPTED_MESSAGE_LISTENER}::__construct");
    let repository = argument(arguments, 0, "pgpRepository");
    if !repository
        .as_object()
        .is_some_and(|object| object.instance_of(PGP_PUBLIC_KEY_REPOSITORY_INTERFACE))
    {
        return Err(type_error(
            &method,
            1,
            "pgpRepository",
            PGP_PUBLIC_KEY_REPOSITORY_INTERFACE,
            &repository,
        ));
    }
    let encrypter_value = argument(arguments, 1, "encrypter");
    let encrypter = callable_service(&encrypter_value, "encrypt")
        .and_then(|service| PgpEncrypterObject::of(&service))
        .ok_or_else(|| type_error(&method, 2, "encrypter", "Closure", &encrypter_value))?;
    let on_missing_key = text(&argument(arguments, 2, "onMissingKey")).map_or_default(|mode| {
        [OnMissingKey::Encrypt, OnMissingKey::Skip]
            .into_iter()
            .find(|known| known.as_str() == mode)
            .unwrap_or_default()
    });
    let listener = PgpMimeEncryptedMessageListener::new(
        Arc::new(ObjectKeyRepository(repository)),
        PgpMimeEncryptedMessageListener::encrypter(encrypter),
        on_missing_key,
        argument(arguments, 3, "encryptForSender").is_truthy(),
        logger_of(&argument(arguments, 4, "logger")),
    );
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// `new InMemoryPgpPublicKeyRepository($publicKeys)`.
fn new_repository(arguments: &PhpArray) -> Value {
    let repository =
        InMemoryPgpPublicKeyRepository::new(paths(&argument(arguments, 0, "publicKeys")));
    in_memory_repository(
        IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY,
        &[PGP_PUBLIC_KEY_REPOSITORY_INTERFACE],
        &["findPublicKeyPathFor"],
        Box::new(move |email| repository.find_public_key_path_for(email)),
    )
}

/// Declares to `registry` the constructors of the PGP/MIME services.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    let subscriber = &[EVENT_SUBSCRIBER_INTERFACE];
    for (class, priority) in [
        (
            PGP_MIME_SIGNED_MESSAGE_LISTENER,
            PgpMimeSignedMessageListener::PRIORITY,
        ),
        (
            PGP_MIME_ENCRYPTED_MESSAGE_LISTENER,
            PgpMimeEncryptedMessageListener::PRIORITY,
        ),
    ] {
        declare_subscriber(
            registry,
            class,
            [(
                MessageEvent::CLASS,
                Subscription::Prioritized("onMessage", priority),
            )],
        );
    }
    add(
        registry,
        PGP_MIME_SIGNED_MESSAGE_LISTENER,
        subscriber,
        new_signed_listener,
    );
    add(
        registry,
        PGP_MIME_ENCRYPTED_MESSAGE_LISTENER,
        subscriber,
        new_encrypted_listener,
    );
    add(
        registry,
        IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY,
        &[PGP_PUBLIC_KEY_REPOSITORY_INTERFACE],
        |a| Ok(new_repository(a)),
    );
}
