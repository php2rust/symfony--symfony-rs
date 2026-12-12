//! Port of Symfony\Component\Security\Core\Authentication\Token\Storage\UsageTrackingTokenStorage.php:
//! a token storage that increments the session usage index when the token
//! is accessed.
//!
//! The service locator upstream reads `request_stack` from is the
//! [`RequestStack`] itself, or a function that gives it when it is needed
//! ([`UsageTrackingTokenStorage::with_locator`]). When the main request
//! has no session,
//! upstream's `SessionNotFoundException` is not raised: the access is not
//! tracked.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/Storage/UsageTrackingTokenStorage.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use symfony_http_foundation::request_stack::RequestStack;

use crate::authentication::token::TokenRef;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::exception::Error;

/// `$this->container->get('request_stack')`: the request stack, if the
/// container has one.
pub type RequestStackLocator = dyn Fn() -> Option<RequestStack> + Send + Sync;

enum Container {
    Stack(RequestStack),
    Locator(Arc<RequestStackLocator>),
}

/// `final class UsageTrackingTokenStorage`.
pub struct UsageTrackingTokenStorage {
    storage: Arc<dyn TokenStorageInterface>,
    container: Container,
    enable_usage_tracking: AtomicBool,
}

impl UsageTrackingTokenStorage {
    /// `new UsageTrackingTokenStorage($storage, $container)`.
    pub fn new(storage: Arc<dyn TokenStorageInterface>, request_stack: RequestStack) -> Self {
        Self {
            storage,
            container: Container::Stack(request_stack),
            enable_usage_tracking: AtomicBool::new(false),
        }
    }

    /// `new UsageTrackingTokenStorage($storage, $container)` with a
    /// container that gives the request stack when the token is accessed.
    pub fn with_locator(
        storage: Arc<dyn TokenStorageInterface>,
        locator: Arc<RequestStackLocator>,
    ) -> Self {
        Self {
            storage,
            container: Container::Locator(locator),
            enable_usage_tracking: AtomicBool::new(false),
        }
    }

    /// `enableUsageTracking()`.
    pub fn enable_usage_tracking(&self) {
        self.enable_usage_tracking.store(true, Ordering::SeqCst);
    }

    /// `disableUsageTracking()`.
    pub fn disable_usage_tracking(&self) {
        self.enable_usage_tracking.store(false, Ordering::SeqCst);
    }

    /// `getSubscribedServices()`.
    pub fn get_subscribed_services() -> Vec<(&'static str, &'static str)> {
        vec![(
            "request_stack",
            "Symfony\\Component\\HttpFoundation\\RequestStack",
        )]
    }

    fn track_usage(&self) {
        if !self.enable_usage_tracking.load(Ordering::SeqCst) {
            return;
        }
        let request_stack = match &self.container {
            Container::Stack(request_stack) => request_stack.clone(),
            Container::Locator(locator) => match locator() {
                Some(request_stack) => request_stack,
                None => return,
            },
        };
        if request_stack.get_main_request().is_none() {
            return;
        }
        // increments the internal session usage index
        if let Ok(session) = request_stack.get_session() {
            session.get_metadata_bag();
        }
    }
}

impl TokenStorageInterface for UsageTrackingTokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        // reading the token can enable usage tracking, e.g. when a lazy firewall loads it from the session
        let token = self.storage.get_token()?;
        self.track_usage();
        Ok(token)
    }

    fn set_token(&self, token: Option<TokenRef>) -> Result<(), Error> {
        let has_token = token.is_some();
        self.storage.set_token(token)?;
        if has_token {
            self.track_usage();
        }
        Ok(())
    }
}
