//! Port of Symfony\Component\KeyManagement\Factory\*.php: a KMS client
//! from a DSN.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Factory/KmsFactoryInterface.php Factory/FactoryRegistry.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use crate::dsn::Dsn;
use crate::exception::{Result, invalid_argument, unsupported_scheme};
use crate::kms::KmsInterface;

/// `interface KmsFactoryInterface`.
pub trait KmsFactoryInterface: Send + Sync {
    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool;

    /// `create($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for a scheme of another factory, and
    /// what the backend refuses in the DSN.
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>>;
}

pub type Factory = Arc<dyn KmsFactoryInterface>;
type Factories = Box<dyn Iterator<Item = Factory> + Send>;

/// `iterable<KmsFactoryInterface>`.
enum Source {
    /// An array.
    List(Vec<Factory>),
    /// A `\Generator`, which can be read once: it is read to its end the
    /// first time.
    Once(Mutex<(Option<Factories>, Vec<Factory>)>),
    /// Any other `\Traversable`, as the container's tagged iterator: it
    /// starts again for each search and stops at the first match.
    Rewindable(Box<dyn Fn() -> Factories + Send + Sync>),
}

/// `final class FactoryRegistry`: the first factory that supports a DSN
/// makes the client.
pub struct FactoryRegistry(Source);

impl fmt::Debug for FactoryRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactoryRegistry").finish_non_exhaustive()
    }
}

impl FactoryRegistry {
    /// `FactoryRegistry::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Factory\\FactoryRegistry";

    /// `new FactoryRegistry($factories)` with an array.
    pub fn new(factories: Vec<Factory>) -> Self {
        Self(Source::List(factories))
    }

    /// `new FactoryRegistry($factories)` with a generator.
    pub fn from_generator(factories: impl Iterator<Item = Factory> + Send + 'static) -> Self {
        Self(Source::Once(Mutex::new((
            Some(Box::new(factories)),
            Vec::new(),
        ))))
    }

    /// `new FactoryRegistry($factories)` with an iterator that starts
    /// again, such as the tagged iterator of a container.
    pub fn from_rewindable(factories: impl Fn() -> Factories + Send + Sync + 'static) -> Self {
        Self(Source::Rewindable(Box::new(factories)))
    }

    /// `fromString($dsn)`.
    ///
    /// # Errors
    ///
    /// What [`Dsn::from_string`] and [`KmsFactoryInterface::create`] give.
    #[expect(clippy::wrong_self_convention, reason = "PHP's method name")]
    pub fn from_string(&self, dsn: &[u8]) -> Result<Arc<dyn KmsInterface>> {
        self.create(&Dsn::from_string(dsn)?)
    }

    /// The first factory that supports `dsn`.
    fn find(&self, dsn: &Dsn) -> Option<Factory> {
        let first = |factories: &[Factory]| {
            factories
                .iter()
                .find(|factory| factory.supports(dsn))
                .map(Arc::clone)
        };
        match &self.0 {
            Source::List(factories) => first(factories),
            Source::Once(state) => {
                let factories = {
                    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(generator) = state.0.take() {
                        state.1 = generator.collect();
                    }
                    state.1.clone()
                };
                first(&factories)
            }
            Source::Rewindable(factories) => factories().find(|factory| factory.supports(dsn)),
        }
    }
}

impl KmsFactoryInterface for FactoryRegistry {
    fn supports(&self, dsn: &Dsn) -> bool {
        self.find(dsn).is_some()
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        if let Some(factory) = self.find(dsn) {
            return factory.create(dsn);
        }
        if dsn.scheme == "service" {
            return Err(invalid_argument(
                "A \"service://\" KMS DSN is resolved when the container is compiled, so it cannot be read from an environment variable.",
            ));
        }
        Err(unsupported_scheme(dsn, &[]))
    }
}
