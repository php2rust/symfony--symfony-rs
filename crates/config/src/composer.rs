//! A stand-in for `Composer\InstalledVersions`: `getVersion()`, which
//! `NodeDefinition::docUrl()` calls, `getPrettyVersion()`, which
//! `FrameworkBundle`'s `about` command calls, and `isInstalled()` and
//! `getRootPackage()`, which `ContainerBuilder::willBeAvailable()` calls.
//! The installed packages, their normalized versions (`8.1.15.0`) and
//! pretty versions (`v8.1.15`, registered apart; none until then), the
//! packages only the root package's require-dev reaches and the root
//! package's name are registered by the application at start-up (in PHP,
//! `vendor/composer/installed.php`). Process-wide, as Composer's data is.
//! An application that registers no dev requirement has every package
//! installed for production.
//!
//! Composer's behaviour: an unknown package throws an
//! `OutOfBoundsException` ('Package "x" is not installed'); a package with
//! no version gives null.
//!
//! Upstream: none

use std::sync::{PoisonError, RwLock};

use crate::definition::exception::{Class, Error};

static INSTALLED: RwLock<Vec<(String, Option<String>)>> = RwLock::new(Vec::new());

/// The pretty versions (`installed.php`'s `pretty_version`) by package.
static PRETTY: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());

/// The installed packages only the root's require-dev reaches
/// (`installed.php`'s `dev_requirement`).
static DEV_REQUIREMENTS: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// `getRootPackage()['name']`, once registered.
static ROOT_PACKAGE: RwLock<Option<String>> = RwLock::new(None);

/// The vendor directories of the Composer autoloaders the program
/// declared (`ComposerAutoloaderInit*` classes: the directory two levels
/// above each one's file), in declaration order.
static AUTOLOADER_VENDORS: RwLock<Vec<Vec<u8>>> = RwLock::new(Vec::new());

/// Registers the vendor directories of the program's Composer
/// autoloaders (what PHP finds by reflecting the declared
/// `ComposerAutoloaderInit*` classes), replacing the earlier ones.
pub fn set_autoloader_vendors(vendors: impl IntoIterator<Item = Vec<u8>>) {
    *AUTOLOADER_VENDORS
        .write()
        .unwrap_or_else(PoisonError::into_inner) = vendors.into_iter().collect();
}

/// The vendor directories of the program's Composer autoloaders.
pub fn autoloader_vendors() -> Vec<Vec<u8>> {
    AUTOLOADER_VENDORS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Registers installed packages (name, normalized version), replacing
/// earlier entries of the same name.
pub fn set_installed_versions<'a>(packages: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) {
    let mut installed = INSTALLED.write().unwrap_or_else(PoisonError::into_inner);
    for (name, version) in packages {
        let version = version.map(str::to_owned);
        match installed.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v = version,
            None => installed.push((name.to_owned(), version)),
        }
    }
}

/// `InstalledVersions::getVersion($packageName)`.
pub fn get_version(package: &str) -> Result<Option<String>, Error> {
    let installed = INSTALLED.read().unwrap_or_else(PoisonError::into_inner);
    match installed.iter().find(|(n, _)| n == package) {
        Some((_, version)) => Ok(version.clone()),
        None => Err(Error::new(
            Class::Other {
                class: "OutOfBoundsException".to_owned(),
                exception: true,
            },
            format!("Package \"{package}\" is not installed"),
        )),
    }
}

/// Registers the pretty versions of installed packages (name, version as
/// written: `v8.1.15`), replacing earlier entries of the same name. Each
/// package must also be registered with [`set_installed_versions`].
pub fn set_pretty_versions<'a>(packages: impl IntoIterator<Item = (&'a str, &'a str)>) {
    let mut pretty = PRETTY.write().unwrap_or_else(PoisonError::into_inner);
    for (name, version) in packages {
        match pretty.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => version.clone_into(v),
            None => pretty.push((name.to_owned(), version.to_owned())),
        }
    }
}

/// `InstalledVersions::getPrettyVersion($packageName)`: null for a
/// package registered without a pretty version.
pub fn get_pretty_version(package: &str) -> Result<Option<String>, Error> {
    get_version(package)?;
    Ok(PRETTY
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(n, _)| n == package)
        .map(|(_, v)| v.clone()))
}

/// Registers the installed packages only the root package's require-dev
/// reaches (`installed.php`'s `dev_requirement`), replacing the earlier
/// list. Each must also be registered with [`set_installed_versions`].
pub fn set_dev_requirements<'a>(packages: impl IntoIterator<Item = &'a str>) {
    *DEV_REQUIREMENTS
        .write()
        .unwrap_or_else(PoisonError::into_inner) =
        packages.into_iter().map(str::to_owned).collect();
}

/// Registers the root package's name (`getRootPackage()['name']`).
pub fn set_root_package(name: &str) {
    *ROOT_PACKAGE.write().unwrap_or_else(PoisonError::into_inner) = Some(name.to_owned());
}

/// `InstalledVersions::isInstalled($packageName, $includeDevRequirements)`.
pub fn is_installed(package: &str, include_dev_requirements: bool) -> bool {
    let installed = INSTALLED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|(n, _)| n == package);
    installed
        && (include_dev_requirements
            || !DEV_REQUIREMENTS
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|n| n == package))
}

/// `InstalledVersions::getRootPackage()['name'] ?? null`.
pub fn root_package_name() -> Option<String> {
    ROOT_PACKAGE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}
