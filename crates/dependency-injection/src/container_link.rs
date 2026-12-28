//! How the services of a container hold it.
//!
//! In PHP a service that asks its container for others later (a router, a
//! service locator) keeps the container, which keeps the service; the
//! cycle collector frees both once nothing else holds either. Here such a
//! service holds a [`ContainerHandle`]. All handles of a container share
//! one link, which does not keep the container while something else does.
//!
//! When the last owner of a container lets it go (a kernel that is shut
//! down, a container variable), the container drops the services it made
//! that hold a handle, or hold a service that does ([`Services::release`]).
//! If no handle is left, nobody holds such a service, and the container is
//! freed. If one is left, a caller holds a service: the container moves
//! into the link, which owns it from then on, and is freed with that
//! service.
//!
//! Differences from PHP, all in a container that outlives its owners:
//! - It does not keep a service that holds a handle: such a service
//!   belongs to who holds it. While someone does, `get()` gives the same
//!   object; after that, `get()` makes it again, without its state. The
//!   services that hold no handle and the ones given to `set()` are kept
//!   with their state.
//! - A service that holds no handle when it is created, and is given one
//!   later (a token storage whose user holds an entity manager), is kept
//!   and keeps the container in turn: `reset()` frees the two. A console
//!   command counts as holding one from the start, since it is given its
//!   application, which holds the command loader.
//!
//! Upstream: none (PHP's cycle collector)

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::ThreadId;
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpObject, Value};

use crate::ordered_map::OrderedMap;

/// How long a handle waits for a container that another thread is
/// dropping.
const MOVE_TIMEOUT: Duration = Duration::from_secs(5);

/// Where the container of a link is.
enum Place<C> {
    /// Something else owns it.
    Owned(Weak<C>),
    /// Its last owner let it go; this thread decides what becomes of it.
    Moving(ThreadId),
    /// The link owns it.
    Held(Arc<C>),
    /// It is freed.
    Gone,
}

struct Link<C> {
    place: Mutex<Place<C>>,
    moved: Condvar,
}

impl<C> Link<C> {
    fn place(&self) -> MutexGuard<'_, Place<C>> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, place: Place<C>) {
        let before = std::mem::replace(&mut *self.place(), place);
        self.moved.notify_all();
        // dropped unlocked: it may be a container
        drop(before);
    }
}

/// What a service holds of its container (see the module).
pub struct ContainerHandle<C>(Arc<Link<C>>);

impl<C> Clone for ContainerHandle<C> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<C> fmt::Debug for ContainerHandle<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContainerHandle").finish_non_exhaustive()
    }
}

impl<C> ContainerHandle<C> {
    /// The container; `None` once it is freed, and while it drops its
    /// services.
    pub fn upgrade(&self) -> Option<Arc<C>> {
        let mut place = self.0.place();
        loop {
            match &*place {
                Place::Owned(container) => {
                    if let Some(container) = container.upgrade() {
                        return Some(container);
                    }
                }
                Place::Held(container) => return Some(Arc::clone(container)),
                Place::Moving(thread) if *thread != std::thread::current().id() => {}
                Place::Moving(_) | Place::Gone => return None,
            }
            // Another thread just dropped the last owner.
            let (guard, timeout) = self
                .0
                .moved
                .wait_timeout(place, MOVE_TIMEOUT)
                .unwrap_or_else(PoisonError::into_inner);
            place = guard;
            if timeout.timed_out() {
                // Not a container that was let go as [`Shared::let_go`] does.
                if matches!(&*place, Place::Owned(container) if container.strong_count() == 0) {
                    *place = Place::Gone;
                }
                return None;
            }
        }
    }
}

/// A container as it knows itself: the `Arc` it is in, and its link while
/// something holds a handle.
pub(crate) struct Shared<C> {
    container: Weak<C>,
    link: Mutex<Weak<Link<C>>>,
}

impl<C> Shared<C> {
    pub(crate) const fn new(container: Weak<C>) -> Self {
        Self {
            container,
            link: Mutex::new(Weak::new()),
        }
    }

    /// The container's `Arc`, while something owns it.
    pub(crate) fn container(&self) -> Option<Arc<C>> {
        self.container.upgrade()
    }

    /// The container's `Arc`, for what does not outlive a call.
    pub(crate) fn weak(&self) -> Weak<C> {
        self.container.clone()
    }

    pub(crate) fn as_ptr(&self) -> *const C {
        self.container.as_ptr()
    }

    /// A handle for a service.
    pub(crate) fn handle(&self) -> ContainerHandle<C> {
        mark_handle();
        self.unmarked_handle()
    }

