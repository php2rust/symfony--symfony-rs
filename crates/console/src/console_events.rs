//! Port of Symfony\Component\Console\ConsoleEvents.php: the names of the
//! events the console application dispatches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ConsoleEvents.php

/// `ConsoleEvents::COMMAND`: before a command runs
/// (`ConsoleCommandEvent`).
pub const COMMAND: &str = "console.command";

/// `ConsoleEvents::SIGNAL`: after a command was interrupted by a signal
/// (`ConsoleSignalEvent`).
pub const SIGNAL: &str = "console.signal";

/// `ConsoleEvents::TERMINATE`: after a command ran
/// (`ConsoleTerminateEvent`).
pub const TERMINATE: &str = "console.terminate";

/// `ConsoleEvents::ERROR`: an uncaught exception or error
/// (`ConsoleErrorEvent`).
pub const ERROR: &str = "console.error";

/// `ConsoleEvents::QUESTION_ANSWERED`: a question was answered
/// (`QuestionAnsweredEvent`).
pub const QUESTION_ANSWERED: &str = "console.question_answered";

/// `ConsoleEvents::ALIASES`: the event classes and the names they alias,
/// in upstream's order; `RegisterListenersPass` consumes them.
pub const ALIASES: [(&str, &str); 5] = [
    (
        "Symfony\\Component\\Console\\Event\\ConsoleCommandEvent",
        COMMAND,
    ),
    (
        "Symfony\\Component\\Console\\Event\\ConsoleErrorEvent",
        ERROR,
    ),
    (
        "Symfony\\Component\\Console\\Event\\ConsoleSignalEvent",
        SIGNAL,
    ),
    (
        "Symfony\\Component\\Console\\Event\\ConsoleTerminateEvent",
        TERMINATE,
    ),
    (
        "Symfony\\Component\\Console\\Event\\QuestionAnsweredEvent",
        QUESTION_ANSWERED,
    ),
];
