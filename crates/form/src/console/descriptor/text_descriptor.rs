//! Port of Symfony\Component\Form\Console\Descriptor\TextDescriptor.php:
//! the `txt` format of `debug:form`.
//!
//! The `FileLinkFormatter` of upstream's constructor is not ported: class
//! names are written without links (as upstream writes them without a
//! formatter).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Console/Descriptor/TextDescriptor.php

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_console::exception::Result;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::{Cell, TableCell};
use symfony_console::output::output::OutputInterface as _;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_options_resolver::OptionsResolver;

use super::descriptor::{
    Describable, DescribeOptions, DescriptorInterface, Grouped, allowed_values_value,
    closures_value, collect_options, filter_options_by_deprecated, get_option_definition,
    key_string, keys_value, nested_resolver, sort_keys, strings_value,
};
use crate::resolved_form_type_interface::ResolvedFormTypeInterface;

/// `TextDescriptor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TextDescriptor;

/// One cell of an options column: an option, a class header, a
/// `TableSeparator` or `null`.
#[derive(Debug, Clone)]
enum OptionCell {
    Text(String),
    Separator,
    Null,
}

/// A column of the options table.
type Column = Vec<OptionCell>;

/// `\array_slice(explode('\\', $fqcn), -1)[0]`.
fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

impl DescriptorInterface for TextDescriptor {
    fn describe(
        &mut self,
        output: &mut SymfonyStyle<'_>,
        object: Describable<'_>,
        options: &DescribeOptions,
    ) -> Result<()> {
        match object {
            Describable::Defaults => describe_defaults(output, options),
            Describable::ResolvedFormType(type_) => {
                describe_resolved_form_type(output, type_, options)
            }
            Describable::OptionsResolver(resolver) => describe_option(output, resolver, options),
        }
    }
}

/// `listing(array_map($this->formatClassLink(...), $classes))`.
fn listing(output: &mut SymfonyStyle<'_>, classes: &[String]) -> Result<()> {
    let classes: Vec<&str> = classes.iter().map(String::as_str).collect();
    output.listing(&classes)
}

/// `describeDefaults($options)`.
fn describe_defaults(output: &mut SymfonyStyle<'_>, options: &DescribeOptions) -> Result<()> {
    if !options.core_types.is_empty() {
        output.section("Built-in form types (Symfony\\Component\\Form\\Extension\\Core\\Type)")?;
        let short_class_names: Vec<&str> = options
            .core_types
            .iter()
            .map(|fqcn| short_name(fqcn))
            .collect();
        for chunk in short_class_names.chunks(5) {
            output.writeln(&format!(" {}", chunk.join(", ")))?;
        }
    }

    if !options.service_types.is_empty() {
        output.section("Service form types")?;
        listing(output, &options.service_types)?;
    }

    if !options.data_class_types.is_empty() {
        output.section("Data class form types")?;
        listing(output, &options.data_class_types)?;
    }

    if !options.show_deprecated {
        if !options.extensions.is_empty() {
            output.section("Type extensions")?;
            listing(output, &options.extensions)?;
        }

        if !options.guessers.is_empty() {
            output.section("Type guessers")?;
            listing(output, &options.guessers)?;
        }
    }

    Ok(())
}

/// `describeResolvedFormType($resolvedFormType, $options)`.
fn describe_resolved_form_type(
    output: &mut SymfonyStyle<'_>,
    resolved_form_type: &dyn ResolvedFormTypeInterface,
    options: &DescribeOptions,
) -> Result<()> {
    let mut collected = collect_options(resolved_form_type)?;

    if options.show_deprecated {
        filter_options_by_deprecated(&mut collected, resolved_form_type)?;
    }

    // array_filter([...]), then the headers in the same order
    let mut form_options: Vec<(&str, Column)> = Vec::new();
    if !collected.own_options.is_empty() {
        let mut own = collected.own_options.clone();
        sort_keys(&mut own);
        form_options.push((
            "Options",
            own.iter()
                .map(|k| option_cell(k, &collected.required_options))
                .collect(),
        ));
    }
    for (header, grouped) in [
        ("Overridden options", &collected.overridden_options),
        ("Parent options", &collected.parent_options),
        ("Extension options", &collected.extension_options),
    ] {
        if !grouped.is_empty() {
            form_options.push((
                header,
                normalize_and_sort_grouped(grouped, &collected.required_options),
            ));
        }
    }

    let inner_type = resolved_form_type.get_inner_type();
    output.title(&format!(
        "{} (Block prefix: \"{}\")",
        inner_type.class(),
        OutputFormatter::escape(&inner_type.get_block_prefix())
    ))?;

    if !form_options.is_empty() {
        let headers = form_options.iter().map(|(h, _)| Cell::from(*h)).collect();
        let rows = build_table_rows(&form_options);
        output.table(headers, rows)?;
    }

    if !collected.parents.is_empty() {
        output.section("Parent types")?;
        listing(output, &collected.parents)?;
    }

    if !collected.extensions.is_empty() {
        output.section("Type extensions")?;
        listing(output, &collected.extensions)?;
    }

    Ok(())
}

