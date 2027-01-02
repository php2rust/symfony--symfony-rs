//! Port of Symfony\Component\AssetMapper\Command\DebugAssetMapperCommand.php:
//! `debug:asset-map`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/DebugAssetMapperCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NEGATABLE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error, str_replace, text};
use crate::{AssetMapperInterface, AssetMapperRepository};

/// `final class DebugAssetMapperCommand`.
pub struct DebugAssetMapperCommand {
    did_shorten_paths: bool,
    asset_mapper: Arc<dyn AssetMapperInterface>,
    asset_mapper_repository: Arc<AssetMapperRepository>,
    project_dir: Vec<u8>,
}

/// `str_contains($haystack, $needle)`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty()
        || haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// A string as a PHP value.
fn string(bytes: &[u8]) -> Value {
    Value::from(PhpString::from(bytes.to_vec()))
}

/// A value's text: `null` and `false` are "".
fn value_bytes(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::Null => None,
        other => Some(
            other
                .to_php_string()
                .map_or_default(|text| text.as_bytes().to_vec()),
        ),
    }
}

/// PHP truthiness of a string: neither "" nor "0".
fn truthy(text: Option<&[u8]>) -> bool {
    text.is_some_and(|text| !text.is_empty() && text != b"0")
}

/// `$a <=> $b` on lists of values.
fn compare_lists(a: Vec<Value>, b: Vec<Value>) -> std::cmp::Ordering {
    php2rs_compatibility_tools::value::ops::compare(
        &Value::Array(PhpArray::list(a)),
        &Value::Array(PhpArray::list(b)),
    )
}

impl DebugAssetMapperCommand {
    /// `new DebugAssetMapperCommand($assetMapper, $assetMapperRepository,
    /// $projectDir)`.
    pub fn command(
        asset_mapper: Arc<dyn AssetMapperInterface>,
        asset_mapper_repository: Arc<AssetMapperRepository>,
        project_dir: &[u8],
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                did_shorten_paths: false,
                asset_mapper,
                asset_mapper_repository,
                project_dir: project_dir.to_vec(),
            },
            None,
        )
    }

    /// `searchAssets($name, $extension, $vendor)`.
    fn search_assets(
        &self,
        name: Option<&[u8]>,
        extension: Option<&[u8]>,
        vendor: Option<bool>,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut rows = Vec::new();
        for asset in self.asset_mapper.all_assets() {
            let asset = asset.map_err(console_error)?;
            if let Some(extension) = extension.filter(|e| truthy(Some(e)))
                && extension != asset.public_extension().map_err(console_error)?
            {
                continue;
            }
            if let Some(vendor) = vendor
                && vendor != asset.is_vendor
            {
                continue;
            }
            let source_path = asset.source_path().map_err(console_error)?;
            if let Some(name) = name.filter(|n| truthy(Some(n)))
                && !contains(&asset.logical_path, name)
                && !contains(source_path, name)
            {
                continue;
            }

            rows.push((
                asset.logical_path.clone(),
                self.relativize_path(source_path),
            ));
        }

        Ok(rows)
    }

    /// `relativizePath($path)`.
    fn relativize_path(&self, path: &[u8]) -> Vec<u8> {
        let mut prefix = self.project_dir.clone();
        prefix.push(b'/');
        str_replace(&prefix, b"", path)
    }

    /// `shortenPath($path)`.
    fn shorten_path(&mut self, path: &[u8]) -> Vec<u8> {
        let limit = 50;

        if path.len() <= limit {
            return path.to_vec();
        }

        self.did_shorten_paths = true;
        // floor(($limit - 3) / 2)
        let limit = (limit - 3) / 2;

        let mut shortened = path[..limit].to_vec();
        shortened.extend_from_slice(b"...");
        shortened.extend_from_slice(&path[path.len() - limit..]);
        shortened
    }
}

