//! The `DependencyInjection` namespace (feature `dependency-injection`):
//! the compiler pass, and the classes a container's registry needs to
//! create it by name and to create the `mime_types` service
//! ([`mime_types_object`]) and what the mailer services take
//! ([`mailer_objects`]).
//!
//! Upstream: none

mod add_mime_type_guesser_pass;
pub mod mailer_objects;
pub mod mime_types_object;

pub use add_mime_type_guesser_pass::AddMimeTypeGuesserPass;
use mailer_objects::HeadersObject;
use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::Pass;

use crate::crypto::SMimeSigner;
use crate::html_to_text_converter::DefaultHtmlToTextConverter;
#[cfg(feature = "html-to-markdown")]
use crate::html_to_text_converter::LeagueHtmlToMarkdownConverter;

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";
const MIME_TYPES_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypesInterface";
const MIME_TYPE_GUESSER_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypeGuesserInterface";

/// Gives `registry` the constructor of [`AddMimeTypeGuesserPass`], which
/// `FrameworkBundle::build()` creates by class name (`new $class()`), and
/// those of `MimeTypes` ([`mime_types_object::construct`]), `Headers`,
/// the signers and the HTML to text converters. A class the registry
/// already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            COMPILER_PASS_INTERFACE,
            MIME_TYPE_GUESSER_INTERFACE,
            mailer_objects::HTML_TO_TEXT_CONVERTER_INTERFACE,
        ],
    );
    if registry.class(MIME_TYPES_INTERFACE).is_none() {
        registry.add_class(
            ClassMetadata::interface(MIME_TYPES_INTERFACE)
                .with_interfaces(&[MIME_TYPE_GUESSER_INTERFACE]),
        );
    }
    registry.add_implementation(
        ClassMetadata::class(AddMimeTypeGuesserPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file("vendor://symfony/mime/DependencyInjection/AddMimeTypeGuesserPass.php")
            .with_constructor(|_| Ok(Pass::new(AddMimeTypeGuesserPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(mime_types_object::MIME_TYPES)
            .with_interfaces(&[MIME_TYPES_INTERFACE, MIME_TYPE_GUESSER_INTERFACE])
            .with_constructor(mime_types_object::construct)
            .with_method(
                MethodMetadata::public("getDefault")
                    .with_static(true)
                    .with_return_type("self")
                    .with_implementation(|_| Ok(mime_types_object::default())),
            ),
    );
    registry.add_implementation(
        ClassMetadata::class(mailer_objects::HEADERS)
            .with_constructor(|_| Ok(Value::new_object(HeadersObject::default()))),
    );
    registry.add_implementation(
        ClassMetadata::class(mailer_objects::DKIM_SIGNER)
            .with_constructor(mailer_objects::construct_dkim_signer),
    );
    registry.add_implementation(
        ClassMetadata::class(SMimeSigner::CLASS)
            .with_constructor(mailer_objects::construct_smime_signer),
    );
    #[cfg(feature = "pgp")]
    {
        registry.add_implementation(
            ClassMetadata::class(crate::crypto::PgpSigner::CLASS)
                .with_constructor(|a| Ok(mailer_objects::construct_pgp_signer(a))),
        );
        registry.add_implementation(
            ClassMetadata::class(crate::crypto::PgpEncrypter::CLASS)
                .with_constructor(|a| Ok(mailer_objects::construct_pgp_encrypter(a))),
        );
    }
    registry.add_implementation(
        ClassMetadata::class(DefaultHtmlToTextConverter::CLASS)
            .with_interfaces(&[mailer_objects::HTML_TO_TEXT_CONVERTER_INTERFACE])
            .with_constructor(|_| {
                Ok(mailer_objects::converter_value(
                    DefaultHtmlToTextConverter::CLASS,
                    Box::new(DefaultHtmlToTextConverter::new()),
                ))
            }),
    );
    #[cfg(feature = "html-to-markdown")]
    registry.add_implementation(
        ClassMetadata::class(LeagueHtmlToMarkdownConverter::CLASS)
            .with_interfaces(&[mailer_objects::HTML_TO_TEXT_CONVERTER_INTERFACE])
            .with_constructor(|_| {
                Ok(mailer_objects::converter_value(
                    LeagueHtmlToMarkdownConverter::CLASS,
                    Box::new(LeagueHtmlToMarkdownConverter::new()),
                ))
            }),
    );
}
