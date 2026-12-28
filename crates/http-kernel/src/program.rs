//! The PHP program an application declares for the services a container
//! creates: the classes and functions its controllers are
//! ([`ClassRegistry`]) and its enums (a [`Registry`]). PHP knows them
//! from its autoloader; a converted application declares them once per
//! thread, before its kernel handles requests, and the container's
//! controller and value resolvers read them when they are created.
//!
//! Upstream: none

use std::cell::RefCell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;

use crate::controller_resolver::ClassRegistry;

/// The declared program.
#[derive(Debug, Clone)]
pub struct Program {
    /// The classes and functions.
    pub classes: Arc<ClassRegistry>,
    /// The enums.
    pub enums: Arc<Registry>,
}

impl Program {
    /// The program of `classes` and `enums`, with the classes of the
    /// services this crate creates (`ErrorController`) declared in it.
    pub fn new(mut classes: ClassRegistry, enums: Registry) -> Self {
        crate::services::declare_classes(&mut classes);
        Self {
            classes: Arc::new(classes),
            enums: Arc::new(enums),
        }
    }
}

impl Default for Program {
    /// Only `stdClass` and the services' classes.
    fn default() -> Self {
        Self::new(ClassRegistry::new(), Registry::default())
    }
}

thread_local! {
    static PROGRAM: RefCell<Program> = RefCell::new(Program::default());
}

/// Declares this thread's program: the services created after this see
/// it.
pub fn declare(program: Program) {
    PROGRAM.with(|p| *p.borrow_mut() = program);
}

/// This thread's program; the default one until one is declared.
pub fn current() -> Program {
    PROGRAM.with(|p| p.borrow().clone())
}
