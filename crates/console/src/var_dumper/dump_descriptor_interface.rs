//! Port of Symfony\Component\VarDumper\Command\Descriptor\DumpDescriptorInterface.php.
//!
//! The output is a `SymfonyStyle`: upstream's descriptors are given the
//! command's `SymfonyStyle`, or wrap another output in one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Command/Descriptor/DumpDescriptorInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_var_dumper::Data;

use crate::exception::Result;
use crate::style::symfony_style::SymfonyStyle;

/// `DumpDescriptorInterface`.
pub trait DumpDescriptorInterface: Send {
    /// `describe($output, $data, $context, $clientId)`.
    ///
    /// # Errors
    ///
    /// What writing to the output or dumping threw.
    fn describe(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        data: &Data,
        context: &PhpArray,
        client_id: i64,
    ) -> Result<()>;
}
