//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\AddSecurityVotersPass.php:
//! gives the access decision manager the `security.voter` services, by
//! priority, wrapped in a `TraceableVoter` in debug mode.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/AddSecurityVotersPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

use super::pass;
use crate::dependency_injection::security_extension::{ref_value, string};

/// `VoterInterface::class`.
const VOTER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface";
/// `TraceableVoter::class`.
const TRACEABLE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\TraceableVoter";

pass!(
    /// `class AddSecurityVotersPass implements CompilerPassInterface`.
    AddSecurityVotersPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\AddSecurityVotersPass"
);

impl CompilerPassInterface for AddSecurityVotersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("security.access.decision_manager") {
            return Ok(());
        }

        let voters = find_and_sort_tagged_services(
            IteratorArgument::tagged("security.voter", None, false, Vec::new(), true),
            container,
            &[],
        )?;

        if voters.is_empty() {
            return Err(Error::logic(
                "No security voters found. You need to tag at least one with \"security.voter\".",
            ));
        }

        let debug = container.get_parameter("kernel.debug")?.is_truthy();
        let mut voter_services = PhpArray::new();
        for voter in voters.values() {
            let voter_service_id =
                Reference::from_value(voter).map_or_else(|| string(voter), |r| r.id().to_owned());
            let definition = container.get_definition(&voter_service_id)?;

            let class = definition
                .class()
                .map_or(Value::Null, |c| Value::from(c.as_str()));
            let class = string(&container.get_parameter_bag().resolve_value(&class, &[])?);

            if !container.class_registry().is_a(&class, VOTER_INTERFACE) {
                return Err(Error::logic(format!(
                    "\"{class}\" must implement the \"{VOTER_INTERFACE}\" when used as a voter."
                )));
            }

            if debug {
                let debug_voter_service_id = format!(".debug.security.voter.{voter_service_id}");
                let _ = voter_services.push(ref_value(&debug_voter_service_id));

                container
                    .register(&debug_voter_service_id, Some(TRACEABLE_VOTER))?
                    .add_argument(voter.clone())
                    .add_argument(ref_value("event_dispatcher"));
            } else {
                let _ = voter_services.push(voter.clone());
            }
        }

        container
            .get_definition("security.access.decision_manager")?
            .replace_argument(0, Value::from(IteratorArgument::new(voter_services)))?;
        Ok(())
    }
}
