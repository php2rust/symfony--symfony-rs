//! Port of Symfony\Component\Console\Input\Input.php, with ArrayInput.php,
//! ArgvInput.php, InputInterface.php and StreamableInputInterface.php.
//!
//! PHP's subclasses are the `Source` of one `Input`: an array of
//! parameters (`ArrayInput`) or command-line tokens (`ArgvInput`, and
//! `CompletionInput`, which ignores parse errors). Options and arguments
//! are PHP arrays (`PhpArray`), so keys behave as PHP's do. Tokens are
//! bytes in PHP: values cut from them (`-ofoo`, `-abc`) keep the bytes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! `RawInputInterface` (`getRawArguments()`, `getRawOptions()`,
//! `unparse()`) is the inherent methods of the one [`Input`] type, which
//! every PHP input class here implements.
//!
//! Upstream: symfony/console Input/Input.php Input/ArrayInput.php Input/ArgvInput.php Input/InputInterface.php Input/StreamableInputInterface.php Input/RawInputInterface.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use super::input_argument::InputArgument;
use super::input_definition::InputDefinition;
use super::input_stream::InputStream;
use crate::exception::{ConsoleError, Result};

#[derive(Debug, Clone, PartialEq)]
enum Source {
    /// `ArrayInput`'s parameters.
    Array(PhpArray),
    /// `ArgvInput`'s tokens (the application name already removed).
    Argv { tokens: Vec<String>, lenient: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    definition: InputDefinition,
    options: PhpArray,
    arguments: PhpArray,
    interactive: Interactive,
    source: Source,
    /// `ArgvInput`'s tokens that the last `bind()` did not parse, because
    /// the definition ignores extra arguments.
    unparsed_tokens: Vec<String>,
    /// `ArrayInput::$unparsedParameters`: the same for parameters.
    unparsed_parameters: PhpArray,
    /// `StreamableInputInterface`'s stream (`setStream()`).
    stream: Option<InputStream>,
}

/// `$interactive`. A question that runs out of input turns interaction
/// off (`$input->setInteractive(false)`) on an input its caller still
/// holds, as PHP's object is shared: so the flag can change through a
/// shared borrow.
#[derive(Debug, Default)]
struct Interactive(AtomicBool);

impl Interactive {
    fn new(interactive: bool) -> Self {
        Self(AtomicBool::new(interactive))
    }

    fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Clone for Interactive {
    fn clone(&self) -> Self {
        Self::new(self.get())
    }
}

impl PartialEq for Interactive {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Input {
    /// Moves the input out, leaving an empty `ArrayInput` in its place:
    /// for an event that holds the input while it is dispatched.
    #[must_use]
    pub fn take(&mut self) -> Self {
        let empty = Self {
            definition: InputDefinition::default(),
            options: PhpArray::new(),
            arguments: PhpArray::new(),
            interactive: Interactive::new(true),
            source: Source::Array(PhpArray::new()),
            unparsed_tokens: Vec::new(),
            unparsed_parameters: PhpArray::new(),
            stream: None,
        };
        std::mem::replace(self, empty)
    }

    /// `new ArrayInput($parameters, $definition)`.
    pub fn array(parameters: PhpArray, definition: Option<InputDefinition>) -> Result<Self> {
        Self::construct(Source::Array(parameters), definition)
    }

    /// `new ArgvInput($argv, $definition)`: the first token, the
    /// application's name, is dropped.
    pub fn argv(argv: &[&str], definition: Option<InputDefinition>) -> Result<Self> {
        let tokens = argv.iter().skip(1).map(|t| (*t).to_owned()).collect();
        Self::construct(
            Source::Argv {
                tokens,
                lenient: false,
            },
            definition,
        )
    }

    /// `new ArgvInput(null, $definition)`: the tokens come from
    /// `$_SERVER['argv']`. Tokens are `String`s here, so an argument that
    /// is not UTF-8 is refused (PHP would keep its bytes).
    pub fn argv_from_server(definition: Option<InputDefinition>) -> Result<Self> {
        #[expect(
            clippy::unnecessary_debug_formatting,
            reason = "the message quotes the raw argument"
        )]
        let argv = crate::env::server_argv().map_err(|arg| {
            ConsoleError::Runtime(format!(
                "Argument values expected to be UTF-8, got {arg:?}."
            ))
        })?;
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        Self::argv(&argv, definition)
    }

