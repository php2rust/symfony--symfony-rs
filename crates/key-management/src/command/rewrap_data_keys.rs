//! Port of RewrapDataKeysCommand.php: moves the stored data keys under
//! another master key, or another provider. The encrypted payloads stay as
//! they are.
//!
//! Each row is written on its own, so an interrupted run continues when
//! the command runs again. The rows are all read before the first one is
//! written. Each data key is in this process in plaintext while it is
//! wrapped again.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{Command, FAILURE, INVALID, SUCCESS};
use symfony_console::command::invokable_command::{Invocation, SYMFONY_STYLE};
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::{
    Clients, Step, command, names_of, refuse, resolve_data_key_generator, string_at, string_option,
    suggest_clients, text,
};
use crate::data_key::DataKey;
use crate::data_key_store::RewrappableDataKeyStoreInterface;
use crate::exception::{self, DECRYPTION_FAILED, EXCEPTION_INTERFACE, is_a, logic};
use crate::kms::DataKeyKms;
use crate::stored_data_key::StoredDataKey;

const HELP: &str = concat!(
    "The <info>%command.name%</info> command re-wraps every stored data key under another master\n",
    "key, or under another provider entirely. Payloads are left untouched: they refer to\n",
    "data keys, and only the way those keys are protected changes.\n",
    "\n",
    "  <info>%command.invocation% --to=azure --key-id=my-vault-key</info>\n",
    "\n",
    "Without <comment>--to</comment>, the keys are re-wrapped under the client of the store.\n",
    "Without <comment>--key-id</comment>, they are re-wrapped under the master key of the store,\n",
    "when <comment>--to</comment> is that client:\n",
    "\n",
    "  <info>%command.invocation%</info>\n",
    "\n",
    "Restrict the run to the keys a given client still holds, which is what a provider\n",
    "migration looks like while both clients are configured:\n",
    "\n",
    "  <info>%command.invocation% --from=aws --to=azure --key-id=my-vault-key</info>\n",
    "\n",
    "Rows are committed one by one, so an interrupted run is resumed by running the same\n",
    "command again. Start with <comment>--dry-run</comment> to see the scope of the operation.\n",
    "\n",
    "Turning on the wrapping context of a store leaves the rows written before it unreadable.\n",
    "Move them over once with <comment>--accept-unbound</comment>, which also reads the keys wrapped\n",
    "under no context. Every key is re-wrapped under the context of the store, never under none:\n",
    "\n",
    "  <info>%command.invocation% --accept-unbound</info>\n",
    "\n",
    "Every key is also bound again under the first secret of the store. To retire an\n",
    "old secret, run the command once, then remove the old secret.\n",
    "\n",
    "The store refuses the keys bound by Symfony 8.2.0. Move them once with\n",
    "<comment>--accept-v1-bindings</comment>:\n",
    "\n",
    "  <info>%command.invocation% --accept-v1-bindings</info>\n",
    "\n",
    "The command binds a forged row again too. If the database may have been written to,\n",
    "run it on a trusted copy of the table.",
);

/// `final class RewrapDataKeysCommand`:
/// `key-management:rewrap-data-keys`.
#[derive(Debug, Clone, Default)]
pub struct RewrapDataKeysCommand {
    store: Option<Arc<dyn RewrappableDataKeyStoreInterface>>,
    clients: Clients,
    /// The client of the store, which `--to` is by default.
    client: Option<PhpString>,
    /// The master key of the store, which `--key-id` is by default for the
    /// client of the store.
    key_id: Option<PhpString>,
}

/// The arguments of one run.
#[expect(clippy::struct_excessive_bools, reason = "the options of the command")]
struct Target<'a> {
    kms: Arc<dyn DataKeyKms>,
    client: &'a PhpString,
    key_id: &'a PhpString,
    accept_unbound: bool,
    accept_v1_bindings: bool,
}

fn bool_option(parameter: &str, description: &str) -> Parameter {
    Parameter::new(parameter)
        .typed("bool")
        .optional(false)
        .with(OptionAttribute::described(description))
}

