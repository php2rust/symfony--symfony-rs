//! The constructors of the form services `TwigBundle` defines
//! (`Resources/config/form.php`): `twig.extension.form`
//! (`FormExtension`), `twig.form.engine` (`TwigRendererEngine`) and
//! `twig.form.renderer` (`FormRenderer`, a `twig.runtime`).
//!
//! A Twig environment is bound to the thread that builds it, so the
//! engine service holds its default themes and the `twig` service: the
//! renderer runtime of each thread's environment gets an engine of its
//! own over that environment. The engine service's `reset()` resets the
//! engine of this thread's environment, if it has one.
//!
//! The form themes of the bridge are registered with the `twig`
//! service's templates, and `FormExtension`'s file is the bridge's under
//! `vendor://` when the registry does not know it: `TwigBundle`'s
//! extension pass adds the path of the themes from it.
//!
//! Not ported: a translator for `FormExtension` (it must be absent). The
//! CSRF token manager of `FormRenderer` is a symfony-security-csrf manager
//! object (`values::token_manager_value()`) or `null`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and runtimes (Rc); services are shared (Arc)"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_security_csrf::values::token_manager_of;
use symfony_twig_bridge::extension::FormExtension;
use symfony_twig_bridge::extension::form_extension::{FORM_RENDERER, FormRendererRuntime};
use symfony_twig_bridge::form::TwigRendererEngine;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::services::{add, argument};

/// Where `FormExtension` is in the program's files.
const FORM_EXTENSION_FILE: &str = "vendor://symfony/twig-bridge/Extension/FormExtension.php";

/// The `twig.form.engine` service: the default themes and the `twig`
/// service of the engines it stands for.
pub struct TwigRendererEngineObject {
    default_themes: Vec<Value>,
    environment: Arc<EnvironmentObject>,
}

impl fmt::Debug for TwigRendererEngineObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwigRendererEngineObject")
            .field("default_themes", &self.default_themes)
            .finish_non_exhaustive()
    }
}

impl TwigRendererEngineObject {
    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }

    /// A new engine over this thread's environment.
    ///
    /// # Errors
    ///
    /// What building the environment throws.
    pub fn engine(&self) -> Result<TwigRendererEngine, twig::Error> {
        let environment = self.environment.environment()?;
        Ok(TwigRendererEngine::new(
            self.default_themes.clone(),
            &environment,
        ))
    }

    /// `reset()`: the engine of the renderer of this thread's
    /// environment, if it was built.
    fn reset(&self) -> Result<(), twig::Error> {
        if let Some(environment) = self.environment.built_here() {
            environment
                .runtime_of::<FormRendererRuntime>(FORM_RENDERER)?
                .get_engine()
                .reset();
        }
        Ok(())
    }
}

impl PhpObject for TwigRendererEngineObject {
    fn class(&self) -> &str {
        TwigRendererEngine::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            TwigRendererEngine::CLASS,
            "Symfony\\Bridge\\Twig\\Form\\TwigRendererEngineInterface",
            "Symfony\\Component\\Form\\AbstractRendererEngine",
            "Symfony\\Component\\Form\\FormRendererEngineInterface",
            "Symfony\\Contracts\\Service\\ResetInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("reset").then(|| {
            self.reset()
                .map(|()| Value::Null)
                .map_err(|error| symfony_twig_bridge::service::thrown(&error))
        })
    }
}

/// A constructor argument that this port cannot use.
fn not_ported(class: &str, message: &str) -> Error {
    Error::new(ErrorKind::Other(class.to_owned()), message.to_owned())
}

/// A constructor argument of the wrong type, as PHP's `TypeError`.
fn type_error(class: &str, position: i64, name: &str, ty: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// Declares to `registry` the constructors of the form services, and
/// registers the bridge's form themes with the `twig` service's
/// templates.
pub fn register_classes(registry: &mut ClassRegistry) {
    symfony_twig_bridge::form::templates::register();

    if registry.class(FormExtension::CLASS).is_none() {
        registry
            .add_class(ClassMetadata::class(FormExtension::CLASS).with_file(FORM_EXTENSION_FILE));
    }
    add(registry, FormExtension::CLASS, |arguments| {
        if argument(arguments, 0, "translator").is_some_and(|t| !t.is_null()) {
            return Err(not_ported(
                FormExtension::CLASS,
                "A translator service is not ported: FormExtension takes only null.",
            ));
        }
        Ok(ExtensionObject::value(FormExtension::CLASS, || {
            let extension: Rc<dyn Extension> = Rc::new(FormExtension::new(None));
            Ok(extension)
        }))
    });
    add(registry, TwigRendererEngine::CLASS, |arguments| {
        let themes = argument(arguments, 0, "defaultThemes")
            .cloned()
            .unwrap_or_default();
        let Value::Array(themes) = themes else {
            return Err(type_error(
                TwigRendererEngine::CLASS,
                0,
                "defaultThemes",
                "array",
                &themes,
            ));
        };
        let twig = argument(arguments, 1, "environment")
            .cloned()
            .unwrap_or_default();
        let environment = EnvironmentObject::of(&twig).ok_or_else(|| {
            type_error(
                TwigRendererEngine::CLASS,
                1,
                "environment",
                "Twig\\Environment",
                &twig,
            )
        })?;
        Ok(Value::Object(Arc::new(TwigRendererEngineObject {
            default_themes: themes.values().cloned().collect(),
            environment,
        })))
    });
    add(registry, FORM_RENDERER, |arguments| {
        let engine = argument(arguments, 0, "engine")
            .cloned()
            .unwrap_or_default();
        if TwigRendererEngineObject::of(&engine).is_none() {
            return Err(type_error(
                FORM_RENDERER,
                0,
                "engine",
                "Symfony\\Component\\Form\\FormRendererEngineInterface",
                &engine,
            ));
        }
        let csrf_token_manager = match argument(arguments, 1, "csrfTokenManager") {
            None | Some(Value::Null) => None,
            Some(manager) => Some(token_manager_of(manager).ok_or_else(|| {
                type_error(
                    FORM_RENDERER,
                    1,
                    "csrfTokenManager",
                    "?Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
                    manager,
                )
            })?),
        };
        Ok(RuntimeObject::value(FORM_RENDERER, move || {
            let Some(engine) = TwigRendererEngineObject::of(&engine) else {
                return Err(twig::Error::logic("The form renderer engine is gone."));
            };
            let runtime: Runtime = Rc::new(FormRendererRuntime::with_csrf_token_manager(
                engine.engine()?,
                csrf_token_manager.clone(),
            ));
            Ok(runtime)
        }))
    });
}