    /// `new ArgvInput([])` with `setTokens($tokens)` (`StringInput`).
    pub(crate) fn from_tokens(tokens: Vec<String>) -> Self {
        Self {
            definition: InputDefinition::default(),
            options: PhpArray::new(),
            arguments: PhpArray::new(),
            interactive: Interactive::new(true),
            unparsed_tokens: Vec::new(),
            unparsed_parameters: PhpArray::new(),
            stream: None,
            source: Source::Argv {
                tokens,
                lenient: false,
            },
        }
    }

    /// `CompletionInput`'s base: tokens as given, parse errors ignored.
    pub(crate) fn completion(tokens: Vec<String>) -> Self {
        Self {
            definition: InputDefinition::default(),
            options: PhpArray::new(),
            arguments: PhpArray::new(),
            interactive: Interactive::new(true),
            unparsed_tokens: Vec::new(),
            unparsed_parameters: PhpArray::new(),
            stream: None,
            source: Source::Argv {
                tokens,
                lenient: true,
            },
        }
    }

    fn construct(source: Source, definition: Option<InputDefinition>) -> Result<Self> {
        let mut input = Self {
            definition: InputDefinition::default(),
            options: PhpArray::new(),
            arguments: PhpArray::new(),
            interactive: Interactive::new(true),
            unparsed_tokens: Vec::new(),
            unparsed_parameters: PhpArray::new(),
            stream: None,
            source,
        };
        if let Some(definition) = definition {
            input.bind(definition)?;
            input.validate()?;
        }
        Ok(input)
    }

    pub fn definition(&self) -> &InputDefinition {
        &self.definition
    }

    /// `bind($definition)`.
    pub fn bind(&mut self, definition: InputDefinition) -> Result<()> {
        self.arguments = PhpArray::new();
        self.options = PhpArray::new();
        self.definition = definition;
        self.parse()
    }

    fn parse(&mut self) -> Result<()> {
        match self.source.clone() {
            Source::Array(parameters) => self.parse_array(&parameters),
            Source::Argv { tokens, lenient } => {
                let mut parsed: VecDeque<String> = tokens.into();
                let mut parse_options = true;
                self.unparsed_tokens.clear();
                while let Some(token) = parsed.pop_front() {
                    match self.parse_token(&token, parse_options, &mut parsed) {
                        Ok(next) => parse_options = next,
                        // CompletionInput: completed input is almost never valid
                        Err(e) if lenient && e.is_runtime() => {}
                        Err(ConsoleError::UnexpectedArgument(_))
                            if self.definition.ignores_extra_arguments() =>
                        {
                            parsed.push_front(token);
                            self.unparsed_tokens = parsed.into();
                            break;
                        }
                        Err(e) => return Err(e),
                    }
                }
                Ok(())
            }
        }
    }

    /// `validate()`.
    pub fn validate(&self) -> Result<()> {
        let missing: Vec<&str> = self
            .definition
            .get_arguments()
            .iter()
            .filter(|a| a.is_required() && !self.arguments.contains_key(&Key::from(a.get_name())))
            .map(InputArgument::get_name)
            .collect();
        if !missing.is_empty() {
            return Err(ConsoleError::Runtime(format!(
                "Not enough arguments (missing: \"{}\").",
                missing.join(", ")
            )));
        }
        Ok(())
    }

    pub fn is_interactive(&self) -> bool {
        self.interactive.get()
    }

    /// `setInteractive($interactive)`. It takes a shared borrow: see
    /// [`Interactive`].
    pub fn set_interactive(&self, interactive: bool) {
        self.interactive.0.store(interactive, Ordering::Relaxed);
    }

    /// `setStream($stream)` (`StreamableInputInterface`).
    pub fn set_stream(&mut self, stream: InputStream) {
        self.stream = Some(stream);
    }

    /// `getStream()` (`StreamableInputInterface`).
    pub fn get_stream(&self) -> Option<&InputStream> {
        self.stream.as_ref()
    }

    /// `getArguments()`: `array_merge($defaults, $arguments)`.
    pub fn get_arguments(&self) -> PhpArray {
        array_merge(&self.definition.get_argument_defaults(), &self.arguments)
    }

    pub fn get_argument(&self, name: &str) -> Result<Value> {
        if !self.definition.has_argument(name) {
            return Err(ConsoleError::InvalidArgument(format!(
                "The \"{name}\" argument does not exist."
            )));
        }
        match self.arguments.get(&Key::from(name)) {
            Some(value) if !value.is_null() => Ok(value.clone()),
            _ => Ok(self.definition.get_argument(name)?.get_default().clone()),
        }
    }

