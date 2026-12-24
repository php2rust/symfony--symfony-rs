//! `Tests/Fixtures/dump_server.php` in Rust: a `DumpServer` that dumps the
//! first payload's data (as a string), context and client id with a
//! `CliDumper` (light arrays, string lengths, no colours), then stops.
//!
//! Upstream: none

use std::ops::ControlFlow;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::VarCloner;
use php2rs_rustfony_var_dumper::dumper::abstract_dumper::DataDumperInterface as _;
use php2rs_rustfony_var_dumper::dumper::cli_dumper::CliDumper;
use php2rs_rustfony_var_dumper::server::dump_server::DumpServer;

/// Starts the fixture server on a free local port; `send` is called with
/// its host once it listens (upstream's `READY`), and what the server
/// dumped is returned.
pub fn dump_through_server(send: impl FnOnce(&str)) -> String {
    let mut server = DumpServer::new("127.0.0.1:0", None);
    server.start().unwrap();
    let host = format!("tcp://{}", server.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let mut cloner = VarCloner::default();
        cloner.set_max_items(-1);
        let mut dumper = CliDumper::new(
            None,
            None,
            CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_STRING_LENGTH,
        );
        dumper.set_colors(false);
        server
            .listen(|data, context, client_id| {
                let mut out = Vec::new();
                for var in [
                    Value::String(data.to_php_string()),
                    Value::Array(context),
                    Value::Int(client_id),
                ] {
                    let data = cloner.clone_var_filtered(&var, 0).with_ref_handles(false);
                    let dump = dumper.dump(&data, true).unwrap().unwrap_or_default();
                    out.extend_from_slice(dump.as_bytes());
                }
                tx.send(String::from_utf8_lossy(&out).into_owned()).unwrap();
                ControlFlow::Break(())
            })
            .unwrap();
    });
    send(&host);
    let dumped = rx.recv_timeout(Duration::from_secs(9)).unwrap();
    handle.join().unwrap();
    dumped
}