impl RewrapDataKeysCommand {
    /// `RewrapDataKeysCommand::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Command\\RewrapDataKeysCommand";

    /// `new Command(null, new RewrapDataKeysCommand($store, $clients,
    /// $client, $keyId))`.
    ///
    /// # Errors
    ///
    /// A definition that the console refuses.
    pub fn command(
        store: Option<Arc<dyn RewrappableDataKeyStoreInterface>>,
        clients: Clients,
        client: Option<PhpString>,
        key_id: Option<PhpString>,
    ) -> Result<Command> {
        let suggested = || suggest_clients(&clients);
        let parameters = vec![
            Parameter::new("io").typed(SYMFONY_STYLE),
            string_option(
                "to",
                OptionAttribute::new(
                    "Name of the KMS client that must wrap the keys from now on, the client of the store by default",
                    "",
                    &[],
                    suggested(),
                ),
            ),
            string_option(
                "keyId",
                OptionAttribute::new(
                    "Master key on that client (backend-specific: alias, ARN, key URL, ...), the master key of the store by default for the client of the store",
                    "key-id",
                    &[],
                    SuggestedValues::None,
                ),
            ),
            string_option(
                "from",
                OptionAttribute::new(
                    "Only move the keys currently wrapped by this client; all of them when omitted",
                    "",
                    &[],
                    suggested(),
                ),
            ),
            bool_option(
                "dryRun",
                "List what would be moved without writing anything",
            ),
            bool_option(
                "acceptUnbound",
                "Also accept the keys wrapped under no context, written before the store bound one",
            ),
            bool_option(
                "acceptV1Bindings",
                "Also accept the keys bound by Symfony 8.2.0",
            ),
        ];
        let command_of = Self {
            store,
            clients,
            client,
            key_id,
        };
        command(
            Self::CLASS,
            AsCommand::with(
                "key-management:rewrap-data-keys",
                Some("Re-wrap stored data keys under another master key or provider"),
                &[],
                false,
                Some(HELP),
                &[],
            ),
            parameters,
            move |invocation| command_of.invoke(invocation),
        )
    }

    /// `__invoke(…)`.
    fn invoke(&self, invocation: &mut Invocation<'_>) -> Step<i64> {
        let to = string_at(invocation, 1);
        let key_id = string_at(invocation, 2);
        let from = string_at(invocation, 3);
        let [dry_run, accept_unbound, accept_v1_bindings] =
            [4, 5, 6].map(|index| matches!(invocation.value(index), Value::Bool(true)));
        let mut style = SymfonyStyle::with_error_style(invocation.input, invocation.output)?;
        let error_io = style.error_io();

        let Some(store) = &self.store else {
            return refuse(
                error_io,
                "No data key store is registered, so there is nothing to re-wrap.",
                FAILURE,
            );
        };
        let to = to.or_else(|| self.client.clone());
        let key_id = if to.is_some() && to == self.client {
            key_id.or_else(|| self.key_id.clone())
        } else {
            key_id
        };
        let Some(key_id) = &key_id else {
            return refuse(
                error_io,
                "The --key-id option is required: it names the master key that must wrap the data keys from now on.",
                INVALID,
            );
        };
        let Some(to) = &to else {
            return refuse(
                error_io,
                "The --to option is required: it names the KMS client that must wrap the data keys from now on.",
                INVALID,
            );
        };
        if let Some(from) = &from
            && !self.has(from)
        {
            let message = format!(
                "Unknown KMS client \"{}\". Available: {}.",
                text(from),
                self.clients
                    .as_ref()
                    .map_or_else(String::new, |clients| names_of(&**clients))
            );
            return refuse(error_io, &message, INVALID);
        }

        let target = Target {
            kms: resolve_data_key_generator(&self.clients, Some(to), error_io)?,
            client: to,
            key_id,
            accept_unbound,
            accept_v1_bindings,
        };
        let rows = store.all(from.as_ref().map(PhpString::as_bytes))?;
        self.move_all(&mut style, &**store, &rows, &target, dry_run)
    }