    pub fn set_argument(&mut self, name: &str, value: Value) -> Result<()> {
        if !self.definition.has_argument(name) {
            return Err(ConsoleError::InvalidArgument(format!(
                "The \"{name}\" argument does not exist."
            )));
        }
        self.arguments.insert(name, value);
        Ok(())
    }

    pub fn has_argument(&self, name: &str) -> bool {
        self.definition.has_argument(name)
    }

    /// `getOptions()`: `array_merge($defaults, $options)`.
    pub fn get_options(&self) -> PhpArray {
        array_merge(&self.definition.get_option_defaults(), &self.options)
    }

    pub fn get_option(&self, name: &str) -> Result<Value> {
        if self.definition.has_negation(name) {
            let value = self.get_option(&self.definition.negation_to_name(name)?)?;
            if value.is_null() {
                return Ok(value);
            }
            return Ok(Value::Bool(!truthy(&value)));
        }
        if !self.definition.has_option(name) {
            return Err(ConsoleError::InvalidArgument(format!(
                "The \"{name}\" option does not exist."
            )));
        }
        match self.options.get(&Key::from(name)) {
            Some(value) => Ok(value.clone()),
            None => Ok(self.definition.get_option(name)?.get_default().clone()),
        }
    }

    pub fn set_option(&mut self, name: &str, value: Value) -> Result<()> {
        if self.definition.has_negation(name) {
            let target = self.definition.negation_to_name(name)?;
            self.options.insert(target, Value::Bool(!truthy(&value)));
            return Ok(());
        }
        if !self.definition.has_option(name) {
            return Err(ConsoleError::InvalidArgument(format!(
                "The \"{name}\" option does not exist."
            )));
        }
        self.options.insert(name, value);
        Ok(())
    }

    pub fn has_option(&self, name: &str) -> bool {
        self.definition.has_option(name) || self.definition.has_negation(name)
    }

    /// `escapeToken($token)`.
    pub fn escape_token(token: &str) -> String {
        let word = !token.is_empty()
            && token
                .chars()
                .all(|c| c == '-' || c == '_' || c.is_ascii_alphanumeric());
        if word {
            token.to_owned()
        } else {
            escapeshellarg(token)
        }
    }

    pub fn get_raw_arguments(&self) -> &PhpArray {
        &self.arguments
    }

    pub fn get_raw_options(&self) -> &PhpArray {
        &self.options
    }

    /// `unparse($optionNames)`.
    pub fn unparse(&self, option_names: Option<&[&str]>) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for (key, parsed) in self.options.iter() {
            let name = key_text(key);
            if option_names.is_some_and(|names| !names.contains(&name.as_str())) {
                continue;
            }
            let option = self.definition.get_option(&name)?;
            if option.is_negatable() {
                out.push(format!(
                    "--{}{name}",
                    if truthy(parsed) { "" } else { "no-" }
                ));
            } else if !option.accept_value() {
                out.push(format!("--{name}"));
            } else if option.is_array() {
                for item in parsed
                    .as_array()
                    .map_or_default(|a| a.values().cloned().collect::<Vec<_>>())
                {
                    out.push(format!("--{name}={}", php_text(&item)));
                }
            } else {
                out.push(format!("--{name}={}", php_text(parsed)));
            }
        }
        Ok(out)
    }

    // ArrayInput / ArgvInput

    /// `getFirstArgument()`.
    pub fn get_first_argument(&self) -> Result<Option<Value>> {
        match &self.source {
            Source::Array(parameters) => {
                for (key, value) in parameters.iter() {
                    if let Key::Str(k) = key
                        && k.as_bytes().first() == Some(&b'-')
                    {
                        continue;
                    }
                    return Ok(Some(value.clone()));
                }
            }
            Source::Argv { tokens, .. } => {
                return Ok(self
                    .get_first_argument_position(tokens)?
                    .map(|position| Value::string(tokens[position].as_str())));
            }
        }
        Ok(None)
    }