    /// A handle that the service being created does not get, or that is
    /// noted ([`mark_handle`]) when it does.
    pub(crate) fn unmarked_handle(&self) -> ContainerHandle<C> {
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        ContainerHandle(link.upgrade().unwrap_or_else(|| {
            let new = Arc::new(Link {
                place: Mutex::new(Place::Owned(self.container.clone())),
                moved: Condvar::new(),
            });
            *link = Arc::downgrade(&new);
            new
        }))
    }

    /// For the container's `Drop`: the link to move into, when its last
    /// owner let it go and handles are left.
    pub(crate) fn let_go(&self) -> Option<Survival<C>> {
        if self.container.strong_count() > 0 {
            return None;
        }
        let link = self
            .link
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .upgrade()?;
        link.set(Place::Moving(std::thread::current().id()));
        Some(Survival(link))
    }
}

/// A container being dropped whose link is still held. Dropping this
/// tells the handles that it is gone, unless it was kept.
pub(crate) struct Survival<C>(Arc<Link<C>>);

impl<C> Survival<C> {
    /// Whether a handle is left.
    pub(crate) fn is_held(&self) -> bool {
        Arc::strong_count(&self.0) > 1
    }

    /// What the container knows of itself in its new `Arc`.
    pub(crate) fn shared(&self, container: Weak<C>) -> Shared<C> {
        Shared {
            container,
            link: Mutex::new(Arc::downgrade(&self.0)),
        }
    }

    /// Gives `container` to the link.
    pub(crate) fn keep(self, container: Arc<C>) {
        self.0.set(Place::Held(container));
    }
}

impl<C> Drop for Survival<C> {
    fn drop(&mut self) {
        let moving = matches!(*self.0.place(), Place::Moving(_));
        if moving {
            self.0.set(Place::Gone);
        }
    }
}

/// What the creation of a service used, the creations inside it included.
#[derive(Default)]
pub(crate) struct Creation {
    /// A handle, or a service that holds one.
    holds_handle: bool,
    /// The services stored meanwhile: their map and id.
    stored: Vec<(u64, String)>,
}

thread_local! {
    static CREATIONS: RefCell<Vec<Creation>> = const { RefCell::new(Vec::new()) };
}

/// Notes that the service being created on this thread gets a handle, or a
/// service that may hold one.
pub(crate) fn mark_handle() {
    with_creation(|creation| creation.holds_handle = true);
}

/// Runs `f` without noting the handles it takes.
pub(crate) fn unmarked<R>(f: impl FnOnce() -> R) -> R {
    let innermost = Innermost::begin();
    let result = f();
    let _ = innermost.end();
    result
}

/// `f` on the innermost creation of this thread; `None` without one.
fn with_creation<R>(f: impl FnOnce(&mut Creation) -> R) -> Option<R> {
    CREATIONS
        .try_with(|creations| creations.borrow_mut().last_mut().map(f))
        .ok()
        .flatten()
}

/// The innermost creation of this thread, which ends when this is dropped
/// (also on a panic).
struct Innermost;

impl Innermost {
    fn begin() -> Self {
        CREATIONS.with(|creations| creations.borrow_mut().push(Creation::default()));
        Self
    }

    fn end(self) -> Creation {
        let creation = with_creation(std::mem::take).unwrap_or_default();
        drop(self);
        creation
    }
}

impl Drop for Innermost {
    fn drop(&mut self) {
        let _ = CREATIONS.try_with(|creations| creations.borrow_mut().pop());
    }
}

/// Runs `create`, which creates a service, and gives what it used.
pub(crate) fn creating<R>(create: impl FnOnce() -> R) -> (R, Creation) {
    let innermost = Innermost::begin();
    let result = create();
    let creation = innermost.end();
    if creation.holds_handle {
        mark_handle();
    }
    (result, creation)
}

#[derive(Clone)]
enum Entry {
    Kept {
        service: Value,
        /// It holds a handle or a service that does, or may: its creation
        /// has not ended.
        holds_handle: bool,
    },
    /// The service belongs to who holds it.
    Borrowed(Weak<dyn PhpObject>),
}

impl Entry {
    fn service(&self) -> Option<Value> {
        match self {
            Self::Kept { service, .. } => Some(service.clone()),
            Self::Borrowed(service) => service.upgrade().map(Value::Object),
        }
    }

    /// Stops keeping a service that holds a handle; gives it.
    fn release(&mut self) -> Option<Value> {
        let Self::Kept {
            service: Value::Object(object),
            holds_handle: true,
        } = self
        else {
            return None;
        };
        let borrowed = Self::Borrowed(Arc::downgrade(object));
        std::mem::replace(self, borrowed).service()
    }
}

