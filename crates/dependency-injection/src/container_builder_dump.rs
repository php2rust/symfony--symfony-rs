//! A compiled builder dumped in memory, and containers loaded from the
//! dump: what `PhpDumper` writes and `require` of the file gives, without
//! the PHP code in between.
//!
//! [`ContainerBuilder::dump`] keeps the definitions, aliases, parameters,
//! removed ids and env placeholders, and refuses what `PhpDumper` refuses
//! (`dumper::php_dumper_rules`, the rules the Rust emitter shares): an
//! object or a resource among them, a PHP `Closure` included. Services
//! are not kept. [`DumpedContainer::load`] gives a new container each
//! time, whose services, env vars and definitions are its own.
//!
//! What stands for PHP code is shared by all containers loaded from a
//! dump, as they share the classes in PHP: the [`ClassRegistry`] with the
//! Rust closures that create services, the bundle classes, the proxy
//! instantiator and the expression language providers. **A closure in the
//! class registry that captures mutable state** (a counter, a kernel's
//! own object) **shares that state between the containers**, as a static
//! property would in PHP.
//!
//! Upstream: none

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use symfony_config::resource::class_index::ClassIndex;

use super::ContainerBuilder;
use crate::alias::Alias;
use crate::class_metadata::ClassRegistry;
use crate::definition::Definition;
use crate::dumper::deep_copy::DeepCopy;
use crate::dumper::php_dumper_rules;
use crate::exception::Result;
use crate::expression_language::Provider;
use crate::id_map::IdMap;
use crate::kernel::BundleClasses;
use crate::lazy_proxy::InstantiatorInterface;
use crate::parameter_bag::{EnvPlaceholderMap, ParameterBag};

/// The compiled container that `PhpDumper` would have written.
pub struct DumpedContainer {
    /// With the build parameters.
    parameters: ParameterBag,
    /// Without the synthetic services but `service_container`.
    definitions: IdMap<Definition>,
    aliases: IdMap<Alias>,
    synthetic_ids: Arc<HashSet<String>>,
    removed_ids: IdMap<bool>,
    env_placeholders: EnvPlaceholderMap,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    proxy_instantiator: Option<Arc<dyn InstantiatorInterface + Send + Sync>>,
    expression_language_providers: Vec<Provider>,
}

impl fmt::Debug for DumpedContainer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DumpedContainer")
            .field("definitions", &self.definitions)
            .field("aliases", &self.aliases)
            .field("parameters", self.parameters.all())
            .finish_non_exhaustive()
    }
}

/// Copies of `definitions` and `aliases` that share nothing mutable.
fn copy(
    definitions: &IdMap<Definition>,
    aliases: &IdMap<Alias>,
) -> (IdMap<Definition>, IdMap<Alias>) {
    let mut copy = DeepCopy::default();
    (
        definitions
            .iter()
            .map(|(id, definition)| (id, copy.definition(definition)))
            .collect(),
        aliases
            .iter()
            .map(|(id, alias)| (id, alias.clone_object()))
            .collect(),
    )
}

/// The parameters as `new FrozenParameterBag()` gets them from the dump.
fn copy_parameters(parameters: &ParameterBag) -> ParameterBag {
    ParameterBag::frozen(
        DeepCopy::default().array(parameters.all()),
        parameters.all_deprecated().to_vec(),
        parameters.all_non_empty().to_vec(),
    )
}

impl ContainerBuilder {
    /// `(new PhpDumper($this))->dump(['build_time' => $buildTime])`, in
    /// memory.
    pub fn dump(&self, build_time: i64) -> Result<DumpedContainer> {
        php_dumper_rules::check(self)?;

        let synthetic_ids: HashSet<String> = self
            .definitions
            .iter()
            .filter(|(id, definition)| *id != "service_container" && definition.is_synthetic())
            .map(|(id, _)| id.to_owned())
            .collect();
        let (mut definitions, aliases) = copy(&self.definitions, &self.alias_definitions);
        for id in &synthetic_ids {
            definitions.remove(id);
        }
        let mut parameters = copy_parameters(&self.parameter_bag);
        parameters.add_build_parameters(&self.build_parameters(build_time));
        Ok(DumpedContainer {
            parameters,
            definitions,
            aliases,
            synthetic_ids: Arc::new(synthetic_ids),
            removed_ids: self.removed_ids.clone(),
            env_placeholders: self.env_placeholders.clone(),
            classes: Arc::clone(&self.classes),
            bundle_classes: self.bundle_classes.clone(),
            proxy_instantiator: self.proxy_instantiator.clone(),
            expression_language_providers: self.expression_language_providers.clone(),
        })
    }
}

impl DumpedContainer {
    /// The classes the container's class resources are checked against.
    pub(crate) fn class_index(&self) -> Arc<dyn ClassIndex> {
        Arc::clone(&self.classes) as _
    }

    /// `new $class()` of the dumped container: compiled, with no service
    /// yet. Its env vars are read when a service or a parameter needs
    /// them, through the resolver the caller sets
    /// ([`ContainerBuilder::set_env_var_resolver`]). It must be shared
    /// before it creates services that hold the container
    /// ([`ContainerBuilder::set_shared`]).
    #[must_use]
    pub fn load(&self) -> ContainerBuilder {
        let mut container = ContainerBuilder::with_parameter_bag(copy_parameters(&self.parameters));
        let (definitions, aliases) = copy(&self.definitions, &self.aliases);
        container.definitions = definitions;
        container.alias_definitions = aliases;
        container.synthetic_ids = Arc::clone(&self.synthetic_ids);
        container.removed_ids = self.removed_ids.clone();
        container.env_placeholders = self.env_placeholders.clone();
        container.classes = Arc::clone(&self.classes);
        container.bundle_classes = self.bundle_classes.clone();
        container
            .proxy_instantiator
            .clone_from(&self.proxy_instantiator);
        container
            .expression_language_providers
            .clone_from(&self.expression_language_providers);
        container.track_resources = false;
        container.compiled = true;
        container.run_as_dumped_container();
        container
    }
}
