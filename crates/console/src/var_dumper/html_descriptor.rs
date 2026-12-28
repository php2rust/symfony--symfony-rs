//! Port of Symfony\Component\VarDumper\Command\Descriptor\HtmlDescriptor.php.
//!
//! The dumper is an [`HtmlDescriptorDumper`] (upstream: an `HtmlDumper`
//! or a subclass); `HtmlDumper` is one. A string that is not valid UTF-8
//! has each invalid sequence replaced with U+FFFD (`ENT_SUBSTITUTE`), as
//! Rust's lossy conversion splits them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Command/Descriptor/HtmlDescriptor.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_var_dumper::{Data, HtmlDumper};

use super::cli_descriptor::date;
use super::dump_descriptor_interface::DumpDescriptorInterface;
use super::{array_at, isset, string_at};
use crate::exception::{ConsoleError, Result};
use crate::output::output::OUTPUT_NORMAL;
use crate::style::symfony_style::SymfonyStyle;

const STYLES: &str = include_str!("resources/html_descriptor.css");
const SCRIPTS: &str = include_str!("resources/html_descriptor.js");

/// What `HtmlDescriptor` calls on its dumper: `dump($data, true,
/// $extraDisplayOptions)`.
pub trait HtmlDescriptorDumper: Send {
    /// The HTML dump of `data`.
    ///
    /// # Errors
    ///
    /// What dumping threw.
    fn dump_html(&mut self, data: &Data, extra_display_options: PhpArray)
    -> Result<String, Thrown>;
}

impl HtmlDescriptorDumper for HtmlDumper {
    fn dump_html(
        &mut self,
        data: &Data,
        extra_display_options: PhpArray,
    ) -> Result<String, Thrown> {
        Ok(self
            .dump_with_options(data, true, extra_display_options)?
            .map_or_else(String::new, |s| {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            }))
    }
}

/// `HtmlDescriptor`: the styles and scripts once, then an `<article>` per
/// dump.
pub struct HtmlDescriptor {
    dumper: Box<dyn HtmlDescriptorDumper>,
    initialized: bool,
}

impl std::fmt::Debug for HtmlDescriptor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlDescriptor")
            .field("initialized", &self.initialized)
            .finish_non_exhaustive()
    }
}

impl HtmlDescriptor {
    /// `new HtmlDescriptor($dumper)`.
    pub fn new(dumper: Box<dyn HtmlDescriptorDumper>) -> Self {
        Self {
            dumper,
            initialized: false,
        }
    }

    /// `htmlspecialchars($value, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8')`.
    fn escape(value: &str) -> String {
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::html::htmlspecialchars(
            value.as_bytes(),
        ))
        .into_owned()
    }

    /// `renderTags($tags)`.
    fn render_tags(tags: &[(&str, String)]) -> String {
        if tags.is_empty() {
            return String::new();
        }
        let mut rendered = String::new();
        for (key, value) in tags {
            let _ = write!(
                rendered,
                "<li><span class=\"badge\">{key}</span>{value}</li>"
            );
        }
        format!(
            "<div class=\"row\">\n    <ul class=\"tags\">\n        {rendered}\n    </ul>\n</div>"
        )
    }
}

impl DumpDescriptorInterface for HtmlDescriptor {
    fn describe(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        data: &Data,
        context: &PhpArray,
        _client_id: i64,
    ) -> Result<()> {
        if !self.initialized {
            io.writeln_all(
                &[format!("<style>{STYLES}</style><script>{SCRIPTS}</script>")],
                OUTPUT_NORMAL,
            )?;
            self.initialized = true;
        }

        let mut title = "-".to_owned();
        let mut controller = None;
        let dedup_identifier;
        if isset(context, "request").is_some() {
            let request = array_at(context, "request");
            let mut options = PhpArray::new();
            options.insert("maxDepth", Value::Int(0));
            let dumped = match isset(&request, "controller").and_then(Data::from_value) {
                Some(data) => self
                    .dumper
                    .dump_html(data, options)
                    .map_err(ConsoleError::Thrown)?,
                None => String::new(),
            };
            controller = Some(format!("<span class='dumped-tag'>{dumped}</span>"));
            let uri = Self::escape(&string_at(&request, "uri"));
            title = format!(
                "<code>{}</code> <a href=\"{uri}\">{uri}</a>",
                Self::escape(&string_at(&request, "method"))
            );
            dedup_identifier = Self::escape(&string_at(&request, "identifier"));
        } else if isset(context, "cli").is_some() {
            let cli = array_at(context, "cli");
            title = format!(
                "<code>$ </code>{}",
                Self::escape(&string_at(&cli, "command_line"))
            );
            dedup_identifier = Self::escape(&string_at(&cli, "identifier"));
        } else {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).map_err(|e| {
                ConsoleError::Thrown(Thrown::new("Random\\RandomException", e.to_string(), 0))
            })?;
            dedup_identifier = bytes.iter().fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            });
        }

        let mut source_description = String::new();
        let mut project_dir = None;
        if isset(context, "source").is_some() {
            let source = array_at(context, "source");
            if isset(&source, "project_dir").is_some() {
                project_dir = Some(Self::escape(&string_at(&source, "project_dir")));
            }
            let line =
                isset(&source, "line").map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            source_description = format!(
                "{} on line {line}",
                Self::escape(&string_at(&source, "name"))
            );
            if isset(&source, "file_link").is_some() {
                source_description = format!(
                    "<a href=\"{}\">{source_description}</a>",
                    Self::escape(&string_at(&source, "file_link"))
                );
            }
        }

        let iso_date = date("c", context);
        // array_filter(): empty strings and '0' left out
        let tags: Vec<(&str, String)> = [("controller", controller), ("project dir", project_dir)]
            .into_iter()
            .filter_map(|(k, v)| v.filter(|v| !v.is_empty() && v != "0").map(|v| (k, v)))
            .collect();
        let dumped = self
            .dumper
            .dump_html(data, PhpArray::new())
            .map_err(ConsoleError::Thrown)?;

        let html = format!(
            "<article data-dedup-id=\"{dedup_identifier}\">
    <header>
        <div class=\"row\">
            <h2 class=\"col\">{title}</h2>
            <time class=\"col text-small\" title=\"{iso_date}\" datetime=\"{iso_date}\">
                {}
            </time>
        </div>
        {}
    </header>
    <section class=\"body\">
        <p class=\"text-small\">
            {source_description}
        </p>
        {dumped}
    </section>
</article>",
            date("r", context),
            Self::render_tags(&tags),
        );
        io.writeln_all(&[html], OUTPUT_NORMAL)
    }
}