/// `$service instanceof Command` of symfony/console, which this crate does
/// not depend on.
fn is_command(service: &Value) -> bool {
    matches!(service, Value::Object(object)
        if object.instance_of("Symfony\\Component\\Console\\Command\\Command"))
}

/// `$services` or `$privates` of a container.
#[derive(Clone)]
pub(crate) struct Services {
    key: u64,
    entries: OrderedMap<Entry>,
    /// The container outlives its owners: see the module.
    outlives: bool,
}

impl Default for Services {
    fn default() -> Self {
        static KEYS: AtomicU64 = AtomicU64::new(0);
        Self {
            key: KEYS.fetch_add(1, Ordering::Relaxed),
            entries: OrderedMap::new(),
            outlives: false,
        }
    }
}

impl Services {
    /// `$services[$id] ?? null`.
    pub(crate) fn get(&self, id: &str) -> Option<Value> {
        let entry = self.entries.get(id)?;
        let service = entry.service()?;
        if !matches!(
            entry,
            Entry::Kept {
                holds_handle: false,
                ..
            }
        ) {
            mark_handle();
        }
        Some(service)
    }

    /// `isset($services[$id])`.
    pub(crate) fn contains_key(&self, id: &str) -> bool {
        match self.entries.get(id) {
            Some(Entry::Kept { .. }) => true,
            Some(Entry::Borrowed(service)) => service.strong_count() > 0,
            None => false,
        }
    }

    /// Adds a service that the container did not create.
    pub(crate) fn insert(&mut self, id: &str, service: Value) {
        self.entries.insert(
            id,
            Entry::Kept {
                service,
                holds_handle: false,
            },
        );
    }

    /// Adds a service that the container creates: [`Self::settle`] notes
    /// what it holds when its creation ends.
    pub(crate) fn store(&mut self, id: &str, service: Value) {
        if is_command(&service) {
            mark_handle();
        }
        let mut entry = Entry::Kept {
            service,
            holds_handle: true,
        };
        let stored = with_creation(|creation| creation.stored.push((self.key, id.to_owned())));
        if stored.is_none() && self.outlives {
            // the caller holds the service
            drop(entry.release());
        }
        self.entries.insert(id, entry);
    }

    /// Notes what the services stored by `creation`, which ended, hold.
    /// Gives services the caller drops once it holds no lock.
    #[must_use]
    pub(crate) fn settle(&mut self, creation: &Creation) -> Vec<Value> {
        let mut released = Vec::new();
        for (key, id) in &creation.stored {
            if *key != self.key {
                continue;
            }
            let Some(entry) = self.entries.get_mut(id) else {
                continue;
            };
            if creation.holds_handle {
                if self.outlives {
                    released.extend(entry.release());
                }
            } else if let Entry::Kept { holds_handle, .. } = entry {
                *holds_handle = false;
            }
        }
        released
    }

    /// Stops keeping the services that hold a handle, from now on: the
    /// container lost its owners. Gives them.
    #[must_use]
    pub(crate) fn release(&mut self) -> Vec<Value> {
        self.outlives = true;
        self.entries
            .iter_mut()
            .filter_map(|(_, entry)| entry.release())
            .collect()
    }

    /// Whether the container outlives its owners.
    pub(crate) const fn outlives(&self) -> bool {
        self.outlives
    }

    /// `unset($services[$id])`.
    pub(crate) fn remove(&mut self, id: &str) {
        self.entries.remove(id);
    }

    /// `$services = []`. Gives the services, which the caller drops once
    /// it holds no lock.
    #[must_use]
    pub(crate) fn clear(&mut self) -> Vec<Value> {
        let services = self.iter().map(|(_, service)| service).collect();
        self.entries.clear();
        services
    }

    /// `array_keys($services)`.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().filter(|id| self.contains_key(id))
    }

    fn iter(&self) -> impl Iterator<Item = (&str, Value)> {
        self.entries
            .iter()
            .filter_map(|(id, entry)| Some((id, entry.service()?)))
    }

    /// `array_search($service, $services, true) ?: null`.
    pub(crate) fn id_of(&self, service: &Value) -> Option<String> {
        self.iter()
            .find(|(_, v)| v.identical(service))
            .map(|(id, _)| id.to_owned())
            .filter(|id| !crate::container::is_falsy_id(id))
    }

    /// `$services + $others`: the services.
    pub(crate) fn union(&self, others: &Self) -> Vec<Value> {
        let mut seen = HashSet::new();
        self.iter()
            .chain(others.iter())
            .filter(|(id, _)| seen.insert((*id).to_owned()))
            .map(|(_, service)| service)
            .collect()
    }
}
