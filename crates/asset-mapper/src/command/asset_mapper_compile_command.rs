//! Port of Symfony\Component\AssetMapper\Command\AssetMapperCompileCommand.php:
//! `asset-map:compile`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/AssetMapperCompileCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::input::input::Input;
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{Result, console_error, text};
use crate::event::PreAssetsCompileEvent;
use crate::import_map::{
    IMPORT_MAP_CACHE_FILENAME, ImportMapGenerator, entrypoint_cache_filename,
    entrypoint_reachable_cache_filename,
};
use crate::path::PublicAssetsFilesystemInterface;
use crate::{AssetMapper, AssetMapperInterface, CompiledAssetMapperConfig};

/// `final class AssetMapperCompileCommand`.
pub struct AssetMapperCompileCommand {
    compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
    asset_mapper: Arc<dyn AssetMapperInterface>,
    import_map_generator: Arc<ImportMapGenerator>,
    assets_filesystem: Arc<dyn PublicAssetsFilesystemInterface>,
    project_dir: Vec<u8>,
    is_debug: bool,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl AssetMapperCompileCommand {
    /// `new AssetMapperCompileCommand($compiledConfigReader, $assetMapper,
    /// $importMapGenerator, $assetsFilesystem, $projectDir, $isDebug,
    /// $eventDispatcher)`.
    pub fn command(
        compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
        asset_mapper: Arc<dyn AssetMapperInterface>,
        import_map_generator: Arc<ImportMapGenerator>,
        assets_filesystem: Arc<dyn PublicAssetsFilesystemInterface>,
        project_dir: &[u8],
        is_debug: bool,
        event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                compiled_config_reader,
                asset_mapper,
                import_map_generator,
                assets_filesystem,
                project_dir: project_dir.to_vec(),
                is_debug,
                event_dispatcher,
            },
            None,
        )
    }

    /// `shortenPath($path)`.
    fn shorten_path(&self, path: &[u8]) -> String {
        let mut prefix = self.project_dir.clone();
        prefix.push(b'/');
        text(&super::str_replace(&prefix, b"", path))
    }

    /// `createManifestAndWriteFiles($io)`.
    fn create_manifest_and_write_files(&self, io: &mut SymfonyStyle<'_>) -> Result<PhpArray> {
        io.comment(&[&format!(
            "Compiling and writing asset files to <info>{}</info>",
            self.shorten_path(&self.assets_filesystem.get_destination_path())
        )])?;
        let mut manifest = PhpArray::new();
        for asset in self.asset_mapper.all_assets() {
            let asset = asset.map_err(console_error)?;
            let public_path = asset.public_path().map_err(console_error)?;
            match &asset.content {
                // The original content has been modified by the AssetMapperCompiler
                Some(content) => self.assets_filesystem.write(public_path, content),
                None => self
                    .assets_filesystem
                    .copy(asset.source_path().map_err(console_error)?, public_path),
            }
            .map_err(console_error)?;

            manifest.insert(
                PhpString::from(asset.logical_path.clone()),
                Value::from(PhpString::from(public_path.to_vec())),
            );
        }
        manifest.ksort();
        io.comment(&[&format!("Compiled <info>{}</info> assets", manifest.len())])?;

        Ok(manifest)
    }
}

impl CommandHandler for AssetMapperCompileCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\AssetMapperCompileCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "asset-map:compile",
            Some("Compile all mapped assets and writes them to the final public output directory"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(concat!(
            "The <info>%command.name%</info> command compiles and dumps all the assets in\n",
            "the asset mapper into the final public directory (usually <comment>public/assets</comment>).\n",
            "\n",
            "This command is meant to be run during deployment.",
        ));
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;

        if let Some(event_dispatcher) = &self.event_dispatcher {
            let mut event = PreAssetsCompileEvent::new(&io);
            event_dispatcher
                .dispatch(&mut event, None)
                .map_err(|e| ConsoleError::Other {
                    class: "Exception".to_owned(),
                    message: e.to_string(),
                })?;
            let written = event.fetch();
            if !written.is_empty() {
                io.write_all(&[written], false, OUTPUT_RAW)?;
            }
        }

        let reader = &self.compiled_config_reader;
        // remove existing config files
        reader
            .remove_config(AssetMapper::MANIFEST_FILE_NAME.as_bytes())
            .map_err(console_error)?;
        reader
            .remove_config(IMPORT_MAP_CACHE_FILENAME.as_bytes())
            .map_err(console_error)?;
        let mut entrypoint_files: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for entrypoint_name in self
            .import_map_generator
            .get_entrypoint_names()
            .map_err(console_error)?
        {
            let path = entrypoint_cache_filename(&entrypoint_name);
            reader.remove_config(&path).map_err(console_error)?;
            // always removed, so that turning the option off does not leave a stale file behind
            reader
                .remove_config(&entrypoint_reachable_cache_filename(&entrypoint_name))
                .map_err(console_error)?;
            match entrypoint_files
                .iter_mut()
                .find(|(name, _)| *name == entrypoint_name)
            {
                Some(slot) => slot.1 = path,
                None => entrypoint_files.push((entrypoint_name, path)),
            }
        }

        let manifest = self.create_manifest_and_write_files(&mut io)?;
        let manifest_path = reader
            .save_config(
                AssetMapper::MANIFEST_FILE_NAME.as_bytes(),
                &Value::Array(manifest),
            )
            .map_err(console_error)?;
        io.comment(&[&format!(
            "Manifest written to <info>{}</info>",
            self.shorten_path(&manifest_path)
        )])?;

        let raw_import_map_data = self
            .import_map_generator
            .get_raw_import_map_data()
            .map_err(console_error)?;
        let import_map_path = reader
            .save_config(
                IMPORT_MAP_CACHE_FILENAME.as_bytes(),
                &Value::Array(raw_import_map_data),
            )
            .map_err(console_error)?;
        io.comment(&[&format!(
            "Import map data written to <info>{}</info>.",
            self.shorten_path(&import_map_path)
        )])?;

        for (entrypoint_name, path) in &entrypoint_files {
            let imports = self
                .import_map_generator
                .find_eager_entrypoint_imports(entrypoint_name)
                .map_err(console_error)?;
            reader
                .save_config(path, &Value::Array(imports))
                .map_err(console_error)?;
            if self.import_map_generator.is_limited_to_reachable_entries() {
                let imports = self
                    .import_map_generator
                    .find_reachable_entrypoint_imports(entrypoint_name)
                    .map_err(console_error)?;
                reader
                    .save_config(
                        &entrypoint_reachable_cache_filename(entrypoint_name),
                        &Value::Array(imports),
                    )
                    .map_err(console_error)?;
            }
        }
        let styled_entrypoint_names: Vec<String> = entrypoint_files
            .iter()
            .map(|(entrypoint_name, _)| format!("<info>{}</>", text(entrypoint_name)))
            .collect();
        io.comment(&[&format!(
            "Entrypoint metadata written for <comment>{}</> entrypoints ({}).",
            entrypoint_files.len(),
            styled_entrypoint_names.join(", ")
        )])?;

        if self.is_debug {
            io.note(&[&format!(
                "Debug mode is enabled: the compiled files in \"{}\" are ignored and only used when debug is off (e.g. in production).",
                self.shorten_path(&php2rs_compatibility_tools::value::path::dirname(&manifest_path))
            )])?;
        }

        Ok(0)
    }
}