/// `describeOption($optionsResolver, $options)`.
fn describe_option(
    output: &mut SymfonyStyle<'_>,
    options_resolver: &OptionsResolver,
    options: &DescribeOptions,
) -> Result<()> {
    let option = options.option.clone().unwrap_or_default();
    let definition = get_option_definition(options_resolver, &option)?;

    let mut dump = Dumper::new(output.output());
    let mut map: Vec<(&str, Option<Value>)> = Vec::new();
    if definition.deprecated {
        map.extend([
            ("Deprecated", Some(Value::Bool(definition.deprecated))),
            (
                "Deprecation package",
                definition.deprecation_package.as_deref().map(Value::from),
            ),
            (
                "Deprecation version",
                definition.deprecation_version.as_deref().map(Value::from),
            ),
            (
                "Deprecation message",
                definition.deprecation_message.as_deref().map(Value::from),
            ),
        ]);
    }
    map.extend([
        ("Info", definition.info.as_deref().map(Value::from)),
        ("Required", Some(Value::Bool(definition.required))),
        ("Default", definition.default.clone()),
        (
            "Allowed types",
            definition.allowed_types.as_deref().map(strings_value),
        ),
        (
            "Allowed values",
            definition.allowed_values.as_ref().map(allowed_values_value),
        ),
        (
            "Normalizers",
            definition.normalizers.as_deref().map(closures_value),
        ),
        ("Nested Options", None),
    ]);

    let mut rows = Vec::new();
    for (label, value) in map {
        let mut value = value.map_or_else(
            || "-".to_owned(),
            |value| OutputFormatter::escape(&dump.dump(&value)),
        );
        if label == "Default"
            && let Some(lazy) = &definition.lazy
        {
            value = format!(
                "Value: {value}\n\nClosure(s): {}",
                OutputFormatter::escape(&dump.dump(&closures_value(lazy)))
            );
        } else if label == "Nested Options"
            && let Some(nested_options) = &definition.nested_options
        {
            let nested_resolver = nested_resolver(nested_options, options_resolver)?;
            value = OutputFormatter::escape(
                &dump.dump(&keys_value(&nested_resolver.get_defined_options())),
            );
        }

        rows.push(Row::cells([format!("<info>{label}</info>"), value]));
        rows.push(Row::separator());
    }
    rows.pop();

    let class = options.type_.as_ref().map_or("", |t| t.class());
    output.title(&format!("{class} ({})", OutputFormatter::escape(&option)))?;
    output.table(Vec::new(), rows)
}

/// `$formatOption($option)`: the escaped name, marked when the option is
/// required.
fn option_cell(option: &Key, required: &[Key]) -> OptionCell {
    let name = OutputFormatter::escape(&key_string(option));
    let is_required = matches!(option, Key::Str(_)) && required.contains(option);
    OptionCell::Text(if is_required {
        format!("{name} <info>(required)</info>")
    } else {
        name
    })
}

/// `buildTableRows($headers, $options)`.
fn build_table_rows(form_options: &[(&str, Column)]) -> Vec<Row> {
    // count(max($options)): the longest column
    let count = form_options
        .iter()
        .map(|(_, column)| column.len())
        .max()
        .unwrap_or(0);
    let mut table_rows = Vec::with_capacity(count);
    for i in 0..count {
        let mut cells = Vec::with_capacity(form_options.len());
        for (_, column) in form_options {
            cells.push(match column.get(i) {
                Some(OptionCell::Text(option)) => Cell::from(option.as_str()),
                Some(OptionCell::Separator) => separator_cell(),
                Some(OptionCell::Null) | None => Cell::null(),
            });
        }
        table_rows.push(Row::cells(cells));
    }
    table_rows
}

/// `new TableSeparator()` as a cell.
fn separator_cell() -> Cell {
    // TableSeparator::__construct([]) cannot fail
    TableCell::separator(&[]).map_or_else(|_| Cell::null(), Cell::from)
}

/// `normalizeAndSortOptionsColumns()` for a column of options by class:
/// each class's short name, a separator and its sorted options, the
/// classes apart by a `null` cell.
fn normalize_and_sort_grouped(grouped: &Grouped, required: &[Key]) -> Column {
    let mut column = Vec::new();
    for (class, opts) in grouped {
        if opts.is_empty() {
            continue;
        }
        if !column.is_empty() {
            column.push(OptionCell::Null);
        }
        column.push(OptionCell::Text(format!(
            "<info>{}</info>",
            short_name(class)
        )));
        column.push(OptionCell::Separator);
        let mut opts = opts.clone();
        sort_keys(&mut opts);
        column.extend(opts.iter().map(|k| option_cell(k, required)));
    }
    column
}
