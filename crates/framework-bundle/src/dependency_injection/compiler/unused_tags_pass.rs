//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\UnusedTagsPass.php:
//! logs the tags no pass used, with the known tags close to each one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/UnusedTagsPass.php

use php2rs_compatibility_tools::value::string::levenshtein;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `UnusedTagsPass`.
#[derive(Debug, Clone, Default)]
pub struct UnusedTagsPass;

impl UnusedTagsPass {
    /// `UnusedTagsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\UnusedTagsPass";

    /// `UnusedTagsPass::KNOWN_TAGS`: the tags Symfony's own passes use.
    pub const KNOWN_TAGS: &'static [&'static str] = &[
        ".workflow.attribute",
        "asset_mapper.compiler",
        "assets.package",
        "auto_alias",
        "cache.pool",
        "cache.pool.clearer",
        "cache.taggable",
        "chatter.transport_factory",
        "config_cache.resource_checker",
        "console.argument_value_resolver",
        "console.command",
        "console.command.service_arguments",
        "container.callable_service",
        "container.decoration_order",
        "container.env_var_loader",
        "container.env_var_processor",
        "container.excluded",
        "container.hot_path",
        "container.no_preload",
        "container.preload",
        "container.private",
        "container.remove_if_missing",
        "container.reversible",
        "container.service_locator",
        "container.service_locator_context",
        "container.service_subscriber",
        "container.tracked_for_reset",
        "controller.argument_value_resolver",
        "controller.service_arguments",
        "controller.targeted_value_resolver",
        "data_collector",
        "doctrine.event_listener",
        "doctrine.orm.entity",
        "event_dispatcher.dispatcher",
        "expression_language.compiled",
        "flysystem.storage",
        "form.type",
        "form.type_extension",
        "form.type_guesser",
        "html_sanitizer",
        "http_client.client",
        "json_path.function",
        "json_schema.class_schema_resolver",
        "json_schema.definition_processor",
        "json_schema.property_schema_enricher",
        "json_schema.property_schema_provider",
        "json_streamer.property_value_transformer",
        "json_streamer.value_object_transformer",
        "json_streamer.value_transformer",
        "kernel.cache_clearer",
        "kernel.cache_warmer",
        "kernel.event_listener",
        "kernel.event_subscriber",
        "kernel.fragment_renderer",
        "kernel.locale_aware",
        "kernel.reset",
        "kernel.test_state",
        "key_management.blind_index",
        "key_management.client",
        "key_management.factory",
        "key_management.flysystem",
        "ldap",
        "lock.factory",
        "mailer.transport_factory",
        "messenger.bus",
        "messenger.message_handler",
        "messenger.middleware",
        "messenger.receiver",
        "messenger.stamp_header_mapper",
        "messenger.transport_factory",
        "mime.mime_type_guesser",
        "monolog.logger",
        "notifier.channel",
        "object_mapper.condition_callable",
        "object_mapper.transform_callable",
        "property_info.access_extractor",
        "property_info.constructor_extractor",
        "property_info.initializable_extractor",
        "property_info.list_extractor",
        "property_info.name_extractor",
        "property_info.type_extractor",
        "property_info.warmup_class_provider",
        "proxy",
        "rate_limiter",
        "remote_event.consumer",
        "routing.condition_service",
        "routing.controller",
        "routing.expression_language_function",
        "routing.expression_language_provider",
        "routing.loader",
        "routing.route_loader",
        "scheduler.schedule_provider",
        "scheduler.task",
        "security.access_token_handler.oidc.encryption_algorithm",
        "security.access_token_handler.oidc.signature_algorithm",
        "security.authenticator.login_linker",
        "security.expression_language_provider",
        "security.remember_me_handler",
        "security.voter",
        "serializer.encoder",
        "serializer.normalizer",
        "serializer.warmup_class_provider",
        "texter.transport_factory",
        "translation.dumper",
        "translation.extractor",
        "translation.extractor.visitor",
        "translation.loader",
        "translation.provider_factory",
        "twig.extension",
        "twig.loader",
        "twig.runtime",
        "validator.attribute_metadata",
        "validator.auto_mapper",
        "validator.constraint_validator",
        "validator.group_provider",
        "validator.initializer",
        "validator.warmup_class_provider",
        "workflow",
    ];

    /// `new UnusedTagsPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for UnusedTagsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // array_unique(array_merge($container->findTags(), self::KNOWN_TAGS))
        let mut tags: Vec<String> = Vec::new();
        for tag in container
            .find_tags()
            .into_iter()
            .chain(Self::KNOWN_TAGS.iter().map(|t| (*t).to_string()))
        {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }

        for tag in container.find_unused_tags() {
            // skip known tags
            if Self::KNOWN_TAGS.contains(&tag.as_str()) {
                continue;
            }

            // check for typos
            let mut candidates: Vec<&str> = Vec::new();
            for defined_tag in &tags {
                if *defined_tag == tag {
                    continue;
                }

                // levenshtein($tag, $definedTag) <= \strlen($tag) / 3
                if defined_tag.contains(tag.as_str())
                    || levenshtein(tag.as_bytes(), defined_tag.as_bytes()) * 3 <= tag.len()
                {
                    candidates.push(defined_tag);
                }
            }

            let services: Vec<String> = container
                .find_tagged_service_ids(&tag, false)?
                .keys()
                .map(str::to_string)
                .collect();
            let mut message = format!(
                "Tag \"{tag}\" was defined on service(s) \"{}\", but was never used.",
                services.join("\", \"")
            );
            if !candidates.is_empty() {
                message.push_str(" Did you mean \"");
                message.push_str(&candidates.join("\", \""));
                message.push_str("\"?");
            }

            container.log(Self::CLASS, &message)?;
        }
        Ok(())
    }
}
