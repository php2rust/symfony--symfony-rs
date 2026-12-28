//! Port of InlineServiceConfigurator.php: `inline_service(Class::class)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/InlineServiceConfigurator.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::traits::Configurator;
use super::{NS, definition_taken};
use crate::definition::Definition;
use crate::exception::Result;

#[derive(Debug)]
pub(crate) struct Data {
    definition: Mutex<Option<Definition>>,
}

impl Data {
    fn lock(&self) -> MutexGuard<'_, Option<Definition>> {
        self.definition
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for Data {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\InlineServiceConfigurator"
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "definition",
            self.lock()
                .as_ref()
                .map_or(Value::Null, Definition::to_value),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == format!("{NS}AbstractConfigurator")
    }
}

/// `InlineServiceConfigurator`: a PHP object, so that it can sit in an
/// argument array until `processValue()` takes its definition (the
/// definition is then `null`, as upstream sets it).
#[derive(Debug, Clone)]
pub struct InlineServiceConfigurator(Arc<Data>);

impl InlineServiceConfigurator {
    pub const FACTORY: &'static str = "service";

    /// `new InlineServiceConfigurator($definition)`.
    pub fn new(definition: Definition) -> Self {
        Self(Arc::new(Data {
            definition: Mutex::new(Some(definition)),
        }))
    }

    /// The configurator, when `value` is one.
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Object(object) => {
                object.downcast_ref::<Data>()?;
                let object: Arc<dyn std::any::Any + Send + Sync> = object.clone();
                object.downcast::<Data>().ok().map(Self)
            }
            _ => None,
        }
    }

    /// `$this->definition` (`None` once taken).
    pub fn definition_handle(&self) -> Option<Definition> {
        self.0.lock().clone()
    }

    /// `$def = $value->definition; $value->definition = null;`.
    pub(crate) fn take_definition(&self) -> Option<Definition> {
        self.0.lock().take()
    }
}

impl From<InlineServiceConfigurator> for Value {
    fn from(inline: InlineServiceConfigurator) -> Self {
        Self::Object(inline.0)
    }
}

impl Configurator for InlineServiceConfigurator {
    fn definition(&self, method: &str) -> Result<Definition> {
        self.definition_handle()
            .ok_or_else(|| definition_taken(method))
    }

    fn replace_definition(&mut self, definition: Definition) {
        *self.0.lock() = Some(definition);
    }

    fn id(&self) -> Option<String> {
        Some("[inline]".to_string())
    }
}

argument_trait!(InlineServiceConfigurator);
autowire_trait!(InlineServiceConfigurator);
bind_trait!(InlineServiceConfigurator);
call_trait!(InlineServiceConfigurator);
configurator_trait!(InlineServiceConfigurator);
constructor_trait!(InlineServiceConfigurator);
factory_trait!(InlineServiceConfigurator);
file_trait!(InlineServiceConfigurator);
lazy_trait!(InlineServiceConfigurator);
parent_trait!(InlineServiceConfigurator);
property_trait!(InlineServiceConfigurator);
tag_trait!(InlineServiceConfigurator);
