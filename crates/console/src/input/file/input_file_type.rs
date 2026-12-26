//! Port of Symfony\Component\Console\Input\File\InputFileType.php: tells
//! whether a command input member (a parameter or a property) takes an
//! [`InputFile`](super::input_file::InputFile), or several.
//!
//! The "array of files" form is detected from the member's `PHPDoc` (`@param
//! InputFile[] $files`, `@var list<InputFile>`, ...), as its declaration
//! holds it. A class that extends `InputFile` is not known here: only the
//! class itself is a file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Input/File/InputFileType.php

use super::input_file::INPUT_FILE_CLASS;
use crate::attribute::reflection::doc_block_type_resolver::resolve_array_item_class;
use crate::attribute::reflection::reflection_member::ReflectionMember;

/// `InputFile::class === $name`.
fn is_input_file_class(name: &str) -> bool {
    name.trim_start_matches('\\')
        .eq_ignore_ascii_case(INPUT_FILE_CLASS)
}

/// `isInputFile($member)`: whether the member expects a single file, e.g.
/// `InputFile $file`.
pub fn is_input_file(member: &ReflectionMember<'_>) -> bool {
    !member.is_variadic() && member.get_type_name().is_some_and(is_input_file_class)
}

/// `isInputFileCollection($member)`: whether the member expects several
/// files, either as a variadic `InputFile ...$files` or as an array
/// narrowed to `InputFile` through a `PHPDoc` (`@param InputFile[] $files`).
pub fn is_input_file_collection(member: &ReflectionMember<'_>) -> bool {
    let Some(type_name) = member.get_type_name() else {
        return false;
    };

    if member.is_variadic() {
        return is_input_file_class(type_name);
    }

    type_name == "array"
        && resolve_array_item_class(member).is_some_and(|class| is_input_file_class(&class))
}
