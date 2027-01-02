//! Port of Symfony\Bridge\Twig\Extension\ImportMapExtension.php and
//! ImportMapRuntime.php: the `importmap()` function, on the runtime that
//! holds the import map renderer.
//!
//! The runtime comes from the environment's runtime loaders, under
//! [`ImportMapRuntime::CLASS`]. Its renderer is an
//! [`ImportMapRendering`]: symfony-asset-mapper's `ImportMapRenderer`,
//! or a test's own. What the renderer throws is the template's
//! exception, of its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/ImportMapExtension.php Extension/ImportMapRuntime.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_asset_mapper::import_map::ImportMapRenderer;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use crate::php;

/// `Symfony\Bridge\Twig\Extension\ImportMapExtension`.
#[derive(Debug, Default)]
pub struct ImportMapExtension;

const IMPORTMAP: &str = "[Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime, importmap]";

impl ImportMapExtension {
    /// `Symfony\Bridge\Twig\Extension\ImportMapExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapExtension";
}

impl Extension for ImportMapExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::import_map_extension",
            crate::extension::import_map_extension,
            [importmap]
        )
    }

    /// `getFunctions()`.
    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("importmap", Some(IMPORTMAP))
                .rust(
                    "::symfony_twig_bridge::extension::import_map_extension::importmap",
                    vec![
                        Parameter::with_default(
                            "entryPoint",
                            twig::node::Attr::Str(b"app".to_vec()),
                        ),
                        Parameter::array_default("attributes"),
                    ],
                )
                .safe(&["html"]),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// What `ImportMapRuntime` needs of an `ImportMapRenderer`: its
/// `render($entryPoint, $attributes)`.
pub trait ImportMapRendering {
    /// `render($entryPoint, $attributes)`, with the entry points
    /// `(array) $entryPoint`.
    ///
    /// # Errors
    ///
    /// What the renderer throws.
    fn render(&self, entry_point: &[&[u8]], attributes: &PhpArray) -> Result<Vec<u8>, Error>;
}

impl ImportMapRendering for ImportMapRenderer {
    fn render(&self, entry_point: &[&[u8]], attributes: &PhpArray) -> Result<Vec<u8>, Error> {
        Self::render(self, entry_point, attributes)
            .map_err(|e| Error::exception(e.class().name(), e.message()))
    }
}

/// A renderer that others have too (a container's service).
impl<T: ImportMapRendering + ?Sized> ImportMapRendering for Arc<T> {
    fn render(&self, entry_point: &[&[u8]], attributes: &PhpArray) -> Result<Vec<u8>, Error> {
        (**self).render(entry_point, attributes)
    }
}

/// `Symfony\Bridge\Twig\Extension\ImportMapRuntime`.
pub struct ImportMapRuntime {
    import_map_renderer: Box<dyn ImportMapRendering>,
}

impl fmt::Debug for ImportMapRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapRuntime").finish_non_exhaustive()
    }
}

impl ImportMapRuntime {
    /// `Symfony\Bridge\Twig\Extension\ImportMapRuntime`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime";

    /// `new ImportMapRuntime($importMapRenderer)`.
    #[must_use]
    pub fn new(import_map_renderer: Box<dyn ImportMapRendering>) -> Self {
        Self {
            import_map_renderer,
        }
    }

    /// `importmap($entryPoint, $attributes)`: `string|array
    /// $entryPoint`, a string or the strings of an array.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for an entry point that is neither, and what
    /// the renderer throws.
    pub fn importmap(
        &self,
        entry_point: &Value,
        attributes: &PhpArray,
    ) -> Result<PhpString, Error> {
        const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime::importmap";
        let entry_points: Vec<PhpString> = match entry_point {
            Value::Array(array) => array
                .values()
                .map(|value| value.to_php_string().unwrap_or_default())
                .collect(),
            other => vec![
                php::string(other, METHOD, 1, "entryPoint")
                    .map_err(|_| php::type_error(METHOD, 1, "entryPoint", "array|string", other))?,
            ],
        };
        let entry_points: Vec<&[u8]> = entry_points.iter().map(PhpString::as_bytes).collect();
        Ok(PhpString::from(
            self.import_map_renderer.render(&entry_points, attributes)?,
        ))
    }
}

/// `importmap`: `importmap()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn importmap(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime::importmap";
    let runtime = call
        .env
        .runtime_of::<ImportMapRuntime>(ImportMapRuntime::CLASS)?;
    let entry_point = arguments
        .first()
        .cloned()
        .unwrap_or_else(|| Value::from("app"));
    let attributes = match arguments.get(1) {
        None => PhpArray::new(),
        Some(value) => php::array(value, METHOD, 2, "attributes")?,
    };
    Ok(Value::String(runtime.importmap(&entry_point, &attributes)?))
}
