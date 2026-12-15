//! Port of Symfony\Component\Form\Flow\StepFlowBuilder.php (with
//! StepFlowBuilderConfigInterface.php and StepFlowConfigInterface.php).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/StepFlowBuilder.php Flow/StepFlowBuilderConfigInterface.php Flow/StepFlowConfigInterface.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{PhpArray, Value};

use crate::callable::Callable;
use crate::exception::{Class, Error};

/// The message once the step builder is locked.
const LOCKED: &str = "StepFlowBuilder methods cannot be accessed anymore once the builder is turned into a StepFlowConfigInterface instance.";

/// What changes on a step builder.
#[derive(Debug, Clone, Default)]
struct State {
    locked: bool,
    priority: i64,
    skip: Option<Callable>,
}

/// `StepFlowBuilder`: a step of a flow (its name, form type, options,
/// priority and skip condition).
#[derive(Debug)]
pub struct StepFlowBuilder {
    name: String,
    type_: String,
    options: PhpArray,
    state: Mutex<State>,
}

/// A shared step (builder or config).
pub type StepRef = Arc<StepFlowBuilder>;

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
        Ok(Arc::new(Self {
            name: self.name.clone(),
            type_: self.type_.clone(),
            options: self.options.clone(),
            state: Mutex::new(state),
        }))
    }
}