    /// `ArgvInput::getFirstArgumentPosition()`.
    fn get_first_argument_position(&self, tokens: &[String]) -> Result<Option<usize>> {
        let mut is_option = false;
        for (i, token) in tokens.iter().enumerate() {
            if token.starts_with('-') {
                if token.contains('=') || i + 1 >= tokens.len() {
                    continue;
                }
                // A long option's name is everything after "--"; for
                // a short option set, only the last one can take a
                // value separated by a space.
                let b = token.as_bytes();
                let name = if b.get(1) == Some(&b'-') {
                    String::from_utf8_lossy(&b[2..]).into_owned()
                } else {
                    String::from_utf8_lossy(&b[b.len() - 1..]).into_owned()
                };
                // isset(): a null value counts as unset
                let has = |n: &str| {
                    self.options
                        .get(&Key::from(n))
                        .is_some_and(|v| !v.is_null())
                };
                if !has(&name) && !self.definition.has_shortcut(&name) {
                    // noop
                } else {
                    let resolved = if has(&name) {
                        name
                    } else {
                        self.definition.shortcut_to_name(&name)?
                    };
                    if has(&resolved)
                        && self
                            .options
                            .get(&Key::from(resolved.as_str()))
                            .is_some_and(|v| {
                                v.as_string()
                                    .is_some_and(|s| s.as_bytes() == tokens[i + 1].as_bytes())
                            })
                    {
                        is_option = true;
                    }
                }
                continue;
            }
            if is_option {
                is_option = false;
                continue;
            }
            return Ok(Some(i));
        }
        Ok(None)
    }

