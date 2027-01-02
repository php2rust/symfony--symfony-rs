//! Port of Symfony\Bridge\Twig\Extension\ProfilerExtension.php: Twig's
//! `ProfilerExtension`, which also times each template profile with a
//! stopwatch event (category `template`).
//!
//! Twig's class is [`twig::extension::profiler::ProfilerExtension`]; this
//! subclass keeps one and gives the hooks the compiled templates call
//! ([`Extension::profiler`]). Its node visitor is Twig's, of this class's
//! name (`static::class`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/ProfilerExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the profiles and the stopwatch are shared, as PHP objects are"
)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use symfony_stopwatch::{Stopwatch, StopwatchEvent};
use twig::extension::Extension;
use twig::extension::profiler::{ProfilerExtension as BaseProfilerExtension, ProfilerHooks};
use twig::node_visitor::NodeVisitor;
use twig::profiler::Profile;
use twig::profiler::node_visitor::ProfilerNodeVisitor;

/// `Symfony\Bridge\Twig\Extension\ProfilerExtension`.
pub struct ProfilerExtension {
    parent: BaseProfilerExtension,
    stopwatch: Option<Arc<Stopwatch>>,
    /// `$events`: the event of each template profile entered and not yet
    /// left (an `SplObjectStorage`, by profile identity).
    events: RefCell<Vec<(Rc<Profile>, StopwatchEvent)>>,
    /// `$activeProfiles`.
    active_profiles: RefCell<Vec<Rc<Profile>>>,
}

impl ProfilerExtension {
    /// `Symfony\Bridge\Twig\Extension\ProfilerExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\ProfilerExtension";

    /// `new ProfilerExtension($profile, $stopwatch)`.
    #[must_use]
    pub fn new(profile: Rc<Profile>, stopwatch: Option<Arc<Stopwatch>>) -> Self {
        Self {
            parent: BaseProfilerExtension::new(profile),
            stopwatch,
            events: RefCell::new(Vec::new()),
            active_profiles: RefCell::new(Vec::new()),
        }
    }

    /// `reset()`: leaves the profiles of the templates that failed.
    pub fn reset(&self) {
        // Twig doesn't leave the profiles of the templates that throw
        loop {
            let profile = self.active_profiles.borrow_mut().pop();
            let Some(profile) = profile else {
                break;
            };
            self.parent.leave(&profile);
        }

        self.events.borrow_mut().clear();
    }
}

impl ProfilerHooks for ProfilerExtension {
    /// `enter($profile)`: a template profile starts the stopwatch event of
    /// its name, then `parent::enter()`.
    fn enter(&self, profile: &Rc<Profile>) {
        if let Some(stopwatch) = &self.stopwatch
            && profile.is_template()
        {
            let name = String::from_utf8_lossy(profile.name());
            let event = stopwatch.start(&name, Some("template"));
            let mut events = self.events.borrow_mut();
            match events.iter_mut().find(|(p, _)| Rc::ptr_eq(p, profile)) {
                Some(entry) => entry.1 = event,
                None => events.push((Rc::clone(profile), event)),
            }
        }

        self.active_profiles.borrow_mut().push(Rc::clone(profile));
        self.parent.enter(profile);
    }

    /// `leave($profile)`: `parent::leave()`, then a template profile stops
    /// its event.
    fn leave(&self, profile: &Rc<Profile>) {
        self.active_profiles.borrow_mut().pop();
        self.parent.leave(profile);

        if self.stopwatch.is_some() && profile.is_template() {
            let mut events = self.events.borrow_mut();
            if let Some(i) = events.iter().position(|(p, _)| Rc::ptr_eq(p, profile)) {
                let (_, event) = events.remove(i);
                // The event was started by `enter()`: stopping it cannot
                // fail (no `LogicException` for an event without a
                // started period).
                let _ = event.stop();
            }
        }
    }
}

impl Extension for ProfilerExtension {
    fn name(&self) -> &'static str {
        Self::CLASS
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(ProfilerNodeVisitor::new(Self::CLASS))]
    }

    fn profiler(&self) -> Option<&dyn ProfilerHooks> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
