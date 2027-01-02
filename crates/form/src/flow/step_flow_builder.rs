//! Port of Symfony\Component\Form\Flow\StepFlowBuilder.php (with
//! StepFlowBuilderConfigInterface.php and StepFlowConfigInterface.php).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/StepFlowBuilder.php Flow/StepFlowBuilderConfigInterface.php Flow/StepFlowConfigInterface.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::exception::{Class, Error};

/// `FormType::class`.
pub(super) const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// The message once the step builder is locked.
const LOCKED: &str = "StepFlowBuilder methods cannot be accessed anymore once the builder is turned into a StepFlowConfigInterface instance.";

/// What changes on a step builder.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
struct State {
    locked: bool,
    priority: i64,
    skip: Option<Callable>,
    children: Vec<(String, StepRef)>,
    group: bool,
}

/// `StepFlowBuilder`: a step of a flow (its name, form type, options,
/// priority, skip condition and child steps).
#[derive(Debug)]
pub struct StepFlowBuilder {
    name: String,
    type_: String,
    options: PhpArray,
    state: Mutex<State>,
}

/// A shared step (builder or config).
pub type StepRef = Arc<StepFlowBuilder>;

/// `$steps[$step->getName()] = $step`.
pub(super) fn put_step(steps: &mut Vec<(String, StepRef)>, step: StepRef) {
    match steps.iter_mut().find(|(name, _)| name == step.get_name()) {
        Some(entry) => entry.1 = step,
        None => steps.push((step.get_name().to_owned(), step)),
    }
}

/// The step of a name: first among the steps themselves, then in the
/// child steps of each.
pub(super) fn find_step(steps: &[(String, StepRef)], name: &str) -> Option<StepRef> {
    steps
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, step)| Arc::clone(step))
        .or_else(|| {
            steps
                .iter()
                .find_map(|(_, step)| find_step(&step.get_steps(), name))
        })
}

impl StepFlowBuilder {
    /// `new StepFlowBuilder($name, $type, $options)`.
    pub fn new(name: &str, type_: &str, options: PhpArray) -> StepRef {
        Arc::new(Self {
            name: name.to_owned(),
            type_: type_.to_owned(),
            options,
            state: Mutex::default(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        if self.state().locked {
            return Err(Error::new(Class::BadMethodCall, LOCKED));
        }
        Ok(())
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getType()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn get_type(&self) -> Result<&str, Error> {
        self.check_unlocked()?;
        Ok(&self.type_)
    }

    /// `getOptions()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn get_options(&self) -> Result<PhpArray, Error> {
        self.check_unlocked()?;
        Ok(self.options.clone())
    }

    /// `getPriority()`.
    pub fn get_priority(&self) -> i64 {
        self.state().priority
    }

    /// `setPriority($priority)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn set_priority(&self, priority: i64) -> Result<&Self, Error> {
        self.check_unlocked()?;
        self.state().priority = priority;
        Ok(self)
    }

    /// `getSkip()`.
    pub fn get_skip(&self) -> Option<Callable> {
        self.state().skip.clone()
    }

    /// `isSkipped($data)`.
    ///
    /// # Errors
    ///
    /// What the skip closure throws.
    pub fn is_skipped(&self, data: &Value) -> Result<bool, Error> {
        let Some(skip) = self.get_skip() else {
            return Ok(false);
        };

        Ok(skip.call(std::slice::from_ref(data))?.is_truthy())
    }

    /// `setSkip($skip)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn set_skip(&self, skip: Option<Callable>) -> Result<&Self, Error> {
        self.check_unlocked()?;
        self.state().skip = skip;
        Ok(self)
    }

    /// `setGroup($group)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn set_group(&self, group: bool) -> Result<&Self, Error> {
        self.check_unlocked()?;
        self.state().group = group;
        Ok(self)
    }

    /// `isGroup()`.
    pub fn is_group(&self) -> bool {
        self.state().group
    }

    /// `addStep($name, $type, $options, $skip, $priority)`: a child step.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn add_step(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
        skip: Option<Callable>,
        priority: i64,
    ) -> Result<&Self, Error> {
        self.check_unlocked()?;
        let step = Self::new(name, type_.unwrap_or(FORM_TYPE), options);
        step.set_skip(skip)?.set_priority(priority)?;
        self.add_step_builder(step)
    }

    /// `addStep($step)` with a `StepFlowBuilderConfigInterface`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn add_step_builder(&self, step: StepRef) -> Result<&Self, Error> {
        self.check_unlocked()?;
        put_step(&mut self.state().children, step);
        Ok(self)
    }

    /// `removeStep($name)`.
    pub fn remove_step(&self, name: &str) -> &Self {
        self.state().children.retain(|(n, _)| n != name);
        self
    }

    /// `getSteps()`: the child steps, the highest priority first.
    pub fn get_steps(&self) -> Vec<(String, StepRef)> {
        let mut steps = self.state().children.clone();
        steps.sort_by_key(|(_, step)| std::cmp::Reverse(step.get_priority()));
        steps
    }

    /// `hasStep($name)`, at any depth.
    pub fn has_step(&self, name: &str) -> bool {
        find_step(&self.get_steps(), name).is_some()
    }

    /// `getStep($name)`, at any depth.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown step.
    pub fn get_step(&self, name: &str) -> Result<StepRef, Error> {
        find_step(&self.get_steps(), name).ok_or_else(|| {
            Error::new(
                Class::InvalidArgument,
                format!(
                    "Sub step \"{name}\" does not exist in \"{}\" step.",
                    self.name
                ),
            )
        })
    }

    /// `getStepConfig()`: a locked copy.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once locked.
    pub fn get_step_config(&self) -> Result<StepRef, Error> {
        self.check_unlocked()?;

        // This method should be idempotent, so clone the builder
        let mut state = self.state().clone();
        state.locked = true;

        // uasort() is stable
        state
            .children
            .sort_by_key(|(_, step)| std::cmp::Reverse(step.get_priority()));

        for (_, step) in &mut state.children {
            *step = step.get_step_config()?;
        }

        Ok(Arc::new(Self {
            name: self.name.clone(),
            type_: self.type_.clone(),
            options: self.options.clone(),
            state: Mutex::new(state),
        }))
    }
}
