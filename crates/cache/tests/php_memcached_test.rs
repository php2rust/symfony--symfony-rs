//! Not upstream's: the `\Memcached` client (`php_memcached`) and
//! `MemcachedAdapter::createConnection()` against what PHP 8.4.27 with
//! php-memcached 3.4.0 over libmemcached 1.1.4 did
//! (`tests/data/memcached.json`, `scripts/record.sh cache-memcached`): the
//! constants, the options of a new client and of each connection, the
//! server lists, the errors, the result codes and messages, the flags and
//! bytes stored for strings, and the server each key goes to.
//!
//! The socket buffer sizes libmemcached reads from a live connection are
//! compared only when the options set them. The tests that need a server
//! skip without one at `MEMCACHED_HOST`.
//!
//! Upstream: none

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::marshaller::PhpException;
use php2rs_rustfony_cache::memcached_adapter;
use php2rs_rustfony_cache::php_memcached::{
    self as memcached, Deleted, Memcached, OPT_BINARY_PROTOCOL, RES_DATA_EXISTS, RES_NOTFOUND,
    RES_NOTSTORED,
};
use rstest::rstest;

use crate::memcached_adapter_test::memcached_host;

fn data() -> serde_json::Value {
    serde_json::from_str(include_str!("data/memcached.json")).unwrap()
}

/// `json_decode($json, true)`.
fn php(json: &serde_json::Value) -> Value {
    match json {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        serde_json::Value::String(s) => Value::from(s.as_str()),
        serde_json::Value::Array(list) => Value::Array(PhpArray::list(list.iter().map(php))),
        serde_json::Value::Object(map) => {
            let mut array = PhpArray::new();
            for (key, value) in map {
                match key.parse::<i64>() {
                    Ok(i) if i.to_string() == *key => array.insert(i, php(value)),
                    _ => array.insert(key.as_str(), php(value)),
                }
            }
            Value::Array(array)
        }
    }
}

/// The options of a case: `[key, value]` pairs, in their order.
fn options_of(json: &serde_json::Value) -> PhpArray {
    let mut options = PhpArray::new();
    for pair in json.as_array().unwrap() {
        let value = php(&pair[1]);
        match &pair[0] {
            serde_json::Value::Number(n) => options.insert(n.as_i64().unwrap(), value),
            key => options.insert(key.as_str().unwrap(), value),
        }
    }
    options
}

