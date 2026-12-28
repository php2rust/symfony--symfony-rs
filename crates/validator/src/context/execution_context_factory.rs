//! Port of Symfony\Component\Validator\Context\ExecutionContextFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Context/ExecutionContextFactory.php Context/ExecutionContextFactoryInterface.php

use php2rs_compatibility_tools::value::Value;

use crate::context::execution_context::{ExecutionContext, TranslatorRef, ValidatorRef};
use crate::violation::constraint_violation_builder::TranslationDomain;

/// `ExecutionContextFactoryInterface`.
pub trait ExecutionContextFactoryInterface: Send + Sync {
    /// `createContext($validator, $root)`.
    fn create_context(&self, validator: ValidatorRef, root: Value) -> ExecutionContext;
}

/// `ExecutionContextFactory`.
#[derive(Clone)]
pub struct ExecutionContextFactory {
    translator: TranslatorRef,
    translation_domain: TranslationDomain,
}

impl ExecutionContextFactory {
    /// `new ExecutionContextFactory($translator, $translationDomain)`.
    pub fn new(translator: TranslatorRef, translation_domain: TranslationDomain) -> Self {
        Self {
            translator,
            translation_domain,
        }
    }
}

impl ExecutionContextFactoryInterface for ExecutionContextFactory {
    fn create_context(&self, validator: ValidatorRef, root: Value) -> ExecutionContext {
        ExecutionContext::new(
            validator,
            root,
            self.translator.clone(),
            self.translation_domain.clone(),
        )
    }
}
