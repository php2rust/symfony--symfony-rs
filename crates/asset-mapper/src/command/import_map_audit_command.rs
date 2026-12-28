//! Port of Symfony\Component\AssetMapper\Command\ImportMapAuditCommand.php:
//! `importmap:audit`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapAuditCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::JSON_INVALID_UTF8_SUBSTITUTE;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error, json_encode, text, ucfirst};
use crate::import_map::{ImportMapAuditor, ImportMapPackageAudit};

/// `SEVERITY_COLORS`, in its order.
const SEVERITY_COLORS: [(&str, &str); 5] = [
    ("critical", "red"),
    ("high", "red"),
    ("medium", "yellow"),
    ("low", "default"),
    ("unknown", "default"),
];

/// `class ImportMapAuditCommand`.
pub struct ImportMapAuditCommand {
    import_map_auditor: Arc<ImportMapAuditor>,
}

/// `array_map(fn () => 0, self::SEVERITY_COLORS)`; `++$count[$severity]`
/// adds a severity the map does not know at its end.
struct SeverityCounts(Vec<(String, i64)>);

impl SeverityCounts {
    fn new() -> Self {
        Self(
            SEVERITY_COLORS
                .iter()
                .map(|(severity, _)| ((*severity).to_owned(), 0))
                .collect(),
        )
    }

    fn increment(&mut self, severity: &str) {
        match self.0.iter_mut().find(|(name, _)| name == severity) {
            Some((_, count)) => *count += 1,
            None => self.0.push((severity.to_owned(), 1)),
        }
    }
}

fn bytes_value(bytes: &[u8]) -> Value {
    Value::from(PhpString::from(bytes.to_vec()))
}

fn opt_value(bytes: Option<&[u8]>) -> Value {
    bytes.map_or(Value::Null, bytes_value)
}

