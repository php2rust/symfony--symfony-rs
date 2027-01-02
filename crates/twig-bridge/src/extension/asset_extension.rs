//! Port of Symfony\Bridge\Twig\Extension\AssetExtension.php: the
//! `asset()` and `asset_version()` functions, from the asset `Packages`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/AssetExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_asset::Packages;
use symfony_asset::exception::Error as AssetError;
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `final class AssetExtension extends AbstractExtension`.
#[derive(Debug)]
pub struct AssetExtension {
    packages: Arc<Packages>,
}

/// An asset exception, thrown on through the template: the same object, if an
/// application's own package or version strategy threw it.
fn asset_error(error: &AssetError) -> Error {
    if let Some(thrown) = error.thrown() {
        return Error::from(thrown.clone());
    }
    Error::exception(error.class().name(), error.get_message())
}

const GET_ASSET_URL: &str = "Symfony\\Bridge\\Twig\\Extension\\AssetExtension::getAssetUrl";
const GET_ASSET_VERSION: &str = "Symfony\\Bridge\\Twig\\Extension\\AssetExtension::getAssetVersion";

impl AssetExtension {
    /// `Symfony\Bridge\Twig\Extension\AssetExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\AssetExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::asset_extension",
            crate::extension::asset_extension,
            [asset, asset_version]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(AssetExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &functions(),
            &[
                ("getAssetUrl", Declaration::Function("asset")),
                ("getAssetVersion", Declaration::Function("asset_version")),
            ],
        )
    }

    /// `new AssetExtension($packages)`.
    #[must_use]
    pub const fn new(packages: Arc<Packages>) -> Self {
        Self { packages }
    }

    /// `getAssetUrl($path, $packageName)`: the public URL or path of an
    /// asset.
    ///
    /// # Errors
    ///
    /// What the package throws (no such package).
    pub fn get_asset_url(
        &self,
        path: &[u8],
        package_name: Option<&[u8]>,
    ) -> Result<PhpString, Error> {
        self.packages
            .get_url(path, package_name)
            .map(PhpString::from)
            .map_err(|e| asset_error(&e))
    }

    /// `getAssetVersion($path, $packageName)`: the version of an asset.
    ///
    /// # Errors
    ///
    /// What the package throws (no such package).
    pub fn get_asset_version(
        &self,
        path: &[u8],
        package_name: Option<&[u8]>,
    ) -> Result<PhpString, Error> {
        self.packages
            .get_version(path, package_name)
            .map(PhpString::from)
            .map_err(|e| asset_error(&e))
    }
}

/// `getFunctions()`.
fn functions() -> Vec<TwigCallable> {
    let parameters = || {
        vec![
            Parameter::required("path"),
            Parameter::optional_null("packageName"),
        ]
    };
    vec![
        TwigCallable::function("asset", Some(GET_ASSET_URL)).rust(
            "::symfony_twig_bridge::extension::asset_extension::asset",
            parameters(),
        ),
        TwigCallable::function("asset_version", Some(GET_ASSET_VERSION)).rust(
            "::symfony_twig_bridge::extension::asset_extension::asset_version",
            parameters(),
        ),
    ]
}

impl Extension for AssetExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

type Method = fn(&AssetExtension, &[u8], Option<&[u8]>) -> Result<PhpString, Error>;

fn with_extension(call: &Call<'_>, arguments: &[Value], method: &str, f: Method) -> R {
    let extension =
        crate::service::extension_of::<AssetExtension>(call.env, AssetExtension::CLASS)?;
    let extension = &*extension;
    let path = php::string(arguments.first().unwrap_or(&Value::Null), method, 1, "path")?;
    let package_name = match arguments.get(1) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::string(value, method, 2, "packageName")?),
    };
    Ok(Value::String(f(
        extension,
        path.as_bytes(),
        package_name.as_ref().map(PhpString::as_bytes),
    )?))
}

/// The `asset(path, packageName)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn asset(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        GET_ASSET_URL,
        AssetExtension::get_asset_url,
    )
}

/// The `asset_version(path, packageName)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn asset_version(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        GET_ASSET_VERSION,
        AssetExtension::get_asset_version,
    )
}
