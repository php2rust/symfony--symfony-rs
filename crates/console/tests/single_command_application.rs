//! Port of Symfony\Component\Console\Tests\Command\SingleCommandApplicationTest.php.
//!
//! The anonymous subclass is a [`CommandHandler`] that
//! [`SingleCommandApplication::command`] wraps.
//!
//! Upstream: symfony/console Tests/Command/SingleCommandApplicationTest.php

use php_value::PhpArray;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::single_command_application::SingleCommandApplication;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// `new class extends SingleCommandApplication { ... }`.
struct Subclass;

impl CommandHandler for Subclass {
    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        Ok(0)
    }
}

#[test]
fn testRun() {
    let mut command = SingleCommandApplication::command(Subclass).expect("command");

    command
        .handler_mut::<SingleCommandApplication>()
        .expect("a SingleCommandApplication")
        .set_auto_exit(false);
    assert_eq!(
        0,
        CommandTester::new(command)
            .execute(PhpArray::new(), ExecuteOptions::default())
            .expect("execute")
    );
}
