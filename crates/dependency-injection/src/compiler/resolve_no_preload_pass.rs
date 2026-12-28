//! Port of Symfony\Component\DependencyInjection\Compiler\ResolveNoPreloadPass.php.
//!
//! Propagates the `container.no_preload` tag: every service that no
//! public service reaches without crossing a `container.no_preload` one
//! gets the tag.
//!
//! Upstream: symfony/dependency-injection Compiler/ResolveNoPreloadPass.php

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_recursive_pass::{AbstractRecursivePass, RecursivePassState};
use super::compiler_pass_interface::CompilerPassInterface;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::Result;
use crate::reference::Reference;

const DO_PRELOAD_TAG: &str = ".container.do_preload";

/// `ResolveNoPreloadPass`.
#[derive(Debug, Clone)]
pub struct ResolveNoPreloadPass {
    state: RecursivePassState,
    resolved_ids: HashSet<String>,
    pending_ids: Vec<String>,
}

impl Default for ResolveNoPreloadPass {
    fn default() -> Self {
        Self::new()
    }
}

impl ResolveNoPreloadPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Compiler\\ResolveNoPreloadPass";

    pub fn new() -> Self {
        let mut state = RecursivePassState::default();
        state.skip_scalars = true;
        Self {
            state,
            resolved_ids: HashSet::new(),
            pending_ids: Vec::new(),
        }
    }

    fn walk(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for (id, definition) in container.get_definitions().iter() {
            if definition.is_public() && !self.resolved_ids.contains(id) {
                self.add_pending(id.to_string());
            }
        }

        for alias in container.get_aliases().values() {
            let id = alias.id();
            if alias.is_public()
                && !self.resolved_ids.contains(&id)
                && container.has_definition(&id)
            {
                self.add_pending(id);
            }
        }

        while let Some(id) = self.pending_ids.pop() {
            let definition = container.get_definition(&id)?;
            self.process_value(container, definition.to_value(), true)?;
        }
        Ok(())
    }

    /// `$this->resolvedIds[$id] = true; $this->pendingIds[] = $id;`.
    fn add_pending(&mut self, id: String) {
        self.resolved_ids.insert(id.clone());
        self.pending_ids.push(id);
    }
}

impl CompilerPassInterface for ResolveNoPreloadPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let result = self.walk(container);
        self.resolved_ids.clear();
        self.pending_ids.clear();
        result?;

        for definition in container.get_definitions().values() {
            if definition.has_tag(DO_PRELOAD_TAG) {
                definition.clear_tag(DO_PRELOAD_TAG);
            } else if !definition.is_deprecated() && !definition.has_errors() {
                definition.add_tag("container.no_preload", PhpArray::new());
            }
        }
        Ok(())
    }
}

impl AbstractRecursivePass for ResolveNoPreloadPass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        if let Some(reference) = Reference::from_value(&value)
            && reference.invalid_behavior() != InvalidBehavior::IgnoreUninitialized
            && container.has_definition(reference.id())
        {
            let id = reference.id().to_string();
            let definition = container.get_definition(&id)?;

            if !self.resolved_ids.contains(&id) && definition.is_private() {
                self.add_pending(id);
            }

            return Ok(value);
        }

        let Some(definition) = Definition::from_value(&value) else {
            return self.parent_process_value(container, value, is_root);
        };

        if definition.has_tag("container.no_preload")
            || definition.is_deprecated()
            || definition.has_errors()
        {
            return Ok(value);
        }

        if is_root {
            definition.add_tag(DO_PRELOAD_TAG, PhpArray::new());
        }

        self.parent_process_value(container, value, is_root)
    }
}
