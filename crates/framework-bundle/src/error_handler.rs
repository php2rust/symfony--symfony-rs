//! Port of Symfony\Bundle\FrameworkBundle\ErrorHandler\ErrorRenderer\RuntimeModeErrorRendererSelector.php.
//!
//! `select($isWebMode, $htmlErrorRenderer, $cliErrorRenderer, $debug)`:
//! the factory of the `error_handler.error_renderer.default` service, which
//! calls one of two service closures. The container cannot call a
//! service closure while it creates a service, so the renderer is called
//! on its first `render()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle ErrorHandler/ErrorRenderer/RuntimeModeErrorRendererSelector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::services::{ErrorRendererObject, argument, lazy_error_renderer};

/// `RuntimeModeErrorRendererSelector::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\ErrorHandler\\ErrorRenderer\\RuntimeModeErrorRendererSelector";

/// `RuntimeModeErrorRendererSelector::select($isWebMode,
/// $htmlErrorRenderer, $cliErrorRenderer, $debug = false)`: the renderer
/// the closure for the mode gives, made when it first renders. Without
/// debug it is the HTML renderer, also on the command line.
///
/// # Errors
///
/// A closure argument is not a closure.
pub fn select(arguments: &PhpArray) -> Result<Value> {
    let web = argument(arguments, 0, "isWebMode").is_truthy()
        || !argument(arguments, 3, "debug").is_truthy();
    let (position, name) = if web {
        (1, "htmlErrorRenderer")
    } else {
        (2, "cliErrorRenderer")
    };
    let closure = argument(arguments, position, name);
    let Some(closure) = Closure::from_value(&closure) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{CLASS}::select(): Argument #{} (${name}) must be of type Closure, {} given",
                position + 1,
                closure.debug_type()
            ),
        ));
    };
    let closure = closure.clone();
    Ok(lazy_error_renderer(Arc::new(move || {
        let renderer = closure.invoke(&[]).map_err(|e| Arc::new(e) as Throwable)?;
        ErrorRendererObject::of(&renderer).ok_or_else(|| {
            PhpException::new(
                PhpClass::Error,
                format!(
                    "{CLASS}::select(): Return value must be of type {}, {} returned",
                    symfony_http_kernel::services::ERROR_RENDERER_INTERFACE,
                    renderer.debug_type()
                ),
            )
            .throwable()
        })
    })))
}

/// Declares the static factory `select()` to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone());
    let implementation = MethodMetadata::default()
        .with_implementation(select)
        .implementation;
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("select"))
    {
        Some(method) => method.implementation = implementation,
        None => metadata.methods.push(
            MethodMetadata::public("select")
                .with_static(true)
                .with_return_type(symfony_http_kernel::services::ERROR_RENDERER_INTERFACE)
                .with_implementation(select),
        ),
    }
    registry.add_class(metadata);
}
