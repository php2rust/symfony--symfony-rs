//! Port of Symfony\Component\Console\Tester\CommandTester.php and the
//! parts of Tester/TesterTrait.php it uses with `execute()`.
//!
//! The output is a `StreamOutput` over memory (`php://memory`); the
//! inputs `setInputs()` gives are a `php://memory` stream the input reads
//! questions' answers from. With `capture_stderr_separately`, the output
//! is a `ConsoleOutput` whose standard and error streams are both in
//! memory. `run()` gives an [`ExecutionResult`] over a [`TestOutput`].
//! Not ported: the PHPUnit constraints.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/CommandTester.php Tester/TesterTrait.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, stream};

use crate::application::SharedCommand;
use crate::command::command::{Code, Command};
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::input::input::Input;
use crate::input::input_stream::InputStream;
use crate::output::console_output::ConsoleOutput;
use crate::output::output::{OutputInterface, StreamOutput, VERBOSITY_NORMAL};
use crate::output::test_output::{MemoryStream, TestOutput};
use crate::tester::execution_result::{ExecutionResult, Normalizer};
use crate::tester::normalized;

/// `run()`'s options.
#[derive(Clone, Default)]
pub struct RunOptions {
    /// `$interactiveInputs`.
    pub interactive_inputs: Vec<String>,
    /// `$interactive`.
    pub interactive: Option<bool>,
    /// `$decorated`.
    pub decorated: Option<bool>,
    /// `$verbosity`.
    pub verbosity: Option<i64>,
    /// `$normalizers`.
    pub normalizers: Vec<Normalizer>,
}

/// `execute()`'s options.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExecuteOptions {
    /// `interactive`.
    pub interactive: Option<bool>,
    /// `decorated`.
    pub decorated: Option<bool>,
    /// `verbosity`.
    pub verbosity: Option<i64>,
}

/// `CommandTester`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the options of TesterTrait, one property each"
)]
pub struct CommandTester {
    command: SharedCommand,
    interactive: Option<bool>,
    decorated: bool,
    verbosity: i64,
    output: Option<StreamOutput<Vec<u8>>>,
    /// The standard and error streams of a `capture_stderr_separately`
    /// run.
    captured: Option<(MemoryStream, MemoryStream)>,
    capture_stderr_separately: bool,
    input: Option<Input>,
    status_code: Option<i64>,
    inputs: Vec<String>,
}

impl CommandTester {
    /// `new CommandTester($command)`.
    pub fn new(command: impl Into<SharedCommand>) -> Self {
        Self {
            command: command.into(),
            interactive: None,
            decorated: false,
            verbosity: VERBOSITY_NORMAL,
            output: None,
            captured: None,
            capture_stderr_separately: false,
            input: None,
            status_code: None,
            inputs: Vec::new(),
        }
    }

    /// `new CommandTester($callable)`: `new Command(null, $callable)`.
    pub fn from_code(code: Code) -> Result<Self> {
        Ok(Self::new(Command::new(None, Some(code))?))
    }

    pub fn command(&self) -> &SharedCommand {
        &self.command
    }

