//! Port of Symfony\Bundle\FrameworkBundle\Console\Helper\DescriptorHelper.php:
//! the bundle's descriptors by format, as symfony/console's
//! `DescriptorHelper` keeps them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Helper/DescriptorHelper.php

use symfony_console::exception::{ConsoleError, Result};
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;

use crate::console::descriptor::descriptor::{
    Describable, DescribeOptions, Descriptor, DescriptorOutput, describe,
};
use crate::console::descriptor::json_descriptor::JsonDescriptor;
use crate::console::descriptor::markdown_descriptor::MarkdownDescriptor;
use crate::console::descriptor::text_descriptor::TextDescriptor;
use crate::console::descriptor::xml_descriptor::XmlDescriptor;

/// `DescriptorHelper`.
pub struct DescriptorHelper {
    descriptors: Vec<(String, Box<dyn Descriptor>)>,
}

impl DescriptorHelper {
    /// `new DescriptorHelper($fileLinkFormatter)`.
    pub fn new(file_link_formatter: Option<FileLinkFormatter>) -> Self {
        let mut helper = Self {
            descriptors: Vec::new(),
        };
        helper
            .register("txt", Box::new(TextDescriptor::new(file_link_formatter)))
            .register("xml", Box::new(XmlDescriptor))
            .register("json", Box::new(JsonDescriptor))
            .register("md", Box::new(MarkdownDescriptor));
        helper
    }

    /// `register($format, $descriptor)`.
    pub fn register(&mut self, format: &str, descriptor: Box<dyn Descriptor>) -> &mut Self {
        match self.descriptors.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = descriptor,
            None => self.descriptors.push((format.to_owned(), descriptor)),
        }
        self
    }

    /// `describe($output, $object, $options)`: `format` is `txt` and
    /// `raw_text` false unless the options say otherwise.
    pub fn describe(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        object: Describable<'_>,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let format = if options.format.is_empty() {
            "txt"
        } else {
            options.format
        };
        let Some((_, descriptor)) = self.descriptors.iter_mut().find(|(f, _)| f == format) else {
            return Err(ConsoleError::InvalidArgument(format!(
                "Unsupported format \"{format}\"."
            )));
        };
        describe(descriptor.as_mut(), output, object, options)
    }

    /// `getFormats()`.
    pub fn get_formats(&self) -> Vec<String> {
        self.descriptors.iter().map(|(f, _)| f.clone()).collect()
    }
}