    fn move_all(
        &self,
        style: &mut StyleWithErrorStyle<'_>,
        store: &dyn RewrappableDataKeyStoreInterface,
        rows: &[StoredDataKey],
        target: &Target<'_>,
        dry_run: bool,
    ) -> Step<i64> {
        let to = text(target.client);
        let mut moved = 0;
        let mut failed = 0;
        for row in rows {
            let reference = bin2hex(row.reference.as_bytes());
            let reference = String::from_utf8_lossy(&reference);
            let (scope, client) = (text(&row.scope), text(&row.client));
            let result = if dry_run {
                Ok(())
            } else {
                self.rewrap(row, target, store.wrapping_context_of(row).as_bytes())
                    .and_then(|rewrapped| {
                        store.rewrap(
                            row,
                            &rewrapped,
                            target.client.as_bytes(),
                            target.accept_v1_bindings,
                        )
                    })
            };
            match result {
                Ok(()) => {
                    moved += 1;
                    let verb = if dry_run { "Would move" } else { "Moved" };
                    style.io().write_all(
                        &[&format!(
                            "{verb} {reference} (scope \"{scope}\") from \"{client}\" to \"{to}\""
                        )],
                        true,
                        VERBOSITY_VERBOSE,
                    )?;
                }
                Err(e) if is_a(&e, EXCEPTION_INTERFACE) => {
                    failed += 1;
                    style.error_io().warning(&[&format!(
                        "Data key {reference} (scope \"{scope}\") stays with \"{client}\": {}",
                        text(&e.message)
                    )])?;
                }
                Err(e) => return Err(e.into()),
            }
        }

        let error_io = style.error_io();
        if failed > 0 {
            let message = format!(
                "{moved} data key(s) moved to \"{to}\", {failed} left behind. Fix the reported causes and run the command again."
            );
            return refuse(error_io, &message, FAILURE);
        }
        error_io.success(&[&if dry_run {
            format!("{moved} data key(s) would move to \"{to}\". Nothing was written.")
        } else {
            format!("{moved} data key(s) now wrapped by \"{to}\".")
        }])?;
        Ok(SUCCESS)
    }

    /// `$this->clients?->has($name)`.
    fn has(&self, name: &PhpString) -> bool {
        self.clients
            .as_ref()
            .is_some_and(|clients| clients.has(name.as_bytes()))
    }

    /// `rewrap($row, $target, $keyId, $context, $acceptUnbound)`: the store
    /// checks the binding of the key before it writes the row.
    fn rewrap(
        &self,
        row: &StoredDataKey,
        target: &Target<'_>,
        context: &[u8],
    ) -> exception::Result<DataKey> {
        let source = match &self.clients {
            Some(clients) if clients.has(row.client.as_bytes()) => {
                clients.get(row.client.as_bytes())?.data_key_kms()
            }
            _ => None,
        };
        let Some(source) = source else {
            return Err(logic(exception::text(&[
                b"the client \"",
                row.client.as_bytes(),
                b"\" that wrapped it is not registered, or cannot unwrap data keys",
            ])));
        };

        let unbound = target.accept_unbound && !context.is_empty();
        let unwrapped = if unbound {
            match source.unwrap_data_key(&row.wrapped, b"") {
                Err(e) if is_a(&e, EXCEPTION_INTERFACE) => {
                    match source.unwrap_data_key(&row.wrapped, context) {
                        // One of the two attempts is expected to fail on
                        // the context: the other failure is the reported one.
                        Err(retry) if is_a(&retry, EXCEPTION_INTERFACE) => {
                            Err(if is_a(&e, DECRYPTION_FAILED) {
                                retry
                            } else {
                                e
                            })
                        }
                        result => result,
                    }
                }
                result => result,
            }
        } else {
            source.unwrap_data_key(&row.wrapped, context)
        }?;

        unwrapped.use_key(|data_key| {
            let wrapped = target
                .kms
                .wrap_data_key(target.key_id.as_bytes(), data_key, context)?;
            Ok(DataKey::new(data_key, wrapped))
        })
    }
}
