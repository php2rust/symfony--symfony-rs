//! Port of Symfony\Component\Mime\DependencyInjection\AddMimeTypeGuesserPass.php:
//! registers the `mime.mime_type_guesser` services with `mime_types`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime DependencyInjection/AddMimeTypeGuesserPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class AddMimeTypeGuesserPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddMimeTypeGuesserPass;

impl AddMimeTypeGuesserPass {
    /// `AddMimeTypeGuesserPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mime\\DependencyInjection\\AddMimeTypeGuesserPass";

    /// `new AddMimeTypeGuesserPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddMimeTypeGuesserPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("mime_types") {
            return Ok(());
        }
        let definition = container.find_definition("mime_types")?;
        let mut id = None;
        for tagged in container
            .find_tagged_service_ids("mime.mime_type_guesser", true)?
            .keys()
        {
            definition.add_method_call(
                "registerGuesser",
                PhpArray::list([Value::from(Reference::new(tagged))]),
                false,
            )?;
            id = Some(tagged.to_owned());
        }
        if id.is_some() {
            definition.set_public(true);
        }
        Ok(())
    }
}
