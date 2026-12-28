//! Port of Symfony\Component\KeyManagement\Bridge\Flysystem\FlysystemKmsFactory.php.
//!
//! The schemes are `sodium+fly://`, `openssl+fly://` and
//! `sodium-sealed-box+fly://`, one for each local backend:
//! `sodium+fly://<flysystem-service-id>/<path>?ext=.bin`. The host is the
//! name of a storage in the container.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/flysystem-key-management FlysystemKmsFactory.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var,
};
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::local::{OpenSslKms, SealedBoxKms, SodiumKms};
use symfony_key_management::{Dsn, KmsInterface, dsn_options};
use symfony_service_contracts::ResetInterface;

use crate::{FlysystemContainerInterface, FlysystemKeyLoader};

const SCHEMES: [&str; 3] = ["sodium+fly", "openssl+fly", "sodium-sealed-box+fly"];

/// `final class FlysystemKmsFactory`: makes a local KMS backend that reads
/// its keys with a [`FlysystemKeyLoader`].
pub struct FlysystemKmsFactory {
    flysystems: Arc<dyn FlysystemContainerInterface>,
    /// The loaders with the option `reset`, while a client uses them.
    resettable_loaders: Mutex<Vec<Weak<FlysystemKeyLoader>>>,
}

impl fmt::Debug for FlysystemKmsFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlysystemKmsFactory")
            .finish_non_exhaustive()
    }
}

/// `filter_var($dsn->getOption('reset', '0'), FILTER_VALIDATE_BOOLEAN,
/// FILTER_NULL_ON_FAILURE)`.
fn reset_option(dsn: &Dsn) -> Option<bool> {
    let Some(value) = dsn.get_option("reset") else {
        return Some(false);
    };
    let flags = Value::Int(FILTER_NULL_ON_FAILURE);
    match filter_var(value, FILTER_VALIDATE_BOOL, &flags) {
        Ok(Value::Bool(reset)) => Some(reset),
        _ => None,
    }
}

impl FlysystemKmsFactory {
    /// `FlysystemKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Flysystem\\FlysystemKmsFactory";

    /// `new FlysystemKmsFactory($flysystems)`.
    pub fn new(flysystems: Arc<dyn FlysystemContainerInterface>) -> Self {
        Self {
            flysystems,
            resettable_loaders: Mutex::default(),
        }
    }

    /// `buildKeyLoader($dsn)`.
    fn build_key_loader(&self, dsn: &Dsn) -> Result<FlysystemKeyLoader> {
        let host = dsn.host.as_ref().filter(|host| !host.as_bytes().is_empty());
        let Some(service_id) = host else {
            let scheme = &dsn.scheme;
            return Err(invalid_argument(format!(
                "The \"{scheme}://\" DSN must include the Flysystem service id as host (e.g. \"{scheme}://app.flysystem.s3/keys\")."
            )));
        };
        let service_id = service_id.as_bytes();
        if !self.flysystems.has(service_id) {
            return Err(invalid_argument(text(&[
                b"Flysystem service \"",
                service_id,
                b"\" is not registered.",
            ])));
        }

        let path = dsn.path.as_bytes();
        let start = path.iter().take_while(|byte| **byte == b'/').count();
        Ok(FlysystemKeyLoader::new(
            self.flysystems.get(service_id)?,
            path.get(start..).unwrap_or_default(),
            dsn_options::string(dsn, "ext").unwrap_or_default(),
        ))
    }
}

impl KmsFactoryInterface for FlysystemKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        SCHEMES.contains(&dsn.scheme.as_str())
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &SCHEMES));
        }
        dsn_options::validate(dsn, &["ext", "reset"])?;
        let reset = reset_option(dsn).ok_or_else(|| {
            invalid_argument(format!(
                "The \"reset\" option of the \"{}://\" DSN must be a boolean.",
                dsn.scheme
            ))
        })?;

        let loader = Arc::new(self.build_key_loader(dsn)?);
        if reset {
            let mut loaders = self
                .resettable_loaders
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            loaders.retain(|loader| loader.strong_count() > 0);
            loaders.push(Arc::downgrade(&loader));
        }

        Ok(match dsn.scheme.as_str() {
            "sodium+fly" => Arc::new(SodiumKms::new(loader)),
            "openssl+fly" => Arc::new(OpenSslKms::new(loader)),
            _ => Arc::new(SealedBoxKms::new(loader)),
        })
    }
}

impl ResetInterface for FlysystemKmsFactory {
    fn reset(&self) {
        let loaders = self
            .resettable_loaders
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for loader in loaders.iter().filter_map(Weak::upgrade) {
            loader.reset();
        }
    }
}
