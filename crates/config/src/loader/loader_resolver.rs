//! Port of Symfony\Component\Config\Loader\LoaderResolver.php: selects
//! the first loader that supports a resource.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Loader/LoaderResolver.php

use std::sync::{Arc, RwLock, Weak};

use php2rs_compatibility_tools::value::Value;

use super::{LoaderInterface, LoaderResolverInterface};

/// `LoaderResolver`.
///
/// `addLoader()` makes the resolver and the loader hold each other, as in
/// PHP, whose cycle collector frees them. Here a [`DelegatingLoader`], a
/// [`LoaderObject`] or a [`LoaderResolverObject`] that is dropped frees
/// its resolver and the resolver's loaders
/// ([`LoaderResolverInterface::collect_cycle`]), unless something else
/// still holds one of them.
///
/// [`DelegatingLoader`]: super::DelegatingLoader
/// [`LoaderObject`]: super::LoaderObject
/// [`LoaderResolverObject`]: super::LoaderResolverObject
pub struct LoaderResolver {
    loaders: RwLock<Vec<Arc<dyn LoaderInterface>>>,
    this: Weak<Self>,
}

impl LoaderResolver {
    /// `new LoaderResolver($loaders)`.
    pub fn new(loaders: Vec<Arc<dyn LoaderInterface>>) -> Arc<Self> {
        let resolver = Arc::new_cyclic(|this| Self {
            loaders: RwLock::new(Vec::new()),
            this: this.clone(),
        });
        for loader in loaders {
            resolver.add_loader(loader);
        }
        resolver
    }

    /// `addLoader($loader)`: appends it and sets this as its resolver.
    #[expect(clippy::needless_pass_by_value, reason = "upstream's signature")]
    pub fn add_loader(&self, loader: Arc<dyn LoaderInterface>) {
        self.loaders
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Arc::clone(&loader));
        if let Some(this) = self.this.upgrade() {
            loader.set_resolver(this);
        }
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> Vec<Arc<dyn LoaderInterface>> {
        self.loaders
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl LoaderResolverInterface for LoaderResolver {
    fn resolve(&self, resource: &Value, r#type: Option<&[u8]>) -> Option<Arc<dyn LoaderInterface>> {
        self.get_loaders()
            .into_iter()
            .find(|loader| loader.supports(resource, r#type))
    }

    fn collect_cycle(self: Arc<Self>) {
        let mut loaders = self
            .loaders
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The loaders that hold this resolver back are held by it only,
        // and this resolver by the caller and once by each of them. A
        // loader that does not hold it (the routing component's
        // AttributeClassLoader) is no part of the cycle.
        let holds_this = |loader: &&Arc<dyn LoaderInterface>| {
            loader
                .get_resolver()
                .is_ok_and(|resolver| std::ptr::addr_eq(Arc::as_ptr(&resolver), Arc::as_ptr(&self)))
        };
        let in_cycle: Vec<_> = loaders.iter().filter(holds_this).collect();
        let garbage = Arc::strong_count(&self) == in_cycle.len() + 1
            && in_cycle
                .iter()
                .all(|loader| Arc::strong_count(loader) == 1 && loader.other_holders() == 0);
        let collected = if garbage {
            std::mem::take(&mut *loaders)
        } else {
            Vec::new()
        };
        drop(loaders);
        drop(collected);
    }
}
