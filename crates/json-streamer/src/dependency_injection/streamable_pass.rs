//! Port of symfony/json-streamer DependencyInjection/StreamablePass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DependencyInjection/StreamablePass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// Sets the streamable classes of the cache warmer, which is dropped when
/// nothing is streamable.
#[derive(Debug, Clone, Copy, Default)]
pub struct StreamablePass;

impl StreamablePass {
    /// `StreamablePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\StreamablePass";

    /// `new StreamablePass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$tag[0][$name]`.
fn first_attribute(tag: &PhpArray, name: &str) -> Value {
    tag.get(&Key::Int(0))
        .and_then(Value::as_array)
        .and_then(|attributes| attributes.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

impl CompilerPassInterface for StreamablePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("json_streamer.stream_writer") {
            return Ok(());
        }
        let mut streamable = PhpArray::new();
        let tagged = container.find_tagged_resource_ids("json_streamer.streamable", true)?;
        for (id, tag) in tagged.iter() {
            let class = container.get_definition(id)?.class();
            let mut entry = PhpArray::new();
            entry.insert("object", first_attribute(tag, "object"));
            entry.insert("list", first_attribute(tag, "list"));
            let key = class.map_or_else(|| Key::from(""), |class| Key::from(class.as_str()));
            streamable.insert(key, Value::Array(entry));
        }
        let cache_warmer = ".json_streamer.cache_warmer.streamer";
        if !container.has_definition(cache_warmer) {
            return Ok(());
        }
        if streamable.is_empty() {
            container.remove_definition(cache_warmer);
            return Ok(());
        }
        container
            .get_definition(cache_warmer)?
            .replace_argument(0, Value::Array(streamable))?;
        Ok(())
    }
}
