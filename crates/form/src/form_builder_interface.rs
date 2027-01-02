//! Port of Symfony\Component\Form\FormBuilderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormBuilderInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Error;
use crate::form_config_interface::FormConfigBuilderInterface;
use crate::form_interface::FormRef;

/// A shared form builder.
pub type FormBuilderRef = Arc<dyn FormBuilderInterface>;

/// The child that a builder's `add()` takes: a builder, or a name (with
/// a type and options) resolved when needed.
#[derive(Clone)]
pub enum BuilderChild {
    /// A builder (`FormBuilderInterface`).
    Builder(FormBuilderRef),
    /// A name (`string`).
    Name(String),
}

impl From<FormBuilderRef> for BuilderChild {
    fn from(builder: FormBuilderRef) -> Self {
        Self::Builder(builder)
    }
}

impl From<&str> for BuilderChild {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

/// `FormBuilderInterface`: builds a form and its children.
pub trait FormBuilderInterface: FormConfigBuilderInterface {
    /// `add($child, $type, $options)`: the builder itself (`return
    /// $this`).
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked.
    fn add(
        &self,
        child: BuilderChild,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<&dyn FormBuilderInterface, Error>;

    /// `create($name, $type, $options)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked; what the form
    /// factory throws.
    fn create(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error>;

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a name without a child.
    fn get(&self, name: &str) -> Result<FormBuilderRef, Error>;

    /// `remove($name)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked.
    fn remove(&self, name: &str) -> Result<(), Error>;

    /// `has($name)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked.
    fn has(&self, name: &str) -> Result<bool, Error>;

    /// `all()`: the children, resolved.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked; what resolving
    /// a child throws.
    fn all(&self) -> Result<Vec<(String, FormBuilderRef)>, Error>;

    /// `count()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` once the builder is locked.
    fn count(&self) -> Result<usize, Error>;

    /// `getForm()`.
    ///
    /// # Errors
    ///
    /// What building the form throws.
    fn get_form(&self) -> Result<FormRef, Error>;

    /// This builder, shared: for a form type of an application's own
    /// class, which gets the builder as a PHP object. `None` for a builder
    /// that no form type made.
    fn shared(&self) -> Option<FormBuilderRef> {
        None
    }

    /// Lets the builder know the handle that [`Self::shared`] gives.
    fn set_shared(&self, this: &FormBuilderRef) {
        let _ = this;
    }
}