    /// `setInteractive($interactive)`.
    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = Some(interactive);
    }

    /// `setInputs($inputs)`: the answers to the command's questions, in
    /// order.
    pub fn set_inputs<S: Into<String>>(
        &mut self,
        inputs: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.inputs = inputs.into_iter().map(Into::into).collect();
        self
    }

    /// `createStream($inputs)`: each input followed by `PHP_EOL`, unless
    /// it ends with `"\x4"`.
    pub(crate) fn create_stream(inputs: &[String]) -> Result<InputStream> {
        let error = |e: php2rs_compatibility_tools::value::dateparse::Unsupported| {
            ConsoleError::Runtime(e.to_string())
        };
        let stream = stream::fopen(b"php://memory", b"r+")
            .map_err(error)?
            .ok_or_else(|| ConsoleError::Runtime("fopen(php://memory) failed".to_owned()))?;
        let stream = InputStream::Resource(stream);

        for input in inputs {
            stream.fwrite(input.as_bytes())?;

            if !input.ends_with('\x04') {
                stream.fwrite(b"\n")?;
            }
        }

        stream.rewind()?;

        Ok(stream)
    }

    /// The `capture_stderr_separately` option of the next `execute()`
    /// calls (kept apart from [`ExecuteOptions`], whose fields callers
    /// name one by one).
    pub fn set_capture_stderr_separately(&mut self, capture: bool) {
        self.capture_stderr_separately = capture;
    }

    /// `setDecorated($decorated)`.
    pub fn set_decorated(&mut self, decorated: bool) {
        self.decorated = decorated;
    }

    /// `setVerbosity($level)`.
    pub fn set_verbosity(&mut self, level: i64) {
        self.verbosity = level;
    }

    /// `run($input, $interactiveInputs, $interactive, $decorated,
    /// $verbosity, $normalizers)`: runs the command with the result-based
    /// testing API.
    ///
    /// # Errors
    ///
    /// What the command's run throws.
    pub fn run(&self, input: PhpArray, options: RunOptions) -> Result<ExecutionResult> {
        let mut input = self.create_input_with(
            input,
            &options.interactive_inputs,
            options.interactive.or(self.interactive),
        )?;
        let mut test_output = TestOutput::new(
            options.decorated.unwrap_or(self.decorated),
            options.verbosity.unwrap_or(self.verbosity),
            None,
        );
        let status_code = self.command.lock().run(&mut input, &mut test_output)?;

        Ok(ExecutionResult::new(
            input.to_php_string(),
            status_code,
            test_output,
            options.normalizers,
        ))
    }

    /// `execute($input, $options)`.
    pub fn execute(&mut self, input: PhpArray, options: ExecuteOptions) -> Result<i64> {
        let mut input = self.create_input(input, options.interactive.or(self.interactive))?;

        if self.capture_stderr_separately {
            // initOutput(): a ConsoleOutput whose stream and error output
            // are php://memory streams.
            let (stdout, stderr) = (MemoryStream::default(), MemoryStream::default());
            let mut output = ConsoleOutput::with_streams(
                (Box::new(stdout.clone()), false),
                (Box::new(stderr.clone()), false),
                options.verbosity.unwrap_or(VERBOSITY_NORMAL),
                options.decorated,
                None,
            );
            let result = self.command.lock().run(&mut input, &mut output);
            self.output = None;
            self.captured = Some((stdout, stderr));
            self.input = Some(input);
            let status = result?;
            self.status_code = Some(status);
            return Ok(status);
        }

        // initOutput(): a StreamOutput over php://memory, then
        // setDecorated() and setVerbosity() when given.
        let mut output = StreamOutput::new(
            Vec::new(),
            false,
            VERBOSITY_NORMAL,
            None,
            Some(OutputFormatter::default()),
        );
        output.set_decorated(options.decorated.unwrap_or(self.decorated));
        if let Some(verbosity) = options.verbosity {
            output.set_verbosity(verbosity);
        }

        let result = self.command.lock().run(&mut input, &mut output);
        self.output = Some(output);
        self.captured = None;
        self.input = Some(input);
        let status = result?;
        self.status_code = Some(status);
        Ok(status)
    }

    /// `createInput($input, $this->inputs, $interactive)`.
    fn create_input(&self, parameters: PhpArray, interactive: Option<bool>) -> Result<Input> {
        self.create_input_with(parameters, &self.inputs, interactive)
    }

    /// `createInput($input, $interactiveInputs, $interactive)`.
    fn create_input_with(
        &self,
        mut parameters: PhpArray,
        interactive_inputs: &[String],
        interactive: Option<bool>,
    ) -> Result<Input> {
        let (name, app_has_command) = {
            let command = self.command.lock();
            let app_has_command = match command.get_application() {
                Some(app) => app.with_definition(|d| Ok(d.has_argument("command")))?,
                None => false,
            };
            (command.get_name().map(str::to_owned), app_has_command)
        };
        // isset($input['command']): a null value counts as unset
        let has_command = parameters
            .get(&Key::from("command"))
            .is_some_and(|v| !v.is_null());
        if !has_command && app_has_command {
            let mut merged = PhpArray::new();
            merged.insert("command", name.map_or(Value::Null, Value::from));
            // array_merge(): string keys overwrite, integer keys renumber
            for (key, value) in parameters.iter() {
                match key {
                    Key::Int(_) => {
                        let _ = merged.push(value.clone());
                    }
                    Key::Str(_) => merged.insert(key.clone(), value.clone()),
                }
            }
            parameters = merged;
        }

        let mut input = Input::array(parameters, None)?;
        // Use an in-memory input stream even if no inputs are set so that QuestionHelper::ask() does not rely on the blocking STDIN.
        input.set_stream(Self::create_stream(interactive_inputs)?);
        if let Some(interactive) = interactive {
            input.set_interactive(interactive);
        }
        Ok(input)
    }

    /// `getDisplay($normalize)`: with `$normalize`, each `PHP_EOL` as
    /// `"\n"`.
    pub fn get_display(&mut self, normalize: bool) -> Result<String> {
        if let Some((stdout, _)) = &self.captured {
            let display = String::from_utf8_lossy(&stdout.contents()).into_owned();
            return Ok(normalized(display, normalize));
        }
        let output = self.output.as_mut().ok_or_else(|| ConsoleError::Other {
            class: "RuntimeException".to_owned(),
            message:
                "Output not initialized, did you execute the command before requesting the display?"
                    .to_owned(),
        })?;
        let display = String::from_utf8_lossy(output.get_stream()).into_owned();
        Ok(normalized(display, normalize))
    }

    /// `getErrorOutput($normalize)`: what the command wrote to the error
    /// output, when the run captured it separately.
    pub fn get_error_output(&self, normalize: bool) -> Result<String> {
        let (_, stderr) = self.captured.as_ref().ok_or_else(|| ConsoleError::Other {
            class: "LogicException".to_owned(),
            message: "The error output is not available when the tester is run without \"capture_stderr_separately\" option set.".to_owned(),
        })?;
        let display = String::from_utf8_lossy(&stderr.contents()).into_owned();
        Ok(normalized(display, normalize))
    }

    /// `getInput()`.
    pub fn get_input(&self) -> Option<&Input> {
        self.input.as_ref()
    }

    /// `getOutput()`.
    pub fn get_output(&mut self) -> Option<&mut StreamOutput<Vec<u8>>> {
        self.output.as_mut()
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> Result<i64> {
        self.status_code.ok_or_else(|| ConsoleError::Other {
            class: "RuntimeException".to_owned(),
            message: "Status code not initialized, did you execute the command before requesting the status code?".to_owned(),
        })
    }
}
