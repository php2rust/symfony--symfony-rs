//! Port of Symfony\Component\Translation\Command\TranslationTrait.php:
//! the local translations of the push and pull commands, read from the
//! translation paths and filtered by domain.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/TranslationTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Error;
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use crate::reader::TranslationReaderInterface;
use crate::translator_bag::{TranslatorBag, array_diff_key};

/// `readLocalTranslations($locales, $domains, $transPaths)`.
pub(crate) fn read_local_translations(
    reader: &dyn TranslationReaderInterface,
    locales: &[String],
    domains: &[String],
    trans_paths: &[String],
) -> Result<TranslatorBag, Error> {
    let bag = TranslatorBag::new();

    for locale in locales {
        let catalogue = MessageCatalogue::new(locale.as_str(), PhpArray::new());
        for path in trans_paths {
            reader.read(path.as_bytes(), &catalogue)?;
        }

        if domains.is_empty() {
            bag.add_catalogue(catalogue)?;
        } else {
            for domain in domains {
                bag.add_catalogue(filter_catalogue(&catalogue, domain))?;
            }
        }
    }

    Ok(bag)
}

/// `filterCatalogue($catalogue, $domain)`.
fn filter_catalogue(catalogue: &MessageCatalogue, domain: &str) -> MessageCatalogue {
    let filtered_catalogue = MessageCatalogue::new(catalogue.get_locale(), PhpArray::new());

    // extract intl-icu messages only
    let intl_domain = format!("{domain}{INTL_DOMAIN_SUFFIX}");
    let intl_messages = catalogue.all(Some(intl_domain.as_bytes()));
    if !intl_messages.is_empty() {
        filtered_catalogue.add(&intl_messages, intl_domain.as_bytes());
    }

    // extract all messages and subtract intl-icu messages
    let messages = array_diff_key(&catalogue.all(Some(domain.as_bytes())), &intl_messages);
    if !messages.is_empty() {
        filtered_catalogue.add(&messages, domain.as_bytes());
    }
    for resource in catalogue.get_resources() {
        filtered_catalogue.add_resource(resource);
    }

    copy_metadata(catalogue, &filtered_catalogue, intl_domain.as_bytes());
    copy_metadata(catalogue, &filtered_catalogue, domain.as_bytes());

    filtered_catalogue
}

/// `if ($metadata = $catalogue->getMetadata('', $domain))`, each entry
/// set on the filtered catalogue.
fn copy_metadata(from: &MessageCatalogue, to: &MessageCatalogue, domain: &[u8]) {
    if let Value::Array(metadata) = from.get_metadata(b"", domain) {
        for (key, value) in metadata.iter() {
            to.set_metadata(&key.bytes(), value.clone(), domain);
        }
    }
}