    /// `hasParameterOption($values, $onlyParams)`.
    pub fn has_parameter_option(&self, values: &[&str], only_params: bool) -> bool {
        match &self.source {
            Source::Array(parameters) => {
                for (key, value) in parameters.iter() {
                    let v = match key {
                        Key::Int(_) => value.clone(),
                        Key::Str(s) => Value::String(s.clone()),
                    };
                    if only_params && v.as_string().is_some_and(|s| s.as_bytes() == b"--") {
                        return false;
                    }
                    if values
                        .iter()
                        .any(|candidate| loose_equals_str(&v, candidate))
                    {
                        return true;
                    }
                }
            }
            Source::Argv { tokens, .. } => {
                for token in tokens {
                    if only_params && token == "--" {
                        return false;
                    }
                    for value in values {
                        let leading = if value.starts_with("--") {
                            format!("{value}=")
                        } else {
                            (*value).to_owned()
                        };
                        if token == value || (!leading.is_empty() && token.starts_with(&leading)) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// `getParameterOption($values, $default, $onlyParams)`.
    pub fn get_parameter_option(
        &self,
        values: &[&str],
        default: Value,
        only_params: bool,
    ) -> Value {
        match &self.source {
            Source::Array(parameters) => {
                for (key, value) in parameters.iter() {
                    let is_dashdash =
                        |v: &Value| v.as_string().is_some_and(|s| s.as_bytes() == b"--");
                    if only_params
                        && (matches!(key, Key::Str(s) if s.as_bytes() == b"--")
                            || (matches!(key, Key::Int(_)) && is_dashdash(value)))
                    {
                        return default;
                    }
                    match key {
                        Key::Int(_) => {
                            if values.iter().any(|c| loose_equals_str(value, c)) {
                                return Value::Bool(true);
                            }
                        }
                        Key::Str(s) => {
                            if values
                                .iter()
                                .any(|c| loose_equals_str(&Value::String(s.clone()), c))
                            {
                                return value.clone();
                            }
                        }
                    }
                }
            }
            Source::Argv { tokens, .. } => {
                let mut tokens: VecDeque<&String> = tokens.iter().collect();
                while let Some(token) = tokens.pop_front() {
                    if only_params && token == "--" {
                        return default;
                    }
                    for value in values {
                        if token == value {
                            return tokens
                                .pop_front()
                                .map_or(Value::Null, |t| Value::string(t.as_str()));
                        }
                        let leading = if value.starts_with("--") {
                            format!("{value}=")
                        } else {
                            (*value).to_owned()
                        };
                        if !leading.is_empty() && token.starts_with(&leading) {
                            return Value::String(PhpString::from(
                                &token.as_bytes()[leading.len()..],
                            ));
                        }
                    }
                }
            }
        }
        default
    }

    /// `$input instanceof ArgvInput`; any other input is an `ArrayInput`.
    pub fn is_argv(&self) -> bool {
        matches!(self.source, Source::Argv { .. })
    }

    /// `ArgvInput::getRawTokens($strip)`.
    pub fn get_raw_tokens(&self, strip: bool) -> Result<Vec<String>> {
        let Source::Argv { tokens, .. } = &self.source else {
            return Ok(Vec::new());
        };
        if !strip {
            return Ok(tokens.clone());
        }
        Ok(self
            .get_first_argument_position(tokens)?
            .map_or_default(|position| tokens[position + 1..].to_vec()))
    }

    /// `getUnparsedTokens()`: the tokens left when the definition ignores
    /// extra arguments ([`InputDefinition::set_ignore_extra_arguments`]).
    /// The parameters of an `ArrayInput` become tokens as `argv` has them.
    pub fn get_unparsed_tokens(&self) -> Vec<String> {
        if matches!(self.source, Source::Argv { .. }) {
            return self.unparsed_tokens.clone();
        }
        let is_separator = |v: &Value| v.as_string().is_some_and(|s| s.as_bytes() == b"--");
        let mut tokens = Vec::new();
        let mut arguments = Vec::new();
        let mut escaped = false;
        for (key, value) in self.unparsed_parameters.iter() {
            if let Key::Str(name) = key {
                if name.as_bytes().starts_with(b"-") && name.as_bytes() != b"--" {
                    tokens.extend(self.unparse_option(&name.to_string_lossy(), value));
                    continue;
                }
                // a named parameter targets an argument of the command
                // itself, it can never name a sub-command
                escaped = true;
                if name.as_bytes() == b"--" {
                    continue;
                }
            }
            if is_separator(value) {
                escaped = true;
                continue;
            }
            let target = if escaped { &mut arguments } else { &mut tokens };
            match value.as_array() {
                Some(list) => target.extend(list.values().map(php_text)),
                None => target.push(php_text(value)),
            }
        }
        if escaped {
            tokens.push("--".to_owned());
            tokens.append(&mut arguments);
        }
        tokens
    }

    /// `ArrayInput::unparseOption()`: an option parameter as tokens, the
    /// way [`Input::unparse`] writes it.
    fn unparse_option(&self, key: &str, value: &Value) -> Vec<String> {
        let short = !key.starts_with("--");
        let name = key.trim_start_matches('-');
        let option = if !short && self.definition.has_option(name) {
            self.definition.get_option(name).ok()
        } else if short && self.definition.has_shortcut(name) {
            self.definition.get_option_for_shortcut(name).ok()
        } else {
            None
        };

        let values: Vec<&Value> = match value.as_array() {
            Some(list) => list.values().collect(),
            None => vec![value],
        };
        let mut tokens = Vec::new();
        for v in values {
            match option {
                Some(option) if option.is_negatable() => {
                    let no = if truthy(v) { "" } else { "no-" };
                    tokens.push(format!("--{no}{}", option.get_name()));
                }
                Some(option) if !option.accept_value() => {
                    // a value-less option set to false was not passed
                    if truthy(v) {
                        tokens.push(key.to_owned());
                    }
                }
                _ if matches!(v, Value::Null | Value::Bool(true))
                    || v.as_string().is_some_and(PhpString::is_empty) =>
                {
                    tokens.push(key.to_owned());
                }
                _ if short => tokens.extend([key.to_owned(), php_text(v)]),
                _ => tokens.push(format!("{key}={}", php_text(v))),
            }
        }
        tokens
    }

    /// `__toString()`.
    pub fn to_php_string(&self) -> String {
        match &self.source {
            Source::Array(parameters) => {
                let mut params: Vec<String> = Vec::new();
                for (key, value) in parameters.iter() {
                    if let Key::Str(k) = key
                        && k.as_bytes().first() == Some(&b'-')
                    {
                        let param = k.to_string_lossy().into_owned();
                        let glue = if k.as_bytes().get(1) == Some(&b'-') {
                            "="
                        } else {
                            " "
                        };
                        let one = |v: &Value| {
                            let text = php_text(v);
                            if loose_equals_str(v, "") {
                                param.clone()
                            } else {
                                format!("{param}{glue}{}", Self::escape_token(&text))
                            }
                        };
                        match value.as_array() {
                            Some(list) => params.extend(list.values().map(one)),
                            // a flag: `--verbose` for `true`
                            None if matches!(value, Value::Bool(true)) => params.push(param),
                            None => params.push(one(value)),
                        }
                    } else {
                        match value.as_array() {
                            Some(list) => params.push(
                                list.values()
                                    .map(|v| Self::escape_token(&php_text(v)))
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            ),
                            None => params.push(Self::escape_token(&php_text(value))),
                        }
                    }
                }
                params.join(" ")
            }
            Source::Argv { tokens, .. } => tokens
                .iter()
                .map(|token| {
                    // {^(-[^=]+=)(.+)}: `.` stops at a newline, and what
                    // follows it is dropped
                    if token.starts_with('-')
                        && let Some(eq) = token.find('=')
                        && eq > 1
                    {
                        let value = token[eq + 1..].split('\n').next().unwrap_or_default();
                        if !value.is_empty() {
                            return format!("{}{}", &token[..=eq], Self::escape_token(value));
                        }
                    }
                    if !token.is_empty() && !token.starts_with('-') {
                        return Self::escape_token(token);
                    }
                    token.clone()
                })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }

    // ArrayInput::parse()

    fn parse_array(&mut self, parameters: &PhpArray) -> Result<()> {
        self.unparsed_parameters = PhpArray::new();
        let ignores_extra_arguments = self.definition.ignores_extra_arguments();
        for (offset, (key, value)) in parameters.iter().enumerate() {
            let name = match key {
                Key::Str(name) => Some(name.to_string_lossy()),
                Key::Int(_) => None,
            };
            let name = name.as_deref();
            if name == Some("--") {
                return Ok(());
            }
            let is_separator =
                name.is_none() && value.as_string().is_some_and(|s| s.as_bytes() == b"--");
            if let Some(long) = name.and_then(|n| n.strip_prefix("--")) {
                self.array_add_long_option(long, value.clone())?;
            } else if let Some(short) = name.and_then(|n| n.strip_prefix('-')) {
                if !self.definition.has_shortcut(short) {
                    return Err(ConsoleError::InvalidOption(format!(
                        "The \"-{short}\" option does not exist."
                    )));
                }
                let long = self
                    .definition
                    .get_option_for_shortcut(short)?
                    .get_name()
                    .to_owned();
                self.array_add_long_option(&long, value.clone())?;
            } else if ignores_extra_arguments
                && (is_separator || self.find_argument(name).is_none())
            {
                // the remaining parameters are for something else: a
                // sub-command, or the arguments after a "--"
                self.unparsed_parameters = parameters
                    .iter()
                    .skip(offset)
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                return Ok(());
            } else if !is_separator {
                // a positional "--" is the argv separator, it binds to nothing
                self.array_add_argument(key, name, value.clone())?;
            }
        }
        Ok(())
    }

    /// `ArrayInput::addArgument()`.
    fn array_add_argument(&mut self, key: &Key, name: Option<&str>, value: Value) -> Result<()> {
        let Some(argument) = self.find_argument(name) else {
            let exists =
                matches!(key, Key::Int(position) if self.definition.has_argument_at(*position));
            if !exists {
                return Err(ConsoleError::InvalidArgument(format!(
                    "The \"{}\" argument does not exist.",
                    key_text(key)
                )));
            }
            // no free slot left: the value is ignored, as it was when
            // positional values did not bind
            return Ok(());
        };
        let argument_name = argument.get_name().to_owned();
        if name.is_none() && argument.is_array() {
            append(&mut self.arguments, &argument_name, value);
        } else {
            self.arguments.insert(argument_name, value);
        }
        Ok(())
    }

    /// `ArrayInput::findArgument()`: the argument a parameter binds to, by
    /// name, or the first free slot for a positional one.
    fn find_argument(&self, name: Option<&str>) -> Option<&InputArgument> {
        self.definition.get_arguments().iter().find(|a| match name {
            Some(name) => a.get_name() == name,
            None => a.is_array() || !self.arguments.contains_key(&Key::from(a.get_name())),
        })
    }

    fn array_add_long_option(&mut self, name: &str, value: Value) -> Result<()> {
        if !self.definition.has_option(name) {
            if !self.definition.has_negation(name) {
                return Err(ConsoleError::InvalidOption(format!(
                    "The \"--{name}\" option does not exist."
                )));
            }
            let option_name = self.definition.negation_to_name(name)?;
            self.options.insert(option_name, Value::Bool(false));
            return Ok(());
        }
        let option = self.definition.get_option(name)?;
        let mut value = value;
        if value.is_null() {
            if option.is_value_required() {
                return Err(ConsoleError::InvalidOption(format!(
                    "The \"--{name}\" option requires a value."
                )));
            }
            if !option.is_value_optional() {
                value = Value::Bool(true);
            }
        }
        self.options.insert(name, value);
        Ok(())
    }

    // ArgvInput::parse()

    fn parse_token(
        &mut self,
        token: &str,
        parse_options: bool,
        parsed: &mut VecDeque<String>,
    ) -> Result<bool> {
        if parse_options && token.is_empty() {
            self.parse_argument(token)?;
        } else if parse_options && token == "--" {
            return Ok(false);
        } else if parse_options && token.starts_with("--") {
            self.parse_long_option(token, parsed)?;
        } else if parse_options && token.starts_with('-') && token != "-" {
            self.parse_short_option(token, parsed)?;
        } else {
            self.parse_argument(token)?;
        }
        Ok(parse_options)
    }

    fn parse_short_option(&mut self, token: &str, parsed: &mut VecDeque<String>) -> Result<()> {
        let name = &token.as_bytes()[1..];
        if name.len() > 1 {
            let first = std::str::from_utf8(&name[..1]).ok();
            let accepts = match first {
                Some(f) if self.definition.has_shortcut(f) => {
                    self.definition.get_option_for_shortcut(f)?.accept_value()
                }
                _ => false,
            };
            if let (true, Some(f)) = (accepts, first) {
                // an option with a value (with no space)
                self.add_short_option(f, Some(PhpString::from(&name[1..])), parsed)
            } else {
                self.parse_short_option_set(name, parsed)
            }
        } else {
            self.add_short_option(&String::from_utf8_lossy(name), None, parsed)
        }
    }

    fn parse_short_option_set(&mut self, name: &[u8], parsed: &mut VecDeque<String>) -> Result<()> {
        let len = name.len();
        for i in 0..len {
            let shortcut = std::str::from_utf8(&name[i..=i])
                .ok()
                .filter(|s| self.definition.has_shortcut(s));
            let Some(shortcut) = shortcut else {
                // mb_substr($name, $i, 1): the byte index used as a character index
                let text = String::from_utf8_lossy(name);
                let shown: String = text.chars().nth(i).map_or_default(String::from);
                return Err(ConsoleError::Runtime(format!(
                    "The \"-{shown}\" option does not exist."
                )));
            };
            let option = self.definition.get_option_for_shortcut(shortcut)?;
            let option_name = option.get_name().to_owned();
            if option.accept_value() {
                let value = if i == len - 1 {
                    None
                } else {
                    Some(PhpString::from(&name[i + 1..]))
                };
                self.add_long_option(&option_name, value, parsed)?;
                break;
            }
            self.add_long_option(&option_name, None, parsed)?;
        }
        Ok(())
    }

    fn parse_long_option(&mut self, token: &str, parsed: &mut VecDeque<String>) -> Result<()> {
        let name = &token[2..];
        if let Some(pos) = name.find('=') {
            let value = PhpString::from(&name[pos + 1..]);
            self.add_long_option(&name[..pos], Some(value), parsed)
        } else {
            self.add_long_option(name, None, parsed)
        }
    }

    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    fn parse_argument(&mut self, token: &str) -> Result<()> {
        let c = self.arguments.len() as i64;
        if self.definition.has_argument_at(c) {
            // if input is expecting another argument, add it
            let argument = self.definition.get_argument_at(c)?;
            let value = if argument.is_array() {
                Value::Array(PhpArray::list([Value::string(token)]))
            } else {
                Value::string(token)
            };
            let name = argument.get_name().to_owned();
            self.arguments.insert(name, value);
        } else if self.definition.has_argument_at(c - 1)
            && self.definition.get_argument_at(c - 1)?.is_array()
        {
            // if last argument isArray(), append token to last argument
            let name = self
                .definition
                .get_argument_at(c - 1)?
                .get_name()
                .to_owned();
            append(&mut self.arguments, &name, Value::string(token));
        } else {
            // unexpected argument
            let mut all: Vec<&str> = self
                .definition
                .get_arguments()
                .iter()
                .map(InputArgument::get_name)
                .collect();
            let mut command_name: Option<String> = None;
            if all.first() == Some(&"command") {
                command_name = self
                    .arguments
                    .get(&Key::from("command"))
                    .filter(|v| truthy(v))
                    .map(php_text);
                all.remove(0);
            }
            let message = if !all.is_empty() {
                match &command_name {
                    Some(command) => format!(
                        "Too many arguments to \"{command}\" command, expected arguments \"{}\".",
                        all.join("\" \"")
                    ),
                    None => format!(
                        "Too many arguments, expected arguments \"{}\".",
                        all.join("\" \"")
                    ),
                }
            } else if let Some(command) = &command_name {
                format!("No arguments expected for \"{command}\" command, got \"{token}\".")
            } else {
                format!("No arguments expected, got \"{token}\".")
            };
            return Err(ConsoleError::UnexpectedArgument(message));
        }
        Ok(())
    }

    fn add_short_option(
        &mut self,
        shortcut: &str,
        value: Option<PhpString>,
        parsed: &mut VecDeque<String>,
    ) -> Result<()> {
        if !self.definition.has_shortcut(shortcut) {
            return Err(ConsoleError::Runtime(format!(
                "The \"-{shortcut}\" option does not exist."
            )));
        }
        let name = self
            .definition
            .get_option_for_shortcut(shortcut)?
            .get_name()
            .to_owned();
        self.add_long_option(&name, value, parsed)
    }

    fn add_long_option(
        &mut self,
        name: &str,
        value: Option<PhpString>,
        parsed: &mut VecDeque<String>,
    ) -> Result<()> {
        if !self.definition.has_option(name) {
            if !self.definition.has_negation(name) {
                return Err(ConsoleError::Runtime(format!(
                    "The \"--{name}\" option does not exist."
                )));
            }
            let option_name = self.definition.negation_to_name(name)?;
            if value.is_some() {
                return Err(ConsoleError::Runtime(format!(
                    "The \"--{name}\" option does not accept a value."
                )));
            }
            self.options.insert(option_name, Value::Bool(false));
            return Ok(());
        }
        let option = self.definition.get_option(name)?.clone();
        if value.is_some() && !option.accept_value() {
            return Err(ConsoleError::Runtime(format!(
                "The \"--{name}\" option does not accept a value."
            )));
        }
        let mut value: Value = value.map_or(Value::Null, Value::String);
        if value.is_null() && option.accept_value() && !parsed.is_empty() {
            // if option accepts an optional or mandatory argument
            // let's see if there is one provided
            if let Some(next) = parsed.pop_front() {
                if (!next.is_empty() && !next.starts_with('-')) || next.is_empty() {
                    value = Value::string(next.as_str());
                } else {
                    parsed.push_front(next);
                }
            }
        }
        if value.is_null() {
            if option.is_value_required() {
                return Err(ConsoleError::Runtime(format!(
                    "The \"--{name}\" option requires a value."
                )));
            }
            if !option.is_array() && !option.is_value_optional() {
                value = Value::Bool(true);
            }
        }
        if option.is_array() {
            append(&mut self.options, name, value);
        } else {
            self.options.insert(name, value);
        }
        Ok(())
    }
}

/// `$array[$name][] = $value`.
fn append(array: &mut PhpArray, name: &str, value: Value) {
    let key = Key::from(name);
    let mut list = match array.get(&key) {
        Some(Value::Array(list)) => list.clone(),
        _ => PhpArray::new(),
    };
    let _ = list.push(value);
    array.insert(key, Value::Array(list));
}

/// `array_merge($a, $b)`: string keys are overwritten in place or appended,
/// integer keys renumbered.
pub(crate) fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for array in [a, b] {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let _ = out.push(value.clone());
                }
                Key::Str(_) => out.insert(key.clone(), value.clone()),
            }
        }
    }
    out
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `(string) $value` for what Console prints; arrays read `Array`.
pub(crate) fn php_text(value: &Value) -> String {
    match value {
        Value::Array(_) => "Array".to_owned(),
        other => other
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned()),
    }
}

/// PHP's truthiness.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::String(s) => !(s.is_empty() || s.as_bytes() == b"0"),
        Value::Array(a) => !a.is_empty(),
        Value::Object(_) | Value::Resource(_) => true,
    }
}

