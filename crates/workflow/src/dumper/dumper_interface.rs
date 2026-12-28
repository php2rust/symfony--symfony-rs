//! Port of Symfony\Component\Workflow\Dumper\DumperInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Dumper/DumperInterface.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::definition::Definition;
use crate::marking::Marking;

pub trait DumperInterface: Send + Sync {
    /// `dump($definition, $marking, $options)`.
    fn dump(
        &self,
        definition: &Definition,
        marking: Option<&Marking>,
        options: &PhpArray,
    ) -> String;
}
