//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerSecretsConfiguration()` and
//! `registerSecurityCsrfConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{Error, Result};

use super::php::{get, php_logic, string};
use super::{Ctx, FrameworkExtension};

const LAZY_STRING: &str = "Symfony\\Component\\String\\LazyString";
const CSRF_TOKEN: &str = "Symfony\\Component\\Security\\Csrf\\CsrfToken";
const CSRF_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\CsrfExtension";

impl FrameworkExtension {
    /// `registerSecretsConfiguration($config, $container, $loader, $secret)`.
    pub(super) fn register_secrets_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
        secret: &Value,
    ) -> Result<()> {
        if !self.read_config_enabled("secrets", ctx, config)? {
            let mut c = ctx.c();
            for id in [
                "console.command.secrets_set",
                "console.command.secrets_list",
                "console.command.secrets_reveal",
                "console.command.secrets_remove",
                "console.command.secrets_generate_key",
                "console.command.secrets_decrypt_to_local",
                "console.command.secrets_encrypt_from_local",
            ] {
                c.remove_definition(id);
            }

            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();

        ctx.load("secrets.php")?;

        let mut c = ctx.c();
        let mut used_envs = Vec::new();
        c.resolve_env_placeholders(
            secret.clone(),
            &EnvFormat::Placeholder,
            Some(&mut used_envs),
        )?;
        // substr(key($usedEnvs), 1 + (strrpos(key($usedEnvs), ':') ?: -1))
        let secret_env_var = match used_envs.as_slice() {
            [env] => {
                let start = match env.rfind(':') {
                    Some(at) if at > 0 => at + 1,
                    _ => 0,
                };
                Value::from(&env[start..])
            }
            _ => Value::Null,
        };
        c.get_definition("secrets.vault")?
            .replace_argument(2, secret_env_var)?;
        c.get_definition("secrets.vault")?
            .replace_argument(0, get(&config, "vault_directory").clone())?;

        if get(&config, "local_dotenv_file").is_truthy() {
            c.get_definition("secrets.local_vault")?
                .replace_argument(0, get(&config, "local_dotenv_file").clone())?;
        } else {
            c.remove_definition("secrets.local_vault");
        }

        if get(&config, "decryption_env_var").is_truthy() {
            let decryption_env_var = string(get(&config, "decryption_env_var"));
            let valid =
                php2rs_compatibility_tools::regex::Pcre::new(br"/^(?:[-.\w\\]*+:)*+[\w.]++$/")
                    .ok()
                    .and_then(|r| r.is_match(decryption_env_var.as_bytes()).ok())
                    .unwrap_or(false);
            if !valid {
                return Err(Error::invalid_argument(format!(
                    "Invalid value \"{decryption_env_var}\" set as \"decryption_env_var\": only \"word\" and dot characters are allowed."
                )));
            }

            if ctx.classes.will_be_available(
                "symfony/string",
                LAZY_STRING,
                &["symfony/framework-bundle"],
            ) {
                c.get_definition("secrets.decryption_key")?
                    .replace_argument(1, decryption_env_var)?;
            } else {
                c.get_definition("secrets.vault")?
                    .replace_argument(1, format!("%env({decryption_env_var})%"))?;
                c.remove_definition("secrets.decryption_key");
            }
        } else {
            c.get_definition("secrets.vault")?
                .replace_argument(1, Value::Null)?;
            c.remove_definition("secrets.decryption_key");
        }
        Ok(())
    }

    /// `registerSecurityCsrfConfiguration($config, $container, $loader)`.
    pub(super) fn register_security_csrf_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
    ) -> Result<()> {
        if !self.read_config_enabled("csrf_protection", ctx, config)? {
            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();

        if !ctx.classes.class_exists(CSRF_TOKEN) {
            return Err(Error::logic(
                "CSRF support cannot be enabled as the Security CSRF component is not installed. Try running \"composer require symfony/security-csrf\".",
            ));
        }
        let stateless_token_ids = get(&config, "stateless_token_ids").is_truthy();
        if !stateless_token_ids && !self.is_initialized_config_enabled("session")? {
            return Err(php_logic("CSRF protection needs sessions to be enabled."));
        }

        // Enable services for CSRF protection (even without forms)
        ctx.load("security_csrf.php")?;

        let c = &mut ctx.c();
        if !ctx.classes.class_exists(CSRF_EXTENSION) {
            c.remove_definition("twig.extension.security_csrf");
        }

        if !stateless_token_ids {
            c.remove_definition("security.csrf.same_origin_token_manager");
            c.remove_definition("security.csrf.same_origin_listener");

            return Ok(());
        }

        c.get_definition("security.csrf.same_origin_token_manager")?
            .replace_argument(3, get(&config, "stateless_token_ids").clone())?
            .replace_argument(4, get(&config, "check_header").clone())?
            .replace_argument(5, get(&config, "cookie_name").clone())?;

        c.get_definition("security.csrf.same_origin_listener")?
            .replace_argument(0, get(&config, "cookie_name").clone())?;

        if !self.is_initialized_config_enabled("session")? {
            c.set_alias(
                "security.csrf.token_manager",
                "security.csrf.same_origin_token_manager",
            )?;
            c.get_definition("security.csrf.same_origin_token_manager")?
                .set_decorated_service(
                    None,
                    None,
                    0,
                    symfony_dependency_injection::InvalidBehavior::Exception,
                )?
                .replace_argument(2, Value::Null)?;
        }
        Ok(())
    }
}