/// `$value == $string` (PHP 8): a numeric string against a number or
/// another numeric string compares numerically; a bool compares
/// truthiness; null equals `''`; otherwise strings compare as bytes.
#[expect(
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub(crate) fn loose_equals_str(value: &Value, string: &str) -> bool {
    use php2rs_compatibility_tools::value::numeric::{is_numeric, string_to_float};
    let s = string.as_bytes();
    match value {
        Value::Null => s.is_empty(),
        Value::Bool(b) => *b == truthy(&Value::string(string)),
        Value::Int(i) => {
            if is_numeric(s) {
                string_to_float(s) == *i as f64
            } else {
                i.to_string().as_bytes() == s
            }
        }
        Value::Float(f) => {
            if is_numeric(s) {
                string_to_float(s) == *f
            } else {
                php_text(value).as_bytes() == s
            }
        }
        Value::String(v) => {
            if is_numeric(v.as_bytes()) && is_numeric(s) {
                string_to_float(v.as_bytes()) == string_to_float(s)
            } else {
                v.as_bytes() == s
            }
        }
        Value::Resource(_) => php_value::compare::loose_equals(value, &Value::string(string)),
        Value::Array(_) | Value::Object(_) => false,
    }
}

/// `escapeshellarg()` on Linux: single quotes, with each `'` written `'\''`.
pub fn escapeshellarg(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}