impl CommandHandler for DebugAssetMapperCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\DebugAssetMapperCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:asset-map",
            Some("Output all mapped assets"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "name",
                Some(OPTIONAL),
                "An asset name (or a path) to search for (e.g. \"app\")",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "ext",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Filter assets by extension (e.g. \"css\")",
                Value::Null,
                SuggestedValues::list(["js", "css", "json"]),
            )?
            .add_option(
                "full",
                Shortcut::None,
                None,
                "Whether to show the full paths",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "vendor",
                Shortcut::None,
                Some(VALUE_NEGATABLE),
                "Only show assets from vendor packages",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command displays information about the Asset\n",
                "Mapper for debugging purposes.\n",
                "\n",
                "To list all configured paths (with local paths and their namespace prefixes) and\n",
                "all mapped assets (with their logical path and filesystem path), run:\n",
                "\n",
                "  <info>%command.invocation%</info>\n",
                "\n",
                "You can filter the results by providing a name to search for in the asset name\n",
                "or path:\n",
                "\n",
                "  <info>%command.invocation% bootstrap.js</info>\n",
                "  <info>%command.invocation% style/</info>\n",
                "\n",
                "To filter the assets by extension, use the <info>--ext</info> option:\n",
                "\n",
                "  <info>%command.invocation% --ext=css</info>\n",
                "\n",
                "To show only assets from vendor packages, use the <info>--vendor</info> option:\n",
                "\n",
                "  <info>%command.invocation% --vendor</info>\n",
                "\n",
                "To exclude assets from vendor packages, use the <info>--no-vendor</info> option:\n",
                "\n",
                "  <info>%command.invocation% --no-vendor</info>\n",
                "\n",
                "To see the full paths, use the <info>--full</info> option:\n",
                "\n",
                "    <info>%command.invocation% --full</info>\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = value_bytes(&input.get_argument("name")?);
        let extension_filter = value_bytes(&input.get_option("ext")?);
        let vendor_filter = match input.get_option("vendor")? {
            Value::Null => None,
            other => Some(other.is_truthy()),
        };
        let full = input.get_option("full")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;
        let has_name = truthy(name.as_deref());

        if !truthy(extension_filter.as_deref()) {
            io.section(if has_name {
                "Matched Paths"
            } else {
                "Asset Mapper Paths"
            })?;
            let mut path_rows: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for (path, namespace) in self
                .asset_mapper_repository
                .all_directories()
                .map_err(console_error)?
            {
                let mut path = self.relativize_path(&path);
                if let Some(name) = name.as_deref().filter(|_| has_name)
                    && !contains(&path, name)
                    && !contains(&namespace, name)
                {
                    continue;
                }
                if !full {
                    path = self.shorten_path(&path);
                }
                path_rows.push((path, namespace));
            }
            path_rows.sort_by(|(a_path, a_ns), (b_path, b_ns)| {
                compare_lists(
                    vec![
                        Value::Bool(truthy(Some(a_ns))),
                        string(a_path),
                        string(a_ns),
                    ],
                    vec![
                        Value::Bool(truthy(Some(b_ns))),
                        string(b_path),
                        string(b_ns),
                    ],
                )
            });
            if path_rows.is_empty() {
                io.warning(&["No paths found."])?;
            } else {
                io.table(
                    vec![Cell::from("Path"), Cell::from("Namespace prefix")],
                    path_rows
                        .iter()
                        .map(|(path, namespace)| Row::cells([text(path), text(namespace)]))
                        .collect(),
                )?;
            }
        }

        io.section(if has_name {
            "Matched Assets"
        } else {
            "Mapped Assets"
        })?;
        let mut rows =
            self.search_assets(name.as_deref(), extension_filter.as_deref(), vendor_filter)?;
        if rows.is_empty() {
            io.warning(&["No assets found."])?;
        } else {
            if !full {
                rows = rows
                    .into_iter()
                    .map(|(logical, source)| {
                        (self.shorten_path(&logical), self.shorten_path(&source))
                    })
                    .collect();
            }
            rows.sort_by(|(a0, a1), (b0, b1)| {
                compare_lists(
                    vec![Value::Array(PhpArray::list([string(a0), string(a1)]))],
                    vec![Value::Array(PhpArray::list([string(b0), string(b1)]))],
                )
            });
            io.table(
                vec![Cell::from("Logical Path"), Cell::from("Filesystem Path")],
                rows.iter()
                    .map(|(logical, source)| Row::cells([text(logical), text(source)]))
                    .collect(),
            )?;
            if self.did_shorten_paths {
                io.note(&["To see the full paths, re-run with the --full option."])?;
            }
        }

        Ok(0)
    }
}
