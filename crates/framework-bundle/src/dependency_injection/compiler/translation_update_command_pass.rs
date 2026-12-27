//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationUpdateCommandPass.php:
//! removes the `translation:extract` command when the translation writer
//! has no `getFormats()` method.
//!
//! symfony/translation 8.2 has the same pass, which does the work.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TranslationUpdateCommandPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `TranslationUpdateCommandPass`.
#[derive(Debug, Clone, Default)]
pub struct TranslationUpdateCommandPass;

impl TranslationUpdateCommandPass {
    /// `TranslationUpdateCommandPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TranslationUpdateCommandPass";

    /// `new TranslationUpdateCommandPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TranslationUpdateCommandPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        symfony_translation::dependency_injection::TranslationUpdateCommandPass::new()
            .process(container)
    }
}
