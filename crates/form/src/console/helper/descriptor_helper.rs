//! Port of Symfony\Component\Form\Console\Helper\DescriptorHelper.php: the
//! `txt` and `json` descriptors of `debug:form`.
//!
//! symfony-console's `DescriptorHelper` describes the console's own
//! objects, so this helper holds the form descriptors itself, with the
//! base helper's `describe()`, `register()` and `getFormats()`. The
//! `FileLinkFormatter` argument is not ported (no links are written).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Console/Helper/DescriptorHelper.php

use symfony_console::exception::{ConsoleError, Result};
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::console::descriptor::{
    Describable, DescribeOptions, DescriptorInterface, JsonDescriptor, TextDescriptor,
};

/// `DescriptorHelper`.
pub struct DescriptorHelper {
    descriptors: Vec<(String, Box<dyn DescriptorInterface>)>,
}

impl std::fmt::Debug for DescriptorHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DescriptorHelper")
            .field("formats", &self.get_formats())
            .finish()
    }
}

impl Default for DescriptorHelper {
    fn default() -> Self {
        Self::new()
    }
}

impl DescriptorHelper {
    /// `new DescriptorHelper()`: `txt` and `json`.
    pub fn new() -> Self {
        let mut helper = Self {
            descriptors: Vec::new(),
        };
        helper
            .register("txt", Box::new(TextDescriptor))
            .register("json", Box::new(JsonDescriptor));
        helper
    }

    /// `describe($output, $object, $options)`: `format` defaults to `txt`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the format is not supported, or
    /// what the descriptor throws.
    pub fn describe(
        &mut self,
        output: &mut SymfonyStyle<'_>,
        object: Describable<'_>,
        options: &DescribeOptions,
    ) -> Result<()> {
        let mut options = options.clone();
        let format = options
            .format
            .get_or_insert_with(|| "txt".to_owned())
            .clone();
        let Some((_, descriptor)) = self.descriptors.iter_mut().find(|(f, _)| *f == format) else {
            return Err(ConsoleError::InvalidArgument(format!(
                "Unsupported format \"{format}\"."
            )));
        };
        descriptor.describe(output, object, &options)
    }

    /// `register($format, $descriptor)`.
    pub fn register(
        &mut self,
        format: &str,
        descriptor: Box<dyn DescriptorInterface>,
    ) -> &mut Self {
        match self.descriptors.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = descriptor,
            None => self.descriptors.push((format.to_owned(), descriptor)),
        }
        self
    }

    /// `getFormats()`.
    pub fn get_formats(&self) -> Vec<String> {
        self.descriptors.iter().map(|(f, _)| f.clone()).collect()
    }
}
