//! Port of the contracts' `Test/Fixtures/web/index.php`: the router of the
//! test server. Each route answers as the PHP script does; the routes
//! that warn in PHP (`/301` without an `Authorization` header) write
//! PHP's warning text, with [`FILE`] as the script's path.
//!
//! `$_POST` from a JSON body: PHP sets `$_POST = json_decode(...)` and then
//! adds a key, so a body that decodes to a string or a number stops the
//! script with an error; here it counts as no body (`null`).
//!
//! Upstream: symfony/http-client-contracts Test/Fixtures/web/index.php

use std::io;
use std::thread::sleep;
use std::time::Duration;

use php2rs_compatibility_tools::value::json::{
    self, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use super::server::{Output, Request};

/// The script path in PHP's warnings.
pub const FILE: &str = "Test/Fixtures/web/index.php";

/// The `$_SERVER` entries the script copies first.
const VARS: [&str; 8] = [
    "SERVER_PROTOCOL",
    "SERVER_NAME",
    "REQUEST_URI",
    "REQUEST_METHOD",
    "PHP_AUTH_USER",
    "PHP_AUTH_PW",
    "REMOTE_ADDR",
    "REMOTE_PORT",
];

/// `json_encode($value, $flags)`, or `''` where PHP's `false` is echoed.
fn json_encode(value: &PhpArray, flags: i64) -> Vec<u8> {
    match json::encode(&Value::Array(value.clone()), flags, 512) {
        Ok(json::Encoded {
            json: Some(json), ..
        }) => json.into_bytes(),
        _ => Vec::new(),
    }
}

fn pretty(value: &PhpArray) -> Vec<u8> {
    json_encode(
        value,
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
    )
}

fn string(value: Option<&Value>) -> Option<Vec<u8>> {
    value
        .and_then(Value::to_php_string)
        .map(|s| s.as_bytes().to_vec())
}

fn warning(output: &mut Output<'_>, message: &str, line: u32) -> io::Result<()> {
    output.echo(
        format!(
            "<br />\n<b>Warning</b>:  {message} in <b>{FILE}</b> on line <b>{line}</b><br />\n"
        )
        .as_bytes(),
    )
}

/// `header()`, with PHP's warning once output has started at line
/// `output_line`.
fn header(
    output: &mut Output<'_>,
    line: &[u8],
    replace: bool,
    code: i64,
    at: (u32, u32),
) -> io::Result<()> {
    if output.headers_sent() {
        let (header_line, output_line) = at;
        return warning(
            output,
            &format!(
                "Cannot modify header information - headers already sent by (output started at {FILE}:{output_line})"
            ),
            header_line,
        );
    }
    output.header(line, replace, code);
    Ok(())
}

fn path(target: &[u8]) -> Vec<u8> {
    php2rs_compatibility_tools::value::url::parse_url(target)
        .and_then(|url| url.path)
        .unwrap_or_default()
}

/// The script.
///
/// # Errors
///
/// When the client is gone.
#[expect(
    clippy::too_many_lines,
    reason = "one PHP script: its switch is kept whole to follow upstream"
)]
pub fn index(request: &Request, output: &mut Output<'_>) -> io::Result<()> {
    let mut vars = PhpArray::new();

    let mut post = request.post().clone();
    if post.is_empty() {
        post = match json::decode_assoc(request.input(), 512, false) {
            Ok(Value::Array(decoded)) => decoded,
            _ => PhpArray::new(),
        };
        let content_type = string(request.server().get(&Key::from("HTTP_CONTENT_TYPE")))
            .unwrap_or_else(|| b"?".to_vec());
        post.insert("content-type", Value::String(content_type.into()));
    }

    for k in VARS {
        if let Some(v) = request.server().get(&Key::from(k)) {
            vars.insert(k, v.clone());
        }
    }

    for (k, v) in request.server().iter() {
        if let Key::Str(name) = k
            && name.as_bytes().starts_with(b"HTTP_")
        {
            vars.insert(k.clone(), v.clone());
        }
    }

    let json = pretty(&vars);
    let var = |name: &str| string(vars.get(&Key::from(name)));
    let uri = var("REQUEST_URI").unwrap_or_default();
    // Output that started before a header() call, for its warning.
    let mut output_line = 0;

    match path(&uri).as_slice() {
        b"/head" => {
            let mut line = b"X-Request-Vars: ".to_vec();
            line.extend(json_encode(
                &vars,
                JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
            ));
            output.header(&line, true, 0);
            output.header(
                format!("Content-Length: {}", json.len()).as_bytes(),
                true,
                0,
            );
        }

        b"/" | b"/?a=a&b=b" | b"http://127.0.0.1:8057/" | b"http://localhost:8057/" => {
            output.ob_gzhandler();
        }

        b"/103" => {
            output.header(b"HTTP/1.1 103 Early Hints", true, 0);
            output.header(b"Link: </style.css>; rel=preload; as=style", false, 0);
            output.header(b"Link: </script.js>; rel=preload; as=script", false, 0);
            output.flush()?;
            sleep(Duration::from_micros(1000));
            output.echo(b"HTTP/1.1 200 OK\r\n")?;
            output.echo(b"Date: Fri, 26 May 2017 10:02:11 GMT\r\n")?;
            output.echo(b"Content-Length: 13\r\n")?;
            output.echo(b"\r\n")?;
            return output.echo(b"Here the body");
        }

        b"/404" => output.header(b"Content-Type: application/json", true, 404),

        b"/404-gzipped" => {
            output.header(b"Content-Type: text/plain", true, 404);
            output.ob_gzhandler();
            output.flush()?;
            sleep(Duration::from_millis(300));
            return output.echo(b"some text");
        }

        b"/301" => match var("HTTP_AUTHORIZATION") {
            Some(authorization) if authorization == b"Basic Zm9vOmJhcg==" => {
                output.header(b"Location: http://127.0.0.1:8057/302", true, 301);
            }
            Some(_) => {}
            None => {
                warning(output, "Undefined array key \"HTTP_AUTHORIZATION\"", 83)?;
                output_line = 83;
            }
        },

        b"/301/bad-tld" => output.header(b"Location: http://foo.example.", true, 301),

        b"/301/invalid" => output.header(b"Location: //?foo=bar", true, 301),

        b"/301/proxy" | b"http://localhost:8057/301/proxy" | b"http://127.0.0.1:8057/301/proxy" => {
            output.header(b"Location: http://localhost:8057/", true, 301);
        }

        b"/302" => {
            if var("HTTP_AUTHORIZATION").is_none() {
                let location = string(request.get().get(&Key::from("location")))
                    .unwrap_or_else(|| b"http://localhost:8057/".to_vec());
                output.header(&[b"Location: ", location.as_slice()].concat(), true, 302);
            }
        }

        b"/302/relative" => output.header(b"Location: ..", true, 302),

        b"/304" => {
            output.header(b"Content-Length: 10", true, 304);
            return output.echo(b"12345");
        }

        b"/304/etag" => {
            if request
                .server()
                .get(&Key::from("HTTP_IF_NONE_MATCH"))
                .is_some()
            {
                output.header(b"ETag: \"abc123\"", true, 304);
                return Ok(());
            }
            output.header(b"ETag: \"abc123\"", true, 0);
        }

        b"/307" => output.header(b"Location: http://localhost:8057/post", true, 307),

        b"/length-broken" => output.header(b"Content-Length: 1000", true, 0),

        b"/post" => {
            let mut method = PhpArray::new();
            method.insert(
                "REQUEST_METHOD",
                vars.get(&Key::from("REQUEST_METHOD"))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            post.union(&method);
            let posted = pretty(&post);
            output.header(b"Content-Type: application/json", true, 0);
            output.header(
                format!("Content-Length: {}", posted.len()).as_bytes(),
                true,
                0,
            );
            return output.echo(&posted);
        }

        b"/timeout-header" => sleep(Duration::from_millis(300)),

        b"/timeout-body" => {
            output.echo(b"<1>")?;
            output.flush()?;
            sleep(Duration::from_millis(500));
            return output.echo(b"<2>");
        }

        b"/timeout-long" => {
            sleep(Duration::from_secs(1));
            return endless(output);
        }

        b"/chunked" => {
            output.header(b"Transfer-Encoding: chunked", true, 0);
            return output.echo(b"8\r\nSymfony \r\n5\r\nis aw\r\n6\r\nesome!\r\n0\r\n\r\n");
        }

        b"/chunked-broken" => {
            output.header(b"Transfer-Encoding: chunked", true, 0);
            return output.echo(b"8\r\nSymfony \r\n5\r\nis aw\r\n6\r\ne");
        }

        b"/gzip-broken" => {
            output.header(b"Content-Encoding: gzip", true, 0);
            return output.echo(&[b'-'; 1000]);
        }

        b"/max-duration" => return endless(output),

        b"/json" => {
            output.header(b"Content-Type: application/json", true, 0);
            let document = |id: &str| {
                let mut d = PhpArray::new();
                d.insert("id", Value::from(id));
                Value::Array(d)
            };
            let mut body = PhpArray::new();
            body.insert(
                "documents",
                Value::Array(PhpArray::list([
                    document("/json/1"),
                    document("/json/2"),
                    document("/json/3"),
                ])),
            );
            return output.echo(&json_encode(&body, 0));
        }

        b"/json/1" | b"/json/2" | b"/json/3" => {
            output.header(b"Content-Type: application/json", true, 0);
            let mut body = PhpArray::new();
            body.insert("title", Value::String(PhpString::from(uri.as_slice())));
            return output.echo(&json_encode(&body, 0));
        }

        b"/custom" => {
            if let Some(status) = request.get().get(&Key::from("status")) {
                output.http_response_code(php2rs_compatibility_tools::value::numeric::int_cast(
                    status,
                ));
            }
            if let Some(Value::Array(headers)) = request.get().get(&Key::from("headers")) {
                for header in headers.values() {
                    if let Some(line) = string(Some(header)) {
                        output.header(&line, true, 0);
                    }
                }
            }
        }

        _ => return Ok(()),
    }

    header(
        output,
        b"Content-Type: application/json",
        true,
        0,
        (223, output_line),
    )?;

    output.echo(&json)
}

/// `while (true) { echo '<1>'; @ob_flush(); flush(); usleep(500); }`
/// with `ignore_user_abort(false)`: ends when the client is gone.
fn endless(output: &mut Output<'_>) -> io::Result<()> {
    while !output.stopping() {
        output.echo(b"<1>")?;
        output.flush()?;
        sleep(Duration::from_micros(500));
    }
    Ok(())
}
