//! The `uriOptions` and `driverOptions` of the Symfony components.
//!
//! Upstream: none

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use crate::Manager;

/// `$uriOptions` and `$driverOptions` of `new MongoDB\Client()` and
/// `new MongoDB\Driver\Manager()`. They can hold credentials, so `Debug`
/// does not show them.
#[derive(Clone, Default, PartialEq)]
pub struct ClientOptions {
    /// `uriOptions`: `username`, `password`, `replicaSet`, `tls`,
    /// `tlsCAFile`, ...
    pub uri_options: PhpArray,
    /// `driverOptions`: `driver` and `serverApi`.
    pub driver_options: PhpArray,
}

impl fmt::Debug for ClientOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientOptions").finish_non_exhaustive()
    }
}

impl ClientOptions {
    /// `new Manager($uri, $uriOptions, self::addDriverInfo($driverOptions))`
    /// of the component `name`, whose crate has the version `version`.
    pub fn manager(self, uri: &str, name: &str, version: &str) -> Manager {
        let driver_options = add_driver_info(self.driver_options, name, version);
        Manager::with_options(uri, self.uri_options, driver_options)
    }
}

/// `addDriverInfo($driverOptions)`: the name of the component in the
/// driver's handshake, before a name that the application has set. The
/// version of the Symfony package is the build part of the crate's
/// `version` (`0.1.0+8.2.2`).
pub fn add_driver_info(mut driver_options: PhpArray, name: &str, version: &str) -> PhpArray {
    let given = match driver_options.get(&"driver".into()) {
        None | Some(Value::Null) => PhpArray::new(),
        Some(Value::Array(driver)) => driver.clone(),
        // the driver refuses it
        Some(_) => return driver_options,
    };
    let own = |own: String, key: &str| {
        let given = given.get(&key.into()).filter(|value| !value.is_null());
        match given.and_then(Value::to_php_string) {
            Some(text) => format!("{own}/{}", text.to_string_lossy()),
            None => own,
        }
    };
    let version = version
        .split_once('+')
        .map_or(version, |(_, package)| package);
    let mut driver = php_array![
        "name" => own(name.to_owned(), "name"),
        "version" => own(format!("v{version}"), "version"),
    ];
    for (key, value) in &given {
        if driver.get(key).is_none() {
            driver.insert(key.clone(), value.clone());
        }
    }
    driver_options.insert("driver", Value::Array(driver));
    driver_options
}