fn hex(text: &serde_json::Value) -> Vec<u8> {
    let text = text.as_str().unwrap().as_bytes();
    text.chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn server_available() -> bool {
    let client = memcached_adapter::create_connection(
        &Value::from(format!("memcached://{}", memcached_host())),
        &PhpArray::new(),
    )
    .unwrap();
    client.get(b"foo");
    let code = client.get_result_code();
    code == memcached::RES_SUCCESS || code == memcached::RES_NOTFOUND
}

#[test]
fn constants_are_the_extensions() {
    let data = data();
    let constants = data["constants"].as_object().unwrap();
    for (name, value) in constants {
        if let Some(int) = value.as_i64() {
            assert_eq!(Some(int), memcached::constant(name), "{name}");
        } else {
            let flag = memcached::FLAGS.iter().find(|(n, _)| n == name);
            assert_eq!(
                Some(value.as_bool().unwrap()),
                flag.map(|&(_, b)| b),
                "{name}"
            );
        }
    }
    assert_eq!(
        constants.len(),
        memcached::CONSTANTS.len() + memcached::FLAGS.len()
    );
    assert_eq!(data["memcached"], memcached::VERSION);
}

/// `getOption()` of each `OPT_*` constant against the recorded ones.
fn assert_options(
    client: &Memcached,
    expected: &serde_json::Value,
    socket_sizes_set: bool,
    case: &str,
) {
    for (name, value) in expected.as_object().unwrap() {
        if !socket_sizes_set && (name == "OPT_SOCKET_SEND_SIZE" || name == "OPT_SOCKET_RECV_SIZE") {
            continue;
        }
        let option = memcached::constant(name).unwrap();
        assert_eq!(php(value), client.get_option(option), "{case}: {name}");
    }
}

#[test]
fn options_of_a_new_client() {
    assert_options(
        &Memcached::new(None),
        &data()["defaults"],
        true,
        "new Memcached()",
    );
}

#[test]
fn connections_of_create_connection() {
    let data = data();
    for connection in data["connections"].as_array().unwrap() {
        let case = connection.to_string();
        let options = options_of(&connection["options"]);
        let client =
            memcached_adapter::create_connection(&php(&connection["servers"]), &options).unwrap();
        let socket_sizes_set = case.contains("socket_");
        assert_options(&client, &connection["get_options"], socket_sizes_set, &case);
        let list: Vec<Value> = client
            .get_server_list()
            .into_iter()
            .map(|server| {
                let mut entry = PhpArray::new();
                entry.insert(
                    "host",
                    Value::from(String::from_utf8_lossy(&server.host).as_ref()),
                );
                entry.insert("port", Value::Int(server.port));
                entry.insert("type", Value::from(server.kind()));
                Value::Array(entry)
            })
            .collect();
        assert_eq!(
            php(&connection["server_list"]),
            Value::Array(PhpArray::list(list)),
            "{case}"
        );
    }
}

#[test]
fn errors_of_create_connection() {
    let data = data();
    for case in data["errors"].as_array().unwrap() {
        let result = memcached_adapter::create_connection(
            &php(&case["servers"]),
            &options_of(&case["options"]),
        );
        let expected = &case["error"];
        if expected.is_null() {
            assert!(result.is_ok(), "{case}");
            continue;
        }
        let error = result.unwrap_err();
        let (class, message) =
            if let Some(e) = php2rs_rustfony_cache::exception::Exception::of(&*error) {
                (e.class().to_owned(), e.message.clone())
            } else {
                let e = PhpException::of(&*error).unwrap();
                (e.class.to_owned(), e.message.clone())
            };
        assert_eq!(expected["class"], class.as_str(), "{case}");
        assert_eq!(expected["message"], message.as_str(), "{case}");
    }
}

#[test]
fn server_of_each_key() {
    let data = data();
    for case in data["server_by_key"].as_array().unwrap() {
        let client = memcached_adapter::create_connection(
            &php(&case["servers"]),
            &options_of(&case["options"]),
        )
        .unwrap();
        let keys = case["keys"].as_array().unwrap();
        let hosts = case["hosts"].as_array().unwrap();
        for (key, host) in keys.iter().zip(hosts) {
            let server = client.get_server_by_key(key.as_str().unwrap().as_bytes());
            let actual = server.map(|s| format!("{}:{}", String::from_utf8_lossy(&s.host), s.port));
            assert_eq!(
                host.as_str(),
                actual.as_deref(),
                "{} {key}",
                case["options"]
            );
        }
    }
}

#[test]
fn dead_server() {
    let data = data();
    let expected = &data["dead_server"];
    let client = memcached_adapter::create_connection(
        &Value::from("memcached://127.0.0.1:1"),
        &PhpArray::new(),
    )
    .unwrap();
    assert!(client.get(b"foo").is_none());
    assert_eq!(expected["code"], client.get_result_code());
    assert_eq!(expected["message"], client.get_result_message());
    assert!(client.get_multi(&[b"foo"]).is_none());
    assert_eq!(expected["get_multi"]["code"], client.get_result_code());
    assert_eq!(
        expected["get_multi"]["message"],
        client.get_result_message()
    );
}

#[test]
fn no_servers() {
    let data = data();
    let expected = &data["results"]["no_servers_get"];
    let client = Memcached::new(None);
    assert!(client.get(b"foo").is_none());
    assert_eq!(expected[0], client.get_result_code());
    assert_eq!(expected[1], client.get_result_message());
}

fn assert_result(client: &Memcached, expected: &serde_json::Value, from: usize, case: &str) {
    assert_eq!(expected[from], client.get_result_code(), "{case}");
    assert_eq!(expected[from + 1], client.get_result_message(), "{case}");
}

#[test]
fn result_codes_and_messages() {
    if !server_available() {
        return;
    }
    let data = data();
    let results = &data["results"];
    for binary in [true, false] {
        let name = if binary { "binary" } else { "text" };
        let mut options = PhpArray::new();
        options.insert("binary_protocol", Value::Bool(binary));
        let client = memcached_adapter::create_connection(
            &Value::from(format!("memcached://{}", memcached_host())),
            &options,
        )
        .unwrap();
        let case = |suffix: &str| format!("{name}_{suffix}");

        assert!(client.get(b"symfony-rs-missing").is_none());
        assert_result(&client, &results[case("get_miss")], 1, &case("get_miss"));
        assert_eq!(Some(Vec::new()), client.get_multi(&[b"symfony-rs-missing"]));
        assert_result(
            &client,
            &results[case("get_multi_miss")],
            1,
            &case("get_multi_miss"),
        );
        assert!(client.get(&[b'k'; 250]).is_none());
        assert_result(&client, &results[case("key_250")], 1, &case("key_250"));
        assert!(client.get(&[b'k'; 251]).is_none());
        assert_result(&client, &results[case("key_251")], 1, &case("key_251"));
        assert!(!client.set_multi(&[(&[b'k'; 251], Value::from("v"))], 0));
        assert_result(
            &client,
            &results[case("set_multi_key_251")],
            1,
            &case("set_multi_key_251"),
        );
        assert!(client.get(b"a b").is_none());
        assert_result(&client, &results[case("key_space")], 1, &case("key_space"));

        let key = format!("symfony-rs-d1-{name}-{}", std::process::id());
        let other = format!("symfony-rs-d2-{name}-{}", std::process::id());
        assert!(client.set_multi(&[(key.as_bytes(), Value::from("v"))], 0));
        assert_eq!(
            vec![
                (key.as_bytes().to_vec(), Deleted::Yes),
                (
                    other.as_bytes().to_vec(),
                    Deleted::Code(memcached::RES_NOTFOUND)
                ),
            ],
            client.delete_multi(&[key.as_bytes(), other.as_bytes()])
        );
        assert_result(
            &client,
            &results[case("delete_multi")],
            2,
            &case("delete_multi"),
        );

        // Bytes that do not compress (xorshift).
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let big: Vec<u8> = (0..1_100_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state.to_le_bytes()[3]
            })
            .collect();
        let big_key = format!("symfony-rs-big-{name}-{}", std::process::id());
        assert!(!client.set_multi(
            &[(
                big_key.as_bytes(),
                Value::from(php2rs_compatibility_tools::value::PhpString::from(big))
            )],
            0
        ));
        assert_result(
            &client,
            &results[case("set_multi_too_big")],
            1,
            &case("set_multi_too_big"),
        );
        assert!(client.get(big_key.as_bytes()).is_none());
        assert_result(
            &client,
            &results[case("get_after_too_big")],
            1,
            &case("get_after_too_big"),
        );
    }
}

