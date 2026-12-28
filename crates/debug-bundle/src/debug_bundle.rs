//! Port of Symfony\Bundle\DebugBundle\DebugBundle.php: the bundle, which
//! registers `DumpDataCollectorPass` and, in debug mode, a `dump()` handler
//! that sends the dumps to the dump data collector.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\Bundle\DebugBundle\DependencyInjection\DebugExtension` by
//! name; here [`DebugBundle`] returns it. `build()` also gives the
//! container the constructors of the bundle's services
//! ([`crate::services`]), as PHP's autoloader finds their classes once
//! the bundle is installed.
//!
//! Known difference: the collector takes the source of a dump (file and
//! line) from the Rust caller, the handler of this module, not from the
//! PHP `dump()` call (`debug_backtrace()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle DebugBundle.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Result, to_thrown};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerInterface, InvalidBehavior};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::profiler::services::collector_of;
use symfony_var_dumper::ClonerInterface;
use symfony_var_dumper::var_dumper::{self, Handler};

use crate::dependency_injection::DebugExtension;
use crate::dependency_injection::compiler::DumpDataCollectorPass;
use crate::services::{ServiceObject, SharedVarCloner};

/// `class DebugBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DebugBundle;

impl DebugBundle {
    /// `DebugBundle::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\DebugBundle\\DebugBundle";

    /// `new DebugBundle()`.
    pub fn new() -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self)
    }
}

/// `$container->get($id)`, as a PHP error.
fn service(container: &dyn ContainerInterface, id: &str) -> Result<Value, Thrown> {
    Ok(container
        .get(id, InvalidBehavior::Exception)
        .map_err(to_thrown)?
        .unwrap_or(Value::Null))
}

/// A PHP `TypeError` for a service that is not of the expected class.
fn not_a(id: &str, class: &str) -> Thrown {
    Thrown::new(
        "TypeError",
        format!("The \"{id}\" service is not a {class}."),
        0,
    )
}

/// The handler that the first `dump()` sets: the data collector's
/// `dump($cloner->cloneVar($var))`, with the label in the data's context.
fn collector_handler(container: &dyn ContainerInterface) -> Result<Handler, Thrown> {
    let dumper = service(container, "data_collector.dump")?;
    let dumper = collector_of(&dumper).ok_or_else(|| {
        not_a(
            "data_collector.dump",
            symfony_http_kernel::data_collector::dump_data_collector::CLASS,
        )
    })?;
    let cloner = service(container, "var_dumper.cloner")?;
    let cloner = ServiceObject::<SharedVarCloner>::of(&cloner)
        .ok_or_else(|| not_a("var_dumper.cloner", crate::services::VAR_CLONER))?;

    Ok(Arc::new(move |var: &Value, label: Option<&str>| {
        let mut data = cloner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_var(var);
        if let Some(label) = label {
            let mut context = PhpArray::new();
            context.insert("label", Value::from(label));
            data = data.with_context(context);
        }

        let mut collector = dumper.lock().unwrap_or_else(PoisonError::into_inner);
        let collector = collector
            .as_any_mut()
            .downcast_mut::<DumpDataCollector>()
            .ok_or_else(|| {
                not_a(
                    "data_collector.dump",
                    symfony_http_kernel::data_collector::dump_data_collector::CLASS,
                )
            })?;
        collector.dump(&data)?;
        Ok(Value::Null)
    }))
}

impl BundleSubclass for DebugBundle {
    fn file_name(&self) -> String {
        "vendor://symfony/debug-bundle/DebugBundle.php".to_owned()
    }

    fn boot(bundle: &Bundle<Self>) -> Result<()> {
        let Some(container) = bundle.container() else {
            return Ok(());
        };
        if !container.get_parameter("kernel.debug")?.is_truthy() {
            return Ok(());
        }

        // This code is here to lazy load the dump stack. This default
        // configuration is overridden in CLI mode on 'console.command' event.
        // The dump data collector is used by default, so dump output is sent to
        // the WDT. In a CLI context, if dump is used too soon, the data collector
        // will buffer it, and release it at the end of the script.
        var_dumper::set_handler(Some(Arc::new(move |var: &Value, label: Option<&str>| {
            let handler = collector_handler(container.as_ref())?;
            var_dumper::set_handler(Some(Arc::clone(&handler)));
            handler(var, label)
        })));
        Ok(())
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // parent::build($container) does nothing.
        let _ = bundle;

        // Rust only: the constructors of the bundle's services.
        let mut classes = (*container.class_registry()).clone();
        crate::services::register_classes(&mut classes);
        container.set_class_registry(Arc::new(classes));

        container.add_compiler_pass(
            Pass::new(DumpDataCollectorPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(DebugExtension::new())))
    }
}
