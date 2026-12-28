//! Port of Command/CompressAssetsCommandTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/Command/CompressAssetsCommandTest.php

use std::sync::Arc;

use php2rs_rustfony_asset_mapper::command::CompressAssetsCommand;
use php2rs_rustfony_asset_mapper::compressor::CompressorInterface;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};

use crate::common::TestResult;

/// `createStub(CompressorInterface::class)`.
struct StubCompressor;

impl CompressorInterface for StubCompressor {
    fn compress(&self, _path: &[u8]) -> php2rs_rustfony_asset_mapper::Result<()> {
        Ok(())
    }
}

#[test]
fn testCompletePaths() -> TestResult {
    let mut command = CompressAssetsCommand::command(Arc::new(StubCompressor))?;
    let mut input = CompletionInput::from_tokens(vec!["assets:compress".to_owned()], 1);
    input.bind(command.get_definition().clone())?;
    let mut suggestions = CompletionSuggestions::default();
    command.complete(&input, &mut suggestions)?;

    assert_eq!(
        Some(PathSuggestion::Paths),
        suggestions.get_path_suggestion()
    );
    Ok(())
}
