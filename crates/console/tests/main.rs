//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod ansi_color_mode;
mod application;
mod application_command_tree;
mod application_registry;
mod application_run;
mod application_signals;
mod application_tester;
mod argument_resolver;
mod backed_enum_value_resolver;
mod bash_completion_output;
mod builtin_type_value_resolver;
mod builtins;
#[cfg(feature = "var-dumper")]
mod cli_descriptor_test;
mod color;
mod combined_output;
mod command;
mod command_chain;
mod command_failed;
mod command_invocation;
mod command_is_invalid;
mod command_is_successful;
mod command_tester;
mod complete_command;
mod completion_input;
mod completion_output;
mod completion_suggestions;
mod console_logger;
mod console_output;
mod console_section_output;
mod cursor;
mod date_time_value_resolver;
mod default_value_resolver;
mod descriptor;
mod descriptor_helper;
mod doc_block_type_resolver;
mod dumper;
mod error_listener;
mod event_output;
mod factory_command_loader;
mod file_input_helper;
mod file_question;
mod fish_completion_output;
mod formatter;
mod github_action_reporter;
mod gitlab_ci_reporter;
mod help_command;
mod helper;
mod helper_set;
#[cfg(feature = "var-dumper")]
mod html_descriptor_test;
mod input_argument_option;
mod input_argv;
mod input_array;
mod input_aware_helper;
mod input_definition;
mod input_file;
mod input_file_type;
mod input_file_value_resolver;
mod invokable_command;
mod invokable_command_input;
mod invokable_fixtures;
mod iterm2_protocol;
mod kitty_graphics_protocol;
mod list_command;
mod map_input_value_resolver;
mod null_output_formatter;
mod output;
mod output_wrapper;
mod process_helper;
mod progress_bar;
mod progress_indicator;
mod question;
mod question_helper;
mod recorded_cdata;
mod resolver_support;
#[cfg(feature = "var-dumper")]
mod server_dump_command_test;
mod service_value_resolver;
mod shared_command;
mod signal_map;
mod signal_registry;
mod single_command_application;
mod string_input;
mod strip_tags;
mod symfony_question_helper;
mod symfony_style;
mod system_signals;
mod table;
mod table_vectors;
mod terminal;
mod tester_constraint;
mod traceable_argument_resolver;
mod traceable_command;
mod traceable_value_resolver;
mod tree_helper;
mod tree_node;
mod tree_style;
mod variadic_value_resolver;
mod zsh_completion_output;