/// The flags and bytes of a key, read with the text protocol.
fn raw_get(key: &str) -> (u32, Vec<u8>) {
    let mut stream = TcpStream::connect((memcached_host().as_str(), 11211)).unwrap();
    stream
        .write_all(format!("get {key}\r\n").as_bytes())
        .unwrap();
    let mut reader = BufReader::new(stream);
    let mut header = String::new();
    reader.read_line(&mut header).unwrap();
    let parts: Vec<&str> = header.trim_end().split(' ').collect();
    assert_eq!("VALUE", parts[0], "{header}");
    let flags = parts[2].parse().unwrap();
    let len: usize = parts[3].parse().unwrap();
    let mut data = vec![0; len + 2];
    reader.read_exact(&mut data).unwrap();
    data.truncate(len);
    (flags, data)
}

/// The result codes of `replace()` and `add()`, as PHP gave them with
/// libmemcached 1.1.4 and each protocol.
#[rstest]
#[case::text(false, RES_NOTSTORED, RES_NOTSTORED)]
#[case::binary(true, RES_NOTFOUND, RES_DATA_EXISTS)]
fn replaces_and_adds_as_the_extension(
    #[case] binary: bool,
    #[case] missing: i64,
    #[case] exists: i64,
) {
    if !server_available() {
        return;
    }
    let client = memcached_adapter::create_connection(
        &Value::from(format!("memcached://{}", memcached_host())),
        &PhpArray::new(),
    )
    .unwrap();
    client
        .set_option(OPT_BINARY_PROTOCOL, &Value::Bool(binary))
        .unwrap();
    let key = format!("symfony-rs-replaced-{binary}-{}", std::process::id()).into_bytes();

    assert!(!client.replace(&key, &Value::from("v"), 100));
    assert_eq!(missing, client.get_result_code());
    assert!(client.add(&key, &Value::from("a"), 100));
    assert!(client.replace(&key, &Value::from("v"), 100));
    assert_eq!(0, client.get_result_code());
    assert_eq!(Some(Value::from("v")), client.get(&key));
    assert!(!client.add(&key, &Value::from("z"), 100));
    assert_eq!(exists, client.get_result_code());
    client.delete(&key);
}

#[test]
fn stores_strings_as_the_extension() {
    if !server_available() {
        return;
    }
    let client = memcached_adapter::create_connection(
        &Value::from(format!("memcached://{}", memcached_host())),
        &PhpArray::new(),
    )
    .unwrap();
    let data = data();
    for stored in data["stored"].as_array().unwrap() {
        let name = stored["name"].as_str().unwrap();
        let value = hex(&stored["value"]);
        let key = format!("symfony-rs-stored-{name}-{}", std::process::id());
        assert!(
            client.set_multi(
                &[(
                    key.as_bytes(),
                    Value::from(php2rs_compatibility_tools::value::PhpString::from(
                        value.clone()
                    ))
                )],
                0
            ),
            "{name}"
        );
        let (flags, bytes) = raw_get(&key);
        assert_eq!(stored["flags"], flags, "{name}");
        assert_eq!(hex(&stored["data"]), bytes, "{name}");
        let back = client.get(key.as_bytes()).unwrap();
        assert_eq!(
            Value::from(php2rs_compatibility_tools::value::PhpString::from(value)),
            back,
            "{name}"
        );
        client.delete_multi(&[key.as_bytes()]);
    }
}

#[test]
fn persistent_ids_share_the_client() {
    let mut options = PhpArray::new();
    options.insert(
        "persistent_id",
        Value::from(format!("symfony-rs-{}", std::process::id()).as_str()),
    );
    let first =
        memcached_adapter::create_connection(&Value::from("memcached://10.0.0.1"), &options)
            .unwrap();
    assert!(first.is_pristine());
    let second =
        memcached_adapter::create_connection(&Value::from("memcached://10.0.0.1"), &options)
            .unwrap();
    assert!(!second.is_pristine());
    assert_eq!(1, second.get_server_list().len());
    let third =
        memcached_adapter::create_connection(&Value::from("memcached://10.0.0.2"), &options)
            .unwrap();
    let hosts: Vec<Vec<u8>> = third
        .get_server_list()
        .into_iter()
        .map(|s| s.host)
        .collect();
    assert_eq!(vec![b"10.0.0.2".to_vec()], hosts);
}
