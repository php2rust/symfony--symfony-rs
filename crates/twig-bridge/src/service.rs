//! Twig as container services. A container's services are shared between
//! threads (`Send + Sync`), and php2rust's Twig is not (its environment,
//! extensions, loaders and runtimes share state through `Rc`). So the
//! `twig` service is an [`EnvironmentObject`] that records what the
//! container gives it (`new Environment($loader, $options)`,
//! `addExtension()`, `addGlobal()`, `addRuntimeLoader()`, `setLexer()`,
//! the configurator) and builds, on each thread that uses it, one
//! [`twig::Environment`] from that record. The services it takes are
//! `Send` objects that make their Twig counterparts on that thread:
//! [`ExtensionObject`], [`RuntimeObject`], [`ContainerRuntimeLoader`],
//! [`LexerObject`], [`FilesystemLoaderObject`] and [`ArrayLoaderObject`].
//!
//! Templates are compiled ahead of time (twig-rs T035): an application
//! registers its compiled templates with [`register_templates`], and the
//! loader finds, for a name, the compiled template of the file the name
//! means.
//!
//! twig-rs has another form of this, `twig::object`: handles to Twig
//! objects that stay on the thread that made them (a call from another
//! thread is a `LogicException`). The services here work on any thread,
//! as a container's services can be used from any thread.
//!
//! Not upstream's.
//!
//! Upstream: none

mod array_loader_object;
mod callable_object;
mod chain_loader_object;
mod environment_object;
mod extension_object;
mod filesystem_loader_object;
mod lexer_object;
mod php_extension;
mod runtime_object;
mod template_wrapper_object;

pub use array_loader_object::{ArrayLoaderObject, CLASS as ARRAY_LOADER};
pub use callable_object::{CallableKind, CallableObject};
pub use chain_loader_object::{CLASS as CHAIN_LOADER, ChainLoaderObject};
pub use environment_object::{CLASS as ENVIRONMENT, EnvironmentObject, LazyObjects};
pub use extension_object::ExtensionObject;
pub use filesystem_loader_object::{
    CLASS as FILESYSTEM_LOADER, FilesystemLoaderObject, Templates,
    construct as new_filesystem_loader, register_templates,
};
pub use lexer_object::LexerObject;
use php2rs_compatibility_tools::value::{Object, PhpString, Thrown, Value};
pub use runtime_object::{
    CONTAINER_RUNTIME_LOADER, ContainerRuntimeLoader, RuntimeLoaderObject, RuntimeObject,
    extension_of,
};
pub use template_wrapper_object::{CLASS as TEMPLATE_WRAPPER, TemplateWrapperObject};

/// A Twig error as PHP throws it: its class and message, with the
/// previous error (`getPrevious()`).
#[must_use]
pub fn thrown(error: &twig::Error) -> Thrown {
    let thrown = Thrown::new(error.class(), PhpString::from(error.message().to_vec()), 0);
    match error.previous() {
        Some(previous) => thrown.append_previous(self::thrown(previous)),
        None => thrown,
    }
}

/// The `LoaderError` for a template that no loader has, with what each
/// loader said.
fn not_defined(name: &[u8], exceptions: &[Vec<u8>]) -> twig::Error {
    let mut message = [b"Template \"", name, b"\" is not defined"].concat();
    if !exceptions.is_empty() {
        message.extend_from_slice(b" (");
        message.extend(exceptions.join(&b", "[..]));
        message.push(b')');
    }
    message.push(b'.');
    twig::Error::loader(message, -1, None)
}

/// The object of a value, as `T`.
fn downcast<T: Send + Sync + 'static>(value: &Value) -> Option<std::sync::Arc<T>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: std::sync::Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
    any.downcast::<T>().ok()
}
