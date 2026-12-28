//! The containers of KMS clients that the composite client and the console
//! commands read.
//!
//! PHP's container holds any value; here it holds clients, so that nobody
//! has to cast them.
//!
//! Upstream: symfony/service-contracts ServiceProviderInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Thrown};

use crate::exception::{Result, text};
use crate::kms::KmsInterface;

/// `Psr\Container\ContainerInterface` for KMS clients.
pub trait KmsContainerInterface: fmt::Debug + Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &[u8]) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// `NotFoundExceptionInterface` for an unknown id, or what the
    /// construction of the client throws.
    fn get(&self, id: &[u8]) -> Result<Arc<dyn KmsInterface>>;
}

/// `ServiceProviderInterface<EncrypterInterface&DecrypterInterface>`.
pub trait KmsProviderInterface: KmsContainerInterface {
    /// The keys of `getProvidedServices()`, in order.
    fn get_provided_services(&self) -> Vec<PhpString>;
}

/// A container of clients by name, as the DI component's `ServiceLocator`.
#[derive(Clone, Default)]
pub struct KmsLocator(Vec<(PhpString, Arc<dyn KmsInterface>)>);

impl fmt::Debug for KmsLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

impl KmsLocator {
    /// `new ServiceLocator($factories)`.
    pub fn new<N: Into<PhpString>>(
        clients: impl IntoIterator<Item = (N, Arc<dyn KmsInterface>)>,
    ) -> Self {
        Self(
            clients
                .into_iter()
                .map(|(name, client)| (name.into(), client))
                .collect(),
        )
    }

    fn find(&self, id: &[u8]) -> Option<&Arc<dyn KmsInterface>> {
        self.0
            .iter()
            .find(|(name, _)| name.as_bytes() == id)
            .map(|(_, client)| client)
    }
}

impl KmsContainerInterface for KmsLocator {
    fn has(&self, id: &[u8]) -> bool {
        self.find(id).is_some()
    }

    fn get(&self, id: &[u8]) -> Result<Arc<dyn KmsInterface>> {
        self.find(id).map(Arc::clone).ok_or_else(|| {
            Thrown::new(
                "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                text(&[b"Service \"", id, b"\" not found."]),
                0,
            )
        })
    }
}

impl KmsProviderInterface for KmsLocator {
    fn get_provided_services(&self) -> Vec<PhpString> {
        self.0.iter().map(|(name, _)| name.clone()).collect()
    }
}
