//! Port of Symfony\Component\VarDumper\Command\Descriptor\CliDescriptor.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Command/Descriptor/CliDescriptor.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_var_dumper::{CliDumper, Data, DataDumperInterface as _};

use super::dump_descriptor_interface::DumpDescriptorInterface;
use super::{array_at, isset, string_at};
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::helper::table::Row;
use crate::style::symfony_style::SymfonyStyle;

/// `CliDescriptor`: a section per client (request, command line or
/// client id), a table of the context, then the dump.
#[derive(Debug)]
pub struct CliDescriptor {
    dumper: CliDumper,
    last_identifier: Option<Value>,
}

impl CliDescriptor {
    /// `new CliDescriptor($dumper)`.
    pub const fn new(dumper: CliDumper) -> Self {
        Self {
            dumper,
            last_identifier: None,
        }
    }

    /// `escape($value)`: C0 and C1 controls but `\t` and `\n` removed,
    /// then `OutputFormatter::escape()`.
    fn escape(value: &str) -> String {
        let kept: String = value
            .chars()
            .filter(
                |&c| !(matches!(c, '\0'..='\x08' | '\x0B'..='\x1F' | '\x7F' | '\u{80}'..='\u{9F}')),
            )
            .collect();
        OutputFormatter::escape(&kept)
    }
}

/// `date($format, (int) $timestamp)` in the default time zone.
pub(super) fn date(format: &str, context: &PhpArray) -> String {
    let timestamp =
        isset(context, "timestamp").map_or(0, php2rs_compatibility_tools::value::ops::to_int);
    DateTimeImmutable::new(&format!("@{timestamp}"), None).map_or_else(
        |_| String::new(),
        |d| d.set_timezone(&date_default_timezone_get()).format(format),
    )
}

/// `===` of two identifiers (`null` for none yet).
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.identical(b),
        (None, None) => true,
        _ => false,
    }
}

impl DumpDescriptorInterface for CliDescriptor {
    fn describe(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        data: &Data,
        context: &PhpArray,
        client_id: i64,
    ) -> Result<()> {
        let decorated = io.output().is_decorated();
        self.dumper.set_colors(decorated);

        let mut rows = vec![Row::cells(["date".to_owned(), date("r", context)])];
        let last_identifier = self.last_identifier.take();
        self.last_identifier = Some(Value::Int(client_id));

        let mut section = format!("Received from client #{client_id}");
        if isset(context, "request").is_some() {
            let request = array_at(context, "request");
            self.last_identifier = Some(isset(&request, "identifier").cloned().unwrap_or_default());
            section = format!(
                "{} {}",
                Self::escape(&string_at(&request, "method")),
                Self::escape(&string_at(&request, "uri"))
            );
            if let Some(controller) = isset(&request, "controller").filter(|c| c.is_truthy()) {
                let dumped = match Data::from_value(controller) {
                    Some(controller) => self
                        .dumper
                        .dump(controller, true)
                        .map_err(ConsoleError::Thrown)?
                        .map_or_else(String::new, |s| {
                            String::from_utf8_lossy(s.as_bytes()).into_owned()
                        }),
                    None => String::new(),
                };
                rows.push(Row::cells([
                    "controller".to_owned(),
                    OutputFormatter::escape(dumped.trim_end_matches('\n')),
                ]));
            }
        } else if isset(context, "cli").is_some() {
            let cli = array_at(context, "cli");
            self.last_identifier = Some(isset(&cli, "identifier").cloned().unwrap_or_default());
            section = format!("$ {}", Self::escape(&string_at(&cli, "command_line")));
        }

        if !same(self.last_identifier.as_ref(), last_identifier.as_ref()) {
            io.section(&section)?;
        }

        if isset(context, "source").is_some() {
            let source = array_at(context, "source");
            let line =
                isset(&source, "line").map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            let mut source_info = format!(
                "{} on line {line}",
                Self::escape(&string_at(&source, "name"))
            );
            let file_link = string_at(&source, "file_link");
            if !file_link.is_empty() && file_link != "0" {
                source_info = format!("<href={}>{source_info}</>", Self::escape(&file_link));
            }
            rows.push(Row::cells(["source".to_owned(), source_info]));
            let file = if isset(&source, "file_relative").is_some() {
                string_at(&source, "file_relative")
            } else {
                string_at(&source, "file")
            };
            rows.push(Row::cells(["file".to_owned(), Self::escape(&file)]));
        }

        io.table(Vec::new(), rows)?;

        self.dumper
            .dump(data, false)
            .map_err(ConsoleError::Thrown)?;
        io.new_line(1)
    }
}
