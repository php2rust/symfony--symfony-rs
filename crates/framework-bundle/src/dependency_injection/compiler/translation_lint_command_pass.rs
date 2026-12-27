//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationLintCommandPass.php:
//! removes the `lint:translations` command when the translator is not
//! both a `TranslatorInterface` and a `TranslatorBagInterface`.
//!
//! symfony/translation 8.2 has the same pass, which does the work.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TranslationLintCommandPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `TranslationLintCommandPass`.
#[derive(Debug, Clone, Default)]
pub struct TranslationLintCommandPass;

impl TranslationLintCommandPass {
    /// `TranslationLintCommandPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TranslationLintCommandPass";

    /// `new TranslationLintCommandPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TranslationLintCommandPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        symfony_translation::dependency_injection::TranslationLintCommandPass::new()
            .process(container)
    }
}
