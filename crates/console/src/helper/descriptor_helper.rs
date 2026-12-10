//! Port of Symfony\Component\Console\Helper\DescriptorHelper.php: describes
//! an object in one of the registered formats.
//!
//! The descriptors are behind a lock, so the helper can be shared as the
//! other helpers are.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/DescriptorHelper.php

use std::sync::{Mutex, PoisonError};

use super::helper_set::HelperInterface;
use crate::descriptor::descriptor::{Current, Describable, DescribeOptions, DescriptorInterface};
use crate::descriptor::json_descriptor::JsonDescriptor;
use crate::descriptor::markdown_descriptor::MarkdownDescriptor;
use crate::descriptor::re_structured_text_descriptor::ReStructuredTextDescriptor;
use crate::descriptor::text_descriptor::TextDescriptor;
use crate::descriptor::xml_descriptor::XmlDescriptor;
use crate::exception::{ConsoleError, Result};
use crate::output::output::OutputInterface;

type Descriptors = Vec<(String, Box<dyn DescriptorInterface + Send>)>;

/// `DescriptorHelper`.
pub struct DescriptorHelper {
    descriptors: Mutex<Descriptors>,
}

impl Default for DescriptorHelper {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for DescriptorHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DescriptorHelper")
            .field("formats", &self.get_formats())
            .finish()
    }
}

impl DescriptorHelper {
    /// `new DescriptorHelper()`: txt, xml, json, md and rst.
    pub fn new() -> Self {
        let mut helper = Self {
            descriptors: Mutex::new(Vec::new()),
        };
        helper
            .register("txt", Box::new(TextDescriptor))
            .register("xml", Box::new(XmlDescriptor))
            .register("json", Box::new(JsonDescriptor))
            .register("md", Box::new(MarkdownDescriptor))
            .register("rst", Box::new(ReStructuredTextDescriptor::default()));
        helper
    }

    /// `describe($output, $object, $options)`: `format` defaults to `txt`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the given format is not
    /// supported, or what the descriptor throws.
    pub fn describe(
        &self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let mut options = options.clone();
        let format = options
            .format
            .get_or_insert_with(|| "txt".to_owned())
            .clone();

        let mut descriptors = self
            .descriptors
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some((_, descriptor)) = descriptors.iter_mut().find(|(f, _)| *f == format) else {
            return Err(ConsoleError::InvalidArgument(format!(
                "Unsupported format \"{format}\"."
            )));
        };

        descriptor.describe(output, object, &options, current)
    }

    /// `register($format, $descriptor)`.
    pub fn register(
        &mut self,
        format: &str,
        descriptor: Box<dyn DescriptorInterface + Send>,
    ) -> &mut Self {
        let descriptors = self
            .descriptors
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        match descriptors.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = descriptor,
            None => descriptors.push((format.to_owned(), descriptor)),
        }
        self
    }

    /// `getFormats()`.
    pub fn get_formats(&self) -> Vec<String> {
        self.descriptors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(format, _)| format.clone())
            .collect()
    }
}

impl HelperInterface for DescriptorHelper {
    fn get_name(&self) -> &'static str {
        "descriptor"
    }
}
