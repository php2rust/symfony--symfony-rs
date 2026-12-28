//! Port of Symfony\Component\HttpKernel\Profiler\Profile.php: a profile's
//! token, request data, parent, children and collectors.
//!
//! A profile is shared ([`ProfileRef`]): its parent and children point to
//! each other, as PHP's objects do. Such a cycle is not freed before the
//! end of the process (PHP's cycle collector has no Rust equivalent); the
//! profiler is a development tool, as upstream says.
//!
//! Upstream: symfony/http-kernel Profiler/Profile.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::PhpString;

use super::collector::Collector;
use crate::exception::{PhpClass, PhpException, Throwable};

/// A shared [`Profile`].
pub type ProfileRef = Arc<Profile>;

/// `Profile`.
#[derive(Default)]
pub struct Profile {
    state: Mutex<State>,
}

#[expect(clippy::struct_excessive_bools, reason = "PHP's two flags")]
#[derive(Default)]
struct State {
    token: String,
    collectors: Vec<(String, Collector)>,
    ip: Option<PhpString>,
    method: Option<PhpString>,
    url: Option<PhpString>,
    time: Option<i64>,
    status_code: Option<i64>,
    parent: Option<ProfileRef>,
    virtual_type: Option<PhpString>,
    has_errors: bool,
    has_dump: bool,
    children: Vec<ProfileRef>,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state();
        f.debug_struct("Profile")
            .field("token", &state.token)
            .field(
                "collectors",
                &state.collectors.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            )
            .field("url", &state.url)
            .field("children", &state.children.len())
            .finish_non_exhaustive()
    }
}

impl Profile {
    /// `new Profile($token)`.
    pub fn new(token: impl Into<String>) -> ProfileRef {
        Arc::new(Self {
            state: Mutex::new(State {
                token: token.into(),
                ..State::default()
            }),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_token(&self, token: impl Into<String>) {
        self.state().token = token.into();
    }

    /// `getToken()`.
    pub fn get_token(&self) -> String {
        self.state().token.clone()
    }

    /// `setParent($parent)`.
    pub fn set_parent(&self, parent: ProfileRef) {
        self.state().parent = Some(parent);
    }

    /// `getParent()`.
    pub fn get_parent(&self) -> Option<ProfileRef> {
        self.state().parent.clone()
    }

    /// `getParentToken()`.
    pub fn get_parent_token(&self) -> Option<String> {
        let parent = self.get_parent()?;
        Some(parent.get_token())
    }

    /// `getIp()`.
    pub fn get_ip(&self) -> Option<PhpString> {
        self.state().ip.clone()
    }

    /// `setIp($ip)`.
    pub fn set_ip(&self, ip: Option<PhpString>) {
        self.state().ip = ip;
    }

    /// `getMethod()`.
    pub fn get_method(&self) -> Option<PhpString> {
        self.state().method.clone()
    }

    /// `setMethod($method)`.
    pub fn set_method(&self, method: impl Into<PhpString>) {
        self.state().method = Some(method.into());
    }

    /// `getUrl()`.
    pub fn get_url(&self) -> Option<PhpString> {
        self.state().url.clone()
    }

    /// `setUrl($url)`.
    pub fn set_url(&self, url: Option<PhpString>) {
        self.state().url = url;
    }

    /// `getTime()`: 0 when not set.
    pub fn get_time(&self) -> i64 {
        self.state().time.unwrap_or(0)
    }

    /// `setTime($time)`.
    pub fn set_time(&self, time: i64) {
        self.state().time = Some(time);
    }

    /// `setStatusCode($statusCode)`.
    pub fn set_status_code(&self, status_code: i64) {
        self.state().status_code = Some(status_code);
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> Option<i64> {
        self.state().status_code
    }

    /// `setVirtualType($virtualType)` (internal upstream).
    pub fn set_virtual_type(&self, virtual_type: Option<PhpString>) {
        self.state().virtual_type = virtual_type;
    }

    /// `getVirtualType()` (internal upstream).
    pub fn get_virtual_type(&self) -> Option<PhpString> {
        self.state().virtual_type.clone()
    }

    /// `hasErrors()`.
    pub fn has_errors(&self) -> bool {
        self.state().has_errors
    }

    /// `setHasErrors($hasErrors)`.
    pub fn set_has_errors(&self, has_errors: bool) {
        self.state().has_errors = has_errors;
    }

    /// `hasDump()`.
    pub fn has_dump(&self) -> bool {
        self.state().has_dump
    }

    /// `setHasDump($hasDump)`.
    pub fn set_has_dump(&self, has_dump: bool) {
        self.state().has_dump = has_dump;
    }

    /// `getChildren()`.
    pub fn get_children(&self) -> Vec<ProfileRef> {
        self.state().children.clone()
    }

    /// `setChildren($children)`.
    pub fn set_children(self: &Arc<Self>, children: Vec<ProfileRef>) {
        self.state().children.clear();
        for child in children {
            self.add_child(&child);
        }
    }

    /// `addChild($child)`: the child also gets this profile as its parent.
    pub fn add_child(self: &Arc<Self>, child: &ProfileRef) {
        self.state().children.push(Arc::clone(child));
        child.set_parent(Arc::clone(self));
    }

    /// `getChildByToken($token)`.
    pub fn get_child_by_token(&self, token: &str) -> Option<ProfileRef> {
        self.get_children()
            .into_iter()
            .find(|child| child.get_token() == token)
    }

    /// `getCollector($name)`.
    ///
    /// # Errors
    ///
    /// The `\InvalidArgumentException` for a name without a collector.
    pub fn get_collector(&self, name: &str) -> Result<Collector, Throwable> {
        self.collector(name).ok_or_else(|| {
            PhpException::new(
                PhpClass::InvalidArgumentException,
                format!("Collector \"{name}\" does not exist."),
            )
            .throwable()
        })
    }

    /// `getCollectors()`, by name.
    pub fn get_collectors(&self) -> Vec<(String, Collector)> {
        self.state()
            .collectors
            .iter()
            .map(|(name, collector)| (name.clone(), Arc::clone(collector)))
            .collect()
    }

    /// `setCollectors($collectors)`.
    pub fn set_collectors(&self, collectors: Vec<Collector>) {
        self.state().collectors.clear();
        for collector in collectors {
            self.add_collector(collector);
        }
    }

    /// `addCollector($collector)`, by its `getName()`.
    pub fn add_collector(&self, collector: Collector) {
        let name = collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_name();
        let mut state = self.state();
        // A PHP array: a known name keeps its place.
        if let Some(slot) = state.collectors.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = collector;
        } else {
            state.collectors.push((name, collector));
        }
    }

    fn collector(&self, name: &str) -> Option<Collector> {
        self.state()
            .collectors
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| Arc::clone(c))
    }

    /// `hasCollector($name)`.
    pub fn has_collector(&self, name: &str) -> bool {
        self.collector(name).is_some()
    }
}
