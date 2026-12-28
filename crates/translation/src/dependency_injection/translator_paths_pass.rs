//! Port of Symfony\Component\Translation\DependencyInjection\TranslatorPathsPass.php:
//! gives the translation commands the files of the classes whose services
//! (or controllers) use the translator.
//!
//! The files are what the class metadata of the container's class
//! registry gives (`getFileName()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/TranslatorPathsPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::Argument;
use symfony_dependency_injection::class_metadata::ClassKind;
use symfony_dependency_injection::compiler::{
    AbstractRecursivePass, CompilerPassInterface, RecursivePassState, recursive_process,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::translator_pass::kernel_argument;

/// `ServiceLocator::class`.
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

/// `TraceableValueResolver::class`.
const TRACEABLE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\TraceableValueResolver";

/// `class TranslatorPathsPass extends AbstractRecursivePass`.
#[derive(Debug, Default)]
pub struct TranslatorPathsPass {
    state: RecursivePassState,
    /// `$level`.
    level: usize,
    /// `$paths`: the classes, in order, each once.
    paths: Vec<Option<String>>,
    /// `$definitions`.
    definitions: Vec<Definition>,
    /// `$controllers`: per locator id, the controller classes.
    controllers: Vec<(String, Vec<Option<String>>)>,
}

impl TranslatorPathsPass {
    /// `TranslatorPathsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslatorPathsPass";

    /// `new TranslatorPathsPass()`.
    pub fn new() -> Self {
        let mut pass = Self::default();
        // `protected bool $skipScalars = true`.
        pass.state.skip_scalars = true;
        pass
    }

    /// `$this->paths[$class] = true`.
    fn add_path(&mut self, class: Option<String>) {
        if !self.paths.contains(&class) {
            self.paths.push(class);
        }
    }

    /// The part of `process()` in the `try` block.
    fn collect(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for (controller, argument) in find_controller_arguments(container)?.iter() {
            let controller = String::from_utf8_lossy(&controller.bytes()).into_owned();
            // `substr($controller, 0, strpos($controller, ':') ?: \strlen($controller))`.
            let id = match controller.find(':') {
                Some(position) if position > 0 => &controller[..position],
                _ => controller.as_str(),
            };
            if container.has_definition(id) {
                // `[$locatorRef] = $argument->getValues()`.
                let values = Argument::from_value(argument).map_or_default(|a| a.values());
                let locator = values.values().next().map_or_default(string_of);
                let class = container.get_definition(id)?.class();
                match self.controllers.iter_mut().find(|(l, _)| *l == locator) {
                    Some((_, classes)) => {
                        if !classes.contains(&class) {
                            classes.push(class);
                        }
                    }
                    None => self.controllers.push((locator, vec![class])),
                }
            }
        }

        recursive_process(self, container)?;

        let mut paths = Vec::new();
        let registry = container.class_registry();
        for class in std::mem::take(&mut self.paths) {
            let Some(r) = container.get_reflection_class(class.as_deref(), true)? else {
                continue;
            };
            if r.kind == ClassKind::Interface {
                continue;
            }
            paths.push(r.file.clone().map_or(Value::Bool(false), Value::from));
            for name in &r.traits {
                let file = registry.class(name).and_then(|t| t.file.clone());
                paths.push(file.map_or(Value::Bool(false), Value::from));
            }
        }
        if !paths.is_empty() {
            for (id, index) in [
                ("console.command.translation_debug", 6),
                ("console.command.translation_extract", 7),
            ] {
                if container.has_definition(id) {
                    let definition = container.get_definition(id)?;
                    let index = index + kernel_argument(&definition);
                    // `array_merge()` of two lists.
                    let current = match definition.argument(index)? {
                        Value::Array(array) => array,
                        _ => PhpArray::new(),
                    };
                    let merged =
                        PhpArray::list(current.values().cloned().chain(paths.iter().cloned()));
                    definition.replace_argument(index, Value::Array(merged))?;
                }
            }
        }

        Ok(())
    }
}

/// `(string) $value` for a service id or a `Reference`.
fn string_of(value: &Value) -> String {
    match Reference::from_value(value) {
        Some(reference) => reference.id().to_string(),
        None => value
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned()),
    }
}

/// `findControllerArguments($container)`.
fn find_controller_arguments(container: &ContainerBuilder) -> Result<PhpArray> {
    if !container.has("argument_resolver.service") {
        return Ok(PhpArray::new());
    }
    let mut resolver_def = container.find_definition("argument_resolver.service")?;

    if resolver_def.class().as_deref() == Some(TRACEABLE_VALUE_RESOLVER) {
        let inner = resolver_def.argument(0)?;
        let id = string_of(&inner);
        resolver_def = container.get_definition(&id)?;
    }

    let mut argument = resolver_def.argument(0)?;
    if let Some(reference) = Reference::from_value(&argument) {
        argument = container.get_definition(reference.id())?.to_value();
    }

    let definition = Definition::from_value(&argument).ok_or_else(|| {
        symfony_dependency_injection::exception::Error::logic(
            "Call to a member function getArgument() on array",
        )
    })?;
    Ok(match definition.argument(0)? {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    })
}

impl CompilerPassInterface for TranslatorPathsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("translator") {
            return Ok(());
        }

        let result = self.collect(container);
        // `finally`.
        self.level = 0;
        self.paths.clear();
        self.definitions.clear();
        result
    }
}

impl AbstractRecursivePass for TranslatorPathsPass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        if let Some(reference) = Reference::from_value(&value) {
            if reference.id() == "translator" {
                for i in (0..self.level).rev() {
                    let class = self.definitions[i].class();

                    if class.as_deref() == Some(SERVICE_LOCATOR) {
                        let current = self.state.current_id.clone().unwrap_or_default();
                        let Some((_, classes)) =
                            self.controllers.iter().find(|(l, _)| *l == current)
                        else {
                            continue;
                        };
                        for class in classes.clone() {
                            self.add_path(class);
                        }
                    } else {
                        self.add_path(class);
                    }

                    break;
                }
            }

            return Ok(value);
        }

        if let Some(definition) = Definition::from_value(&value) {
            self.definitions.truncate(self.level);
            self.definitions.push(definition);
            self.level += 1;
            let value = self.parent_process_value(container, value, is_root);
            self.level -= 1;
            self.definitions.truncate(self.level);

            return value;
        }

        self.parent_process_value(container, value, is_root)
    }
}
