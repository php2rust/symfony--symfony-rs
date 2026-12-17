//! What PHP's autoloader answers about a class, known at build time
//! (PLAN.md decision 17): `ClassExistenceResource` and
//! `ReflectionClassResource` ask PHP whether a class can be loaded and
//! hash its reflected signature. In a converted application the classes
//! are compiled in, so those answers are fixed when it is built: the
//! application registers a [`ClassIndex`] that gives them (the DI
//! container's class registry, filled by the converter).
//!
//! The index is process-wide ([`set_class_index`]), as PHP's autoloader
//! is; [`with_class_index`] overrides it on the current thread, for the
//! duration of a call (a container builder checking its own classes, a
//! test).
//!
//! Upstream: none

use std::cell::RefCell;
use std::sync::{Arc, PoisonError, RwLock};

/// What loading a class gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassState {
    /// The class, interface, trait or enum exists.
    Exists,
    /// No autoloader defines it.
    Missing,
    /// Loading it throws: an `\Exception` subclass (`exception`) such as
    /// the `ReflectionException` of a missing parent, or an `\Error` such
    /// as a `ParseError`.
    Fails {
        class: String,
        exception: bool,
        message: String,
    },
}

/// The build-time answers about classes.
pub trait ClassIndex: Send + Sync {
    /// What `class_exists($class)` (with autoloading) gives, or throws.
    fn class_state(&self, class: &str) -> ClassState;

    /// The xxh128 hash of the class's reflected signature (as
    /// `ReflectionClassResource::computeHash()` computes it), when the
    /// index knows it.
    fn signature_hash(&self, _class: &str) -> Option<String> {
        None
    }
}

static DEFAULT: RwLock<Option<Arc<dyn ClassIndex>>> = RwLock::new(None);

thread_local! {
    static SCOPED: RefCell<Vec<Arc<dyn ClassIndex>>> = const { RefCell::new(Vec::new()) };
}

/// Registers the application's class index (process-wide).
pub fn set_class_index(index: Arc<dyn ClassIndex>) {
    *DEFAULT.write().unwrap_or_else(PoisonError::into_inner) = Some(index);
}

/// Pops the index [`with_class_index`] pushed, also on a panic.
struct Scope;

impl Drop for Scope {
    fn drop(&mut self) {
        SCOPED.with(|scoped| scoped.borrow_mut().pop());
    }
}

/// Runs `f` with `index` as the class index of the current thread.
pub fn with_class_index<R>(index: Arc<dyn ClassIndex>, f: impl FnOnce() -> R) -> R {
    SCOPED.with(|scoped| scoped.borrow_mut().push(index));
    let _scope = Scope;
    f()
}

/// The class index in use: the current thread's, else the process-wide
/// one.
fn current() -> Option<Arc<dyn ClassIndex>> {
    SCOPED
        .with(|scoped| scoped.borrow().last().cloned())
        .or_else(|| {
            DEFAULT
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        })
}

/// What loading `class` gives (a leading `\` is ignored, as by
/// `class_exists()`); without an index, no class is known.
pub fn class_state(class: &str) -> ClassState {
    let class = class.trim_start_matches('\\');
    current().map_or(ClassState::Missing, |index| index.class_state(class))
}

/// The signature hash of `class`, when the index knows it.
pub fn signature_hash(class: &str) -> Option<String> {
    current().and_then(|index| index.signature_hash(class.trim_start_matches('\\')))
}
