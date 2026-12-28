//! Port of Symfony\Component\Config\Definition\Processor.php:
//! normalizes, merges and finalizes a list of configs against a tree, and
//! `normalizeConfig()`, which turns an XML singular into a list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Processor.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::definition::base_node::Node;
use crate::definition::configuration_interface::ConfigurationInterface;
use crate::definition::exception::{Class, Error};
use crate::php;

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\Processor";

/// The processor.
#[derive(Debug, Clone, Copy, Default)]
pub struct Processor;

impl Processor {
    pub fn new() -> Self {
        Self
    }

    /// `process($configTree, $configs)`: each config normalized and merged
    /// into the previous ones, then the result finalized.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn process(&self, config_tree: &Node, configs: &PhpArray) -> Result<PhpArray, Error> {
        let mut current = Value::Array(PhpArray::new());
        for config in configs.values() {
            let config = config_tree.normalize(config.clone())?;
            current = config_tree.merge(current, config)?;
        }
        match config_tree.finalize(current)? {
            Value::Array(array) => Ok(array),
            other => Err(Error::new(
                Class::TypeError,
                format!(
                    "{CLASS}::process(): Return value must be of type array, {} returned",
                    php::error_type_name(&other)
                ),
            )),
        }
    }

    /// `processConfiguration($configuration, $configs)`: `process()` on
    /// the configuration's tree, which is freed after it unless the
    /// configuration keeps it.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn process_configuration(
        &self,
        configuration: &dyn ConfigurationInterface,
        configs: &PhpArray,
    ) -> Result<PhpArray, Error> {
        let tree = configuration.build_config_tree()?;
        let processed = self.process(&tree, configs);
        tree.collect_cycle();
        processed
    }

    /// `Processor::normalizeConfig($config, $key, $plural)`: `$plural`
    /// (default: the key and "s") when set, else the singular as a list
    /// (one element, unless it is an array whose first key is an int), else `[]`.
    pub fn normalize_config(
        config: &PhpArray,
        key: &[u8],
        plural: Option<&[u8]>,
    ) -> Result<PhpArray, Error> {
        let plural = match plural {
            Some(p) => p.to_vec(),
            None => [key, b"s"].concat(),
        };
        if let Some(value) = config
            .get(&Key::from_bytes(&plural))
            .filter(|v| !v.is_null())
        {
            return match value {
                Value::Array(array) => Ok(array.clone()),
                other => Err(Error::new(
                    Class::TypeError,
                    format!(
                        "{CLASS}::normalizeConfig(): Return value must be of type array, {} returned",
                        php::error_type_name(other)
                    ),
                )),
            };
        }
        let Some(value) = config.get(&Key::from_bytes(key)).filter(|v| !v.is_null()) else {
            return Ok(PhpArray::new());
        };
        Ok(match value {
            Value::Array(array) if matches!(array.first(), Some((Key::Int(_), _))) => array.clone(),
            // only one
            _ => PhpArray::list([value.clone()]),
        })
    }
}