impl ImportMapAuditCommand {
    /// `new ImportMapAuditCommand($importMapAuditor)`.
    pub fn command(import_map_auditor: Arc<ImportMapAuditor>) -> Result<Command> {
        Command::with_handler(Self { import_map_auditor }, None)
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> [&'static str; 2] {
        ["txt", "json"]
    }

    /// `displayTxt($audit)`.
    fn display_txt(io: &mut SymfonyStyle<'_>, audit: &[ImportMapPackageAudit]) -> Result<i64> {
        let mut rows: Vec<Row> = Vec::new();

        let mut packages_without_version: Vec<String> = Vec::new();
        let mut vulnerabilities_count = SeverityCounts::new();
        for package_audit in audit {
            // !$packageAudit->version: null, "" and "0"
            if package_audit
                .version
                .as_deref()
                .is_none_or(|version| version.is_empty() || version == b"0")
            {
                packages_without_version.push(text(&package_audit.package));
            }
            for vulnerability in &package_audit.vulnerabilities {
                let severity = text(&vulnerability.severity);
                let color = SEVERITY_COLORS
                    .iter()
                    .find(|(name, _)| *name == severity)
                    .map_or("default", |(_, color)| color);
                rows.push(Row::cells([
                    format!("<fg={color}>{}</>", ucfirst(&severity)),
                    OutputFormatter::escape(&text(&vulnerability.summary)),
                    OutputFormatter::escape(&text(&package_audit.package)),
                    package_audit
                        .version
                        .as_deref()
                        .map_or_else(|| "n/a".to_owned(), text),
                    vulnerability
                        .first_patched_version
                        .as_deref()
                        .map_or_else(|| "n/a".to_owned(), text),
                    text(&vulnerability.url),
                ]));
                vulnerabilities_count.increment(&severity);
            }
        }
        let packages_count = audit.len();
        let packages_without_version_count = packages_without_version.len();

        if rows.is_empty() && packages_without_version_count == 0 {
            io.info(&["No vulnerabilities found."])?;

            return Ok(SUCCESS);
        }

        let has_rows = !rows.is_empty();
        if has_rows {
            let mut table = io.create_table()?;
            table.set_headers([
                "Severity",
                "Title",
                "Package",
                "Version",
                "Patched in",
                "More info",
            ]);
            table.add_rows(rows);
            table.render()?;
            io.new_line(1)?;
        }

        io.text(&[&format!(
            "{packages_count} package{} found: {} audited / {packages_without_version_count} skipped",
            if packages_count == 1 { "" } else { "s" },
            packages_count - packages_without_version_count,
        )])?;

        if packages_without_version_count > 0 {
            io.warning(&[&format!(
                "Unable to retrieve versions for package{}: {}",
                if packages_without_version_count == 1 {
                    ""
                } else {
                    "s"
                },
                packages_without_version.join(", ")
            )])?;
        }

        if has_rows {
            let mut vulnerability_count = 0;
            let mut vulnerability_summary: Vec<String> = Vec::new();
            for (severity, count) in &vulnerabilities_count.0 {
                if *count == 0 {
                    continue;
                }
                vulnerability_summary.push(format!("{count} {}", ucfirst(severity)));
                vulnerability_count += count;
            }
            io.text(&[&format!(
                "{vulnerability_count} vulnerabilit{} found: {}",
                if vulnerability_count == 1 { "y" } else { "ies" },
                vulnerability_summary.join(" / "),
            )])?;
        }

        Ok(FAILURE)
    }

    /// `displayJson($audit)`.
    fn display_json(io: &mut SymfonyStyle<'_>, audit: &[ImportMapPackageAudit]) -> Result<i64> {
        let mut summary = SeverityCounts::new();
        let mut packages: Vec<Value> = Vec::new();

        for package_audit in audit {
            let vulnerabilities = PhpArray::list(package_audit.vulnerabilities.iter().map(|v| {
                let mut row = PhpArray::new();
                row.insert("ghsa_id", bytes_value(&v.ghsa_id));
                row.insert("cve_id", opt_value(v.cve_id.as_deref()));
                row.insert("url", bytes_value(&v.url));
                row.insert("summary", bytes_value(&v.summary));
                row.insert("severity", bytes_value(&v.severity));
                row.insert(
                    "vulnerable_version_range",
                    opt_value(v.vulnerable_version_range.as_deref()),
                );
                row.insert(
                    "first_patched_version",
                    opt_value(v.first_patched_version.as_deref()),
                );
                Value::Array(row)
            }));
            let mut package = PhpArray::new();
            package.insert("package", bytes_value(&package_audit.package));
            package.insert("version", opt_value(package_audit.version.as_deref()));
            package.insert("vulnerabilities", Value::Array(vulnerabilities));
            packages.push(Value::Array(package));
            for vulnerability in &package_audit.vulnerabilities {
                summary.increment(&text(&vulnerability.severity));
            }
        }

        let total: i64 = summary.0.iter().map(|(_, count)| count).sum();
        let mut summary_array = PhpArray::new();
        for (severity, count) in summary.0 {
            summary_array.insert(severity.as_str(), Value::Int(count));
        }
        let mut json = PhpArray::new();
        json.insert("packages", Value::Array(PhpArray::list(packages)));
        json.insert("summary", Value::Array(summary_array));

        io.write_all(
            &[json_encode(
                &Value::Array(json),
                JSON_INVALID_UTF8_SUBSTITUTE,
            )],
            false,
            OUTPUT_RAW,
        )?;

        Ok(if total > 0 { FAILURE } else { SUCCESS })
    }
}

impl CommandHandler for ImportMapAuditCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapAuditCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:audit",
            Some("Check for security vulnerability advisories for dependencies"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_option(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    Self::get_available_format_options().join(", ")
                ),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>--format</info> option specifies the format of the command output:\n",
                "\n",
                "  <info>%command.invocation% --format=json</info>",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let format = input.get_option("format")?;

        let audit = self.import_map_auditor.audit().map_err(console_error)?;

        let mut io = SymfonyStyle::new(input, output)?;
        match &format {
            Value::String(name) if name.as_bytes() == b"txt" => Self::display_txt(&mut io, &audit),
            Value::String(name) if name.as_bytes() == b"json" => {
                Self::display_json(&mut io, &audit)
            }
            _ => Err(ConsoleError::Other {
                class: "InvalidArgumentException".to_owned(),
                message: format!(
                    "Supported formats are \"{}\".",
                    Self::get_available_format_options().join("\", \"")
                ),
            }),
        }
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&Self::get_available_format_options().map(Value::from));
        }
        Ok(())
    }
}
