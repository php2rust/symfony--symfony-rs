//! Re-entering the shared builder while it creates a service.
//!
//! In PHP, a factory, constructor, method call or configurator that
//! `createService()` runs may call the builder back: it iterates a
//! `RewindableGenerator`, asks a `ServiceLocator` or calls
//! `service_container` (`$this` in the closures `doResolveServices()`
//! creates). Here those closures reach the builder through the
//! `Mutex` the kernel shares it in, which the caller of `get()` already
//! holds. So while user code runs, the builder is parked: moved out of
//! the locked `Mutex` (an unused spare takes its place) into a
//! thread-local slot, where the closures of the same thread find it.
//! After the user code, the builder goes back in place.
//!
//! Upstream: symfony/dependency-injection ContainerBuilder.php

use std::cell::RefCell;
use std::sync::Mutex;

use super::ContainerBuilder;
use crate::container_link::Shared;

/// A parked builder, by the `Mutex` it was moved out of; `None` while it
/// is lent to a closure.
type Slot = (*const Mutex<ContainerBuilder>, Option<ContainerBuilder>);

thread_local! {
    static PARKED: RefCell<Vec<Slot>> = const { RefCell::new(Vec::new()) };
    /// Builders that stand in for parked ones, kept for reuse.
    static SPARES: RefCell<Vec<ContainerBuilder>> = const { RefCell::new(Vec::new()) };
}

/// Puts `builder`, lent from the slot of `owner`, back in that slot.
fn put_back(owner: *const Mutex<ContainerBuilder>, builder: ContainerBuilder) {
    PARKED.with(|parked| {
        if let Some(slot) = parked
            .borrow_mut()
            .iter_mut()
            .rev()
            .find(|(o, b)| std::ptr::eq(*o, owner) && b.is_none())
        {
            slot.1 = Some(builder);
        }
    });
}

/// A builder lent to a closure; it goes back to its slot when dropped,
/// also on a panic.
struct Lent {
    owner: *const Mutex<ContainerBuilder>,
    builder: Option<ContainerBuilder>,
}

impl Drop for Lent {
    fn drop(&mut self) {
        if let Some(builder) = self.builder.take() {
            put_back(self.owner, builder);
        }
    }
}

/// `f` on the builder parked out of `mutex` on this thread; `f` back
/// when there is none.
pub(super) fn with_parked<R, F>(mutex: &Mutex<ContainerBuilder>, f: F) -> Result<R, F>
where
    F: FnOnce(&mut ContainerBuilder) -> R,
{
    let owner = std::ptr::from_ref(mutex);
    let builder = PARKED.with(|parked| {
        parked
            .borrow_mut()
            .iter_mut()
            .rev()
            .find(|(o, b)| std::ptr::eq(*o, owner) && b.is_some())
            .and_then(|(_, b)| b.take())
    });
    let Some(builder) = builder else {
        return Err(f);
    };
    let mut lent = Lent {
        owner,
        builder: Some(builder),
    };
    match lent.builder.as_mut() {
        Some(builder) => Ok(f(builder)),
        None => Err(f),
    }
}

/// Moves the builder back in place, and its spare to the spares, when
/// dropped.
struct Parking<'a> {
    place: &'a mut ContainerBuilder,
    owner: *const Mutex<ContainerBuilder>,
}

impl Drop for Parking<'_> {
    fn drop(&mut self) {
        let builder = PARKED.with(|parked| {
            let mut parked = parked.borrow_mut();
            let position = parked
                .iter()
                .rposition(|(o, b)| std::ptr::eq(*o, self.owner) && b.is_some())?;
            parked.remove(position).1
        });
        if let Some(builder) = builder {
            let spare = std::mem::replace(self.place, builder);
            SPARES.with(|spares| spares.borrow_mut().push(spare));
        }
    }
}

impl ContainerBuilder {
    /// Runs `f` (user code: a factory, a constructor, a method call or a
    /// configurator) with the builder parked, when it is shared, so that
    /// `f` can call it back through the shared `Mutex`. A compiler pass
    /// that calls a method of a service it got from the builder runs the
    /// call in `f`.
    pub fn parked<R>(&mut self, f: impl FnOnce() -> R) -> R {
        let Some(owner) = self.shared.as_ref().map(Shared::as_ptr) else {
            return f();
        };
        let spare = SPARES
            .with(|spares| spares.borrow_mut().pop())
            .unwrap_or_default();
        let builder = std::mem::replace(self, spare);
        PARKED.with(|parked| parked.borrow_mut().push((owner, Some(builder))));
        let _parking = Parking { place: self, owner };
        f()
    }
}
