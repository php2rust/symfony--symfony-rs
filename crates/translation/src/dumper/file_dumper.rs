//! Port of Symfony\Component\Translation\Dumper\FileDumper.php: each
//! domain of a catalogue written to `<path>/<relative path>`, the relative
//! path made from a template (`%domain%.%locale%.%extension%`). A domain's
//! `+intl-icu` messages go to a file of their own.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/FileDumper.php

use std::path::Path;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::DumperInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

/// The default `$relativePathTemplate`.
pub const DEFAULT_RELATIVE_PATH_TEMPLATE: &str = "%domain%.%locale%.%extension%";

/// `FileDumper`'s abstract methods and its template.
pub trait FileDumper: Send + Sync {
    /// `formatCatalogue($messages, $domain, $options)`.
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error>;

    /// `getExtension()`.
    fn get_extension(&self) -> &str;

    /// `$relativePathTemplate`.
    fn relative_path_template(&self) -> &str;
}

fn path_of(bytes: &[u8]) -> std::path::PathBuf {
    php2rs_compatibility_tools::value::path::to_path(bytes).unwrap_or_default()
}

/// `getRelativePath($domain, $locale)`: `strtr()` of the template.
fn get_relative_path(dumper: &dyn FileDumper, domain: &[u8], locale: &[u8]) -> Vec<u8> {
    let template = dumper.relative_path_template().as_bytes();
    let pairs: [(&[u8], &[u8]); 3] = [
        (b"%domain%", domain),
        (b"%locale%", locale),
        (b"%extension%", dumper.get_extension().as_bytes()),
    ];
    let mut out = Vec::with_capacity(template.len());
    let mut i = 0;
    'outer: while i < template.len() {
        for (from, to) in pairs {
            if template[i..].starts_with(from) {
                out.extend_from_slice(to);
                i += from.len();
                continue 'outer;
            }
        }
        out.push(template[i]);
        i += 1;
    }
    out
}

fn join(base: &[u8], relative: &[u8]) -> Vec<u8> {
    let mut path = base.to_vec();
    path.push(b'/');
    path.extend_from_slice(relative);
    path
}

/// `writeFile($path, $contents)`.
fn write_file(path: &[u8], contents: &[u8]) -> Result<(), Error> {
    let file = path_of(path);
    let directory = file.parent().unwrap_or_else(|| Path::new("."));
    if !directory.is_dir() && std::fs::create_dir_all(directory).is_err() && !directory.is_dir() {
        return Err(Error::new(
            Class::Runtime,
            format!(
                "Unable to create directory \"{}\".",
                directory.to_string_lossy()
            ),
        ));
    }

    std::fs::write(&file, contents).map_err(|_| {
        let mut message = b"Unable to write translation file \"".to_vec();
        message.extend_from_slice(path);
        message.extend_from_slice(b"\".");
        Error::new(Class::Runtime, message)
    })
}

/// `FileDumper::dump($messages, $options)`.
///
/// # Errors
///
/// `InvalidArgumentException` without a `path` option, a
/// `RuntimeException` when a directory or a file cannot be written, and what formatting
/// the catalogue throws.
pub fn dump(
    dumper: &dyn FileDumper,
    messages: &MessageCatalogue,
    options: &PhpArray,
) -> Result<(), Error> {
    let Some(path) = options.get(&Key::from("path")) else {
        return Err(Error::new(
            Class::InvalidArgument,
            "The file dumper needs a path option.",
        ));
    };
    let path = path.to_php_string().unwrap_or_default();
    let path = path.as_bytes();
    let locale = messages.get_locale();

    // save a file for each domain
    for domain in messages.get_domains().values() {
        let domain = domain.to_php_string().unwrap_or_default();
        let domain = domain.as_bytes();
        let fullpath = join(path, &get_relative_path(dumper, domain, locale.as_bytes()));

        let mut intl_domain = domain.to_vec();
        intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
        let intl_messages = messages.all(Some(&intl_domain));

        if !intl_messages.is_empty() {
            let intl_path = join(
                path,
                &get_relative_path(dumper, &intl_domain, locale.as_bytes()),
            );
            write_file(
                &intl_path,
                &dumper.format_catalogue(messages, &intl_domain, options)?,
            )?;

            messages.replace(&PhpArray::new(), &intl_domain);

            let result = if messages.all(Some(domain)).is_empty() {
                Ok(())
            } else {
                dumper
                    .format_catalogue(messages, domain, options)
                    .and_then(|content| write_file(&fullpath, &content))
            };
            messages.replace(&intl_messages, &intl_domain);
            result?;
            continue;
        }

        write_file(
            &fullpath,
            &dumper.format_catalogue(messages, domain, options)?,
        )?;
    }
    Ok(())
}

impl<T: FileDumper> DumperInterface for T {
    fn dump(&self, messages: &MessageCatalogue, options: &PhpArray) -> Result<(), Error> {
        dump(self, messages, options)
    }
}

/// `$options[$name]`, when it is set (`isset()`: not `null`).
pub(crate) fn option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    options
        .get(&Key::from(name))
        .filter(|v| !matches!(v, Value::Null))
}
