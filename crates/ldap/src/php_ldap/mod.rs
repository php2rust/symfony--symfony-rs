//! The LDAP client that ext-ldap gives PHP (`ldap_connect()`,
//! `ldap_bind()`, `ldap_search()`, `ldap_add()`, ...), on a std
//! `TcpStream` with rustls for `ldaps://` and `StartTLS`.
//!
//! As in the C library PHP links, [`Link::connect`] only reads the URIs:
//! the first operation opens the connection. Failed operations return
//! `false` (here `None` or `false`) and leave the result code in
//! [`Link::errno`], its text in [`Link::error`] and the server's
//! diagnostic message in [`Link::diagnostic`], as `ldap_errno()`,
//! `ldap_error()` and `LDAP_OPT_DIAGNOSTIC_MESSAGE` give them.
//!
//! Upstream: none

pub mod ber;
pub mod filter;
mod stream;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpString, Value};

use self::ber::{
    BOOLEAN, ENUMERATED, Element, INTEGER, OCTET_STRING, SEQUENCE, SET, constructed, integer,
    octets,
};
use self::stream::{Stream, TlsSettings};

/// `LDAP_SERVER_DOWN`: `Can't contact LDAP server`.
pub const SERVER_DOWN: i32 = -1;
/// `LDAP_LOCAL_ERROR`.
pub const LOCAL_ERROR: i32 = -2;
/// `LDAP_DECODING_ERROR`.
pub const DECODING_ERROR: i32 = -4;
/// `LDAP_TIMEOUT` of the client library.
pub const TIMEOUT: i32 = -5;
/// `LDAP_AUTH_UNKNOWN`.
pub const AUTH_UNKNOWN: i32 = -6;
/// `LDAP_FILTER_ERROR`.
pub const FILTER_ERROR: i32 = -7;
/// `LDAP_PARAM_ERROR`.
pub const PARAM_ERROR: i32 = -9;

/// `LDAP_OPT_DEREF`.
pub const OPT_DEREF: i64 = 0x02;
/// `LDAP_OPT_SIZELIMIT`.
pub const OPT_SIZELIMIT: i64 = 0x03;
/// `LDAP_OPT_TIMELIMIT`.
pub const OPT_TIMELIMIT: i64 = 0x04;
/// `LDAP_OPT_PROTOCOL_VERSION`.
pub const OPT_PROTOCOL_VERSION: i64 = 0x11;
/// `LDAP_OPT_ERROR_NUMBER`.
pub const OPT_ERROR_NUMBER: i64 = 0x31;
/// `LDAP_OPT_DIAGNOSTIC_MESSAGE` (`LDAP_OPT_ERROR_STRING`).
pub const OPT_DIAGNOSTIC_MESSAGE: i64 = 0x32;
/// `LDAP_OPT_MATCHED_DN`.
pub const OPT_MATCHED_DN: i64 = 0x33;
/// `LDAP_OPT_TIMEOUT`.
pub const OPT_TIMEOUT: i64 = 0x5002;
/// `LDAP_OPT_NETWORK_TIMEOUT`.
pub const OPT_NETWORK_TIMEOUT: i64 = 0x5005;
/// `LDAP_OPT_X_TLS_CACERTFILE`.
pub const OPT_X_TLS_CACERTFILE: i64 = 0x6002;
/// `LDAP_OPT_X_TLS_CACERTDIR`.
pub const OPT_X_TLS_CACERTDIR: i64 = 0x6003;
/// `LDAP_OPT_X_TLS_REQUIRE_CERT`.
pub const OPT_X_TLS_REQUIRE_CERT: i64 = 0x6006;

/// `LDAP_CONTROL_PAGEDRESULTS`.
pub const CONTROL_PAGEDRESULTS: &str = "1.2.840.113556.1.4.319";
const OID_START_TLS: &str = "1.3.6.1.4.1.1466.20037";
const OID_WHOAMI: &str = "1.3.6.1.4.1.4203.1.11.3";

/// `ldap_err2string()`: the text of a result code.
pub fn err2string(code: i32) -> &'static str {
    match code {
        0 => "Success",
        1 => "Operations error",
        2 => "Protocol error",
        3 => "Time limit exceeded",
        4 => "Size limit exceeded",
        5 => "Compare False",
        6 => "Compare True",
        7 => "Authentication method not supported",
        8 => "Strong(er) authentication required",
        10 => "Referral",
        11 => "Administrative limit exceeded",
        12 => "Critical extension is unavailable",
        13 => "Confidentiality required",
        14 => "SASL bind in progress",
        16 => "No such attribute",
        17 => "Undefined attribute type",
        18 => "Inappropriate matching",
        19 => "Constraint violation",
        20 => "Type or value exists",
        21 => "Invalid syntax",
        32 => "No such object",
        33 => "Alias problem",
        34 => "Invalid DN syntax",
        35 => "Entry is a leaf",
        36 => "Alias dereferencing problem",
        47 => "Proxy Authorization Failure",
        48 => "Inappropriate authentication",
        49 => "Invalid credentials",
        50 => "Insufficient access",
        51 => "Server is busy",
        52 => "Server is unavailable",
        53 => "Server is unwilling to perform",
        54 => "Loop detected",
        64 => "Naming violation",
        65 => "Object class violation",
        66 => "Operation not allowed on non-leaf",
        67 => "Operation not allowed on RDN",
        68 => "Already exists",
        69 => "Cannot modify object class",
        71 => "Results too large",
        80 => "Internal (implementation specific) error",
        -1 => "Can't contact LDAP server",
        -2 => "Local error",
        -3 => "Encoding error",
        -4 => "Decoding error",
        -5 => "Timed out",
        -6 => "Unknown authentication method",
        -7 => "Bad search filter",
        -8 => "User cancelled operation",
        -9 => "Bad parameter to an ldap routine",
        -10 => "Out of memory",
        -11 => "Connect error",
        -12 => "Not Supported",
        -13 => "Control not found",
        -14 => "No results returned",
        -15 => "More results to return",
        -16 => "Client Loop",
        -17 => "Referral Limit Exceeded",
        _ => "Unknown error",
    }
}

/// A request or response control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    /// `controlType`.
    pub oid: String,
    /// `criticality`.
    pub critical: bool,
    /// `controlValue`.
    pub value: Option<Vec<u8>>,
}

impl Control {
    /// The paged results control (RFC 2696) asking for `size` entries
    /// after `cookie`.
    pub fn paged_results(size: i64, critical: bool, cookie: &[u8]) -> Self {
        Self {
            oid: CONTROL_PAGEDRESULTS.to_owned(),
            critical,
            value: Some(constructed(
                SEQUENCE,
                &[integer(INTEGER, size), octets(OCTET_STRING, cookie)],
            )),
        }
    }

    /// The cookie of a paged results response control.
    pub fn paged_cookie(&self) -> Option<Vec<u8>> {
        if self.oid != CONTROL_PAGEDRESULTS {
            return None;
        }
        let (element, _) = ber::decode(self.value.as_deref()?).ok()?;
        let children = element.children().ok()?;
        Some(children.get(1)?.content.clone())
    }

    fn encode(&self) -> Vec<u8> {
        let mut parts = vec![octets(OCTET_STRING, self.oid.as_bytes())];
        if self.critical {
            parts.push(ber::boolean(true));
        }
        if let Some(value) = &self.value {
            parts.push(octets(OCTET_STRING, value));
        }
        constructed(SEQUENCE, &parts)
    }

    fn decode(element: &Element) -> Option<Self> {
        let children = element.children().ok()?;
        let oid = String::from_utf8_lossy(&children.first()?.content).into_owned();
        let mut control = Self {
            oid,
            critical: false,
            value: None,
        };
        for child in &children[1..] {
            match child.tag {
                BOOLEAN => control.critical = child.boolean(),
                OCTET_STRING => control.value = Some(child.content.clone()),
                _ => {}
            }
        }
        Some(control)
    }
}

/// An entry of a search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultEntry {
    /// `ldap_get_dn()`.
    pub dn: String,
    /// `ldap_get_attributes()`: the attributes in the server's order.
    pub attributes: Vec<(String, Vec<PhpString>)>,
}

/// What `ldap_search()` returns (`LDAP\Result`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// The entries, in the server's order.
    pub entries: Vec<ResultEntry>,
    /// The result code of `SearchResultDone` (`ldap_parse_result()`).
    pub code: i32,
    /// The response controls (`ldap_parse_result()`).
    pub controls: Vec<Control>,
}

/// The search scope of `ldap_read()`, `ldap_list()` and `ldap_search()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// `ldap_read()`.
    Base = 0,
    /// `ldap_list()`.
    One = 1,
    /// `ldap_search()`.
    Sub = 2,
}

/// A search request.
#[derive(Debug, Clone, Copy)]
pub struct Search<'a> {
    /// The scope.
    pub scope: Scope,
    /// The base DN.
    pub base: &'a str,
    /// The filter string.
    pub filter: &'a str,
    /// The attributes to return.
    pub attributes: &'a [String],
    /// `attrsonly`.
    pub attributes_only: bool,
    /// `sizelimit` (0: none).
    pub size_limit: i64,
    /// `timelimit` (0: none).
    pub time_limit: i64,
    /// `deref`.
    pub deref: i64,
    /// The server controls.
    pub controls: &'a [Control],
}

/// The operation of a modification (`LDAP_MOD_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModOperation {
    /// `LDAP_MOD_ADD`.
    Add = 0,
    /// `LDAP_MOD_DELETE`.
    Delete = 1,
    /// `LDAP_MOD_REPLACE`.
    Replace = 2,
}

/// One modification of a modify request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modification {
    /// The operation.
    pub operation: ModOperation,
    /// The attribute.
    pub attribute: String,
    /// The values (none: the whole attribute, for a delete).
    pub values: Vec<PhpString>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Transport {
    Plain,
    Ssl,
    Unix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Address {
    transport: Transport,
    host: String,
    port: u16,
}

/// `LDAP\Connection`: a session with its options and its last result.
#[derive(Debug)]
pub struct Link {
    addresses: Vec<Address>,
    stream: Option<Stream>,
    next_id: i64,
    options: BTreeMap<i64, Value>,
    errno: i32,
    diagnostic: String,
    matched: String,
}

impl Link {
    /// `ldap_connect($uri)`: `None` for URIs the library refuses.
    pub fn connect(uri: &str) -> Option<Self> {
        let mut addresses = Vec::new();
        for part in uri.split([' ', ',']).filter(|p| !p.is_empty()) {
            addresses.push(parse_uri(part)?);
        }
        if addresses.is_empty() {
            return None;
        }
        Some(Self {
            addresses,
            stream: None,
            next_id: 1,
            options: BTreeMap::new(),
            errno: 0,
            diagnostic: String::new(),
            matched: String::new(),
        })
    }

    /// `ldap_errno()`.
    pub const fn errno(&self) -> i32 {
        self.errno
    }

    /// `ldap_error()`.
    pub fn error(&self) -> &'static str {
        err2string(self.errno)
    }

    /// `LDAP_OPT_DIAGNOSTIC_MESSAGE`.
    pub fn diagnostic(&self) -> &str {
        &self.diagnostic
    }

    /// `ldap_set_option()`.
    pub fn set_option(&mut self, option: i64, value: Value) -> bool {
        if matches!(
            option,
            OPT_ERROR_NUMBER | OPT_DIAGNOSTIC_MESSAGE | OPT_MATCHED_DN
        ) {
            return false;
        }
        if option == OPT_PROTOCOL_VERSION
            && !matches!(
                php2rs_compatibility_tools::value::ops::to_int(&value),
                2 | 3
            )
        {
            return false;
        }
        self.options.insert(option, value);
        true
    }

    /// `ldap_get_option()`.
    pub fn get_option(&self, option: i64) -> Option<Value> {
        match option {
            OPT_ERROR_NUMBER => Some(Value::Int(i64::from(self.errno))),
            OPT_DIAGNOSTIC_MESSAGE => Some(Value::from(self.diagnostic.as_str())),
            OPT_MATCHED_DN => Some(Value::from(self.matched.as_str())),
            OPT_PROTOCOL_VERSION => {
                Some(self.options.get(&option).cloned().unwrap_or(Value::Int(3)))
            }
            OPT_DEREF | OPT_SIZELIMIT | OPT_TIMELIMIT => {
                Some(self.options.get(&option).cloned().unwrap_or(Value::Int(0)))
            }
            _ => self.options.get(&option).cloned(),
        }
    }

    fn duration_option(&self, option: i64) -> Option<Duration> {
        let seconds = self.options.get(&option)?;
        let seconds = php2rs_compatibility_tools::value::ops::to_float(seconds);
        (seconds > 0.0).then(|| Duration::from_secs_f64(seconds))
    }

    fn text_option(&self, option: i64) -> Option<String> {
        match self.options.get(&option)? {
            Value::String(s) if !s.is_empty() => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    fn tls_settings(&self) -> TlsSettings {
        TlsSettings {
            require_cert: self
                .options
                .get(&OPT_X_TLS_REQUIRE_CERT)
                .map_or(2, php2rs_compatibility_tools::value::ops::to_int),
            ca_file: self
                .text_option(OPT_X_TLS_CACERTFILE)
                .or_else(stream::configured_ca_file),
            ca_dir: self.text_option(OPT_X_TLS_CACERTDIR),
        }
    }

    fn fail(&mut self, code: i32, diagnostic: &str) {
        self.errno = code;
        diagnostic.clone_into(&mut self.diagnostic);
        self.matched.clear();
    }

    fn open(&mut self) -> bool {
        if self.stream.is_some() {
            return true;
        }
        let connect_timeout = self.duration_option(OPT_NETWORK_TIMEOUT);
        let read_timeout = self.duration_option(OPT_TIMEOUT);
        let tls = self.tls_settings();
        for address in self.addresses.clone() {
            let opened = match address.transport {
                Transport::Unix => Stream::unix(&address.host, read_timeout),
                Transport::Plain => {
                    Stream::tcp(&address.host, address.port, connect_timeout, read_timeout)
                }
                Transport::Ssl => {
                    Stream::tcp(&address.host, address.port, connect_timeout, read_timeout)
                        .and_then(|stream| stream.start_tls(&address.host, &tls))
                }
            };
            if let Ok(stream) = opened {
                self.stream = Some(stream);
                return true;
            }
        }
        self.fail(SERVER_DOWN, "");
        false
    }

    fn close(&mut self) {
        self.stream = None;
    }

    /// Sends a request and reads the responses to it: the entries and
    /// references before the final response, then the final response
    /// with its controls.
    fn request(
        &mut self,
        operation: Vec<u8>,
        controls: &[Control],
    ) -> Option<(Vec<Element>, Element, Vec<Control>)> {
        if !self.open() {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut parts = vec![integer(INTEGER, id), operation];
        if !controls.is_empty() {
            let encoded: Vec<Vec<u8>> = controls.iter().map(Control::encode).collect();
            parts.push(constructed(0xa0, &encoded));
        }
        let message = constructed(SEQUENCE, &parts);
        let Some(stream) = self.stream.as_mut() else {
            self.fail(SERVER_DOWN, "");
            return None;
        };
        if stream
            .write_all(&message)
            .and_then(|()| stream.flush())
            .is_err()
        {
            self.close();
            self.fail(SERVER_DOWN, "");
            return None;
        }
        let mut intermediate = Vec::new();
        loop {
            let Some(stream) = self.stream.as_mut() else {
                self.fail(SERVER_DOWN, "");
                return None;
            };
            let element = match ber::read_element(stream) {
                Ok(element) => element,
                Err(e) => {
                    let code = if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) {
                        TIMEOUT
                    } else {
                        SERVER_DOWN
                    };
                    self.close();
                    self.fail(code, "");
                    return None;
                }
            };
            let Ok(children) = element.children() else {
                self.close();
                self.fail(DECODING_ERROR, "");
                return None;
            };
            let (Some(message_id), Some(operation)) = (children.first(), children.get(1)) else {
                self.close();
                self.fail(DECODING_ERROR, "");
                return None;
            };
            if message_id.integer().ok() != Some(id) {
                if message_id.integer().ok() == Some(0) {
                    // A notice of disconnection.
                    self.close();
                    self.fail(SERVER_DOWN, "");
                    return None;
                }
                continue;
            }
            // SearchResultEntry and SearchResultReference come first.
            if matches!(operation.tag, 0x64 | 0x73) {
                intermediate.push(operation.clone());
                continue;
            }
            let controls = children
                .get(2)
                .filter(|c| c.tag == 0xa0)
                .and_then(|c| c.children().ok())
                .map_or_default(|list| list.iter().filter_map(Control::decode).collect());
            return Some((intermediate, operation.clone(), controls));
        }
    }

    /// Reads the `LDAPResult` of a response into the error state; its
    /// result code.
    fn result(&mut self, response: &Element) -> Option<(i32, Vec<Element>)> {
        let Ok(children) = response.children() else {
            self.fail(DECODING_ERROR, "");
            return None;
        };
        let code = children
            .first()
            .and_then(|c| c.integer().ok())
            .and_then(|c| i32::try_from(c).ok());
        let Some(code) = code else {
            self.fail(DECODING_ERROR, "");
            return None;
        };
        self.errno = code;
        self.matched = children
            .get(1)
            .map_or_default(|c| String::from_utf8_lossy(&c.content).into_owned());
        self.diagnostic = children
            .get(2)
            .map_or_default(|c| String::from_utf8_lossy(&c.content).into_owned());
        Some((code, children))
    }

    fn simple_result(&mut self, operation: Vec<u8>) -> bool {
        let Some((_, response, _)) = self.request(operation, &[]) else {
            return false;
        };
        matches!(self.result(&response), Some((0, _)))
    }

    fn version(&self) -> i64 {
        self.options
            .get(&OPT_PROTOCOL_VERSION)
            .map_or(3, php2rs_compatibility_tools::value::ops::to_int)
    }

    /// `ldap_bind($link, $dn, $password)`.
    pub fn bind(&mut self, dn: Option<&str>, password: Option<&str>) -> bool {
        let request = constructed(
            0x60,
            &[
                integer(INTEGER, self.version()),
                octets(OCTET_STRING, dn.unwrap_or_default().as_bytes()),
                octets(0x80, password.unwrap_or_default().as_bytes()),
            ],
        );
        self.simple_result(request)
    }

    /// `ldap_sasl_bind()` for the mechanisms the client knows: `EXTERNAL`
    /// and `PLAIN`. Others give `Unknown authentication method`.
    pub fn sasl_bind(&mut self, sasl: &SaslBind<'_>) -> bool {
        let mechanism = sasl.mechanism.unwrap_or_default().to_ascii_uppercase();
        let authz = sasl.authz_id.unwrap_or_default();
        let credentials = match mechanism.as_str() {
            "EXTERNAL" => authz.as_bytes().to_vec(),
            "PLAIN" => {
                let authentication_id = sasl.authc_id.or(sasl.dn).unwrap_or_default();
                let password = sasl.password.unwrap_or_default();
                [
                    authz.as_bytes(),
                    b"\0",
                    authentication_id.as_bytes(),
                    b"\0",
                    password.as_bytes(),
                ]
                .concat()
            }
            _ => {
                self.fail(AUTH_UNKNOWN, "");
                return false;
            }
        };
        let request = constructed(
            0x60,
            &[
                integer(INTEGER, self.version()),
                octets(OCTET_STRING, b""),
                constructed(
                    0xa3,
                    &[
                        octets(OCTET_STRING, mechanism.as_bytes()),
                        octets(OCTET_STRING, &credentials),
                    ],
                ),
            ],
        );
        self.simple_result(request)
    }

    fn extended(&mut self, oid: &str) -> Option<(i32, Option<Vec<u8>>)> {
        let request = constructed(0x77, &[octets(0x80, oid.as_bytes())]);
        let (_, response, _) = self.request(request, &[])?;
        let (code, children) = self.result(&response)?;
        let value = children
            .iter()
            .find(|c| c.tag == 0x8b)
            .map(|c| c.content.clone());
        Some((code, value))
    }

    /// `ldap_start_tls()`.
    pub fn start_tls(&mut self) -> bool {
        if self.stream.as_ref().is_some_and(Stream::is_tls) {
            self.fail(LOCAL_ERROR, "");
            return false;
        }
        if !matches!(self.extended(OID_START_TLS), Some((0, _))) {
            return false;
        }
        let tls = self.tls_settings();
        let host = self.addresses.first().map_or_default(|a| a.host.clone());
        let Some(stream) = self.stream.take() else {
            self.fail(SERVER_DOWN, "");
            return false;
        };
        match stream.start_tls(&host, &tls) {
            Ok(stream) => {
                self.stream = Some(stream);
                true
            }
            Err(e) => {
                self.fail(SERVER_DOWN, &e.to_string());
                false
            }
        }
    }

    /// `ldap_exop_whoami()`.
    pub fn exop_whoami(&mut self) -> Option<String> {
        match self.extended(OID_WHOAMI)? {
            (0, value) => Some(String::from_utf8_lossy(&value.unwrap_or_default()).into_owned()),
            _ => None,
        }
    }

    /// `ldap_read()`, `ldap_list()` or `ldap_search()`.
    pub fn search(&mut self, search: &Search<'_>) -> Option<SearchResult> {
        let Ok(filter) = filter::encode(search.filter) else {
            self.fail(FILTER_ERROR, "");
            return None;
        };
        let size_limit = if search.size_limit > 0 {
            search.size_limit
        } else {
            self.options
                .get(&OPT_SIZELIMIT)
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
        };
        let attributes: Vec<Vec<u8>> = search
            .attributes
            .iter()
            .map(|a| octets(OCTET_STRING, a.as_bytes()))
            .collect();
        let request = constructed(
            0x63,
            &[
                octets(OCTET_STRING, search.base.as_bytes()),
                integer(ENUMERATED, search.scope as i64),
                integer(ENUMERATED, search.deref),
                integer(INTEGER, size_limit),
                integer(INTEGER, search.time_limit),
                ber::boolean(search.attributes_only),
                filter,
                constructed(SEQUENCE, &attributes),
            ],
        );
        let (intermediate, done, controls) = self.request(request, search.controls)?;
        let (code, _) = self.result(&done)?;
        // Partial results are results.
        if !matches!(code, 0 | 4 | 10 | 11) {
            return None;
        }
        let mut entries = Vec::new();
        for element in intermediate.iter().filter(|e| e.tag == 0x64) {
            let Some(entry) = decode_entry(element) else {
                self.fail(DECODING_ERROR, "");
                return None;
            };
            entries.push(entry);
        }
        Some(SearchResult {
            entries,
            code,
            controls,
        })
    }

    /// `ldap_add()`.
    pub fn add(&mut self, dn: &str, attributes: &[(String, Vec<PhpString>)]) -> bool {
        let list: Vec<Vec<u8>> = attributes
            .iter()
            .map(|(name, values)| attribute(name, values))
            .collect();
        let request = constructed(
            0x68,
            &[
                octets(OCTET_STRING, dn.as_bytes()),
                constructed(SEQUENCE, &list),
            ],
        );
        self.simple_result(request)
    }

    /// `ldap_modify()`, `ldap_mod_add()`, `ldap_mod_del()`,
    /// `ldap_modify_batch()`: a modify request.
    pub fn modify(&mut self, dn: &str, modifications: &[Modification]) -> bool {
        let list: Vec<Vec<u8>> = modifications
            .iter()
            .map(|m| {
                constructed(
                    SEQUENCE,
                    &[
                        integer(ENUMERATED, m.operation as i64),
                        attribute(&m.attribute, &m.values),
                    ],
                )
            })
            .collect();
        let request = constructed(
            0x66,
            &[
                octets(OCTET_STRING, dn.as_bytes()),
                constructed(SEQUENCE, &list),
            ],
        );
        self.simple_result(request)
    }

    /// `ldap_delete()`.
    pub fn delete(&mut self, dn: &str) -> bool {
        self.simple_result(octets(0x4a, dn.as_bytes()))
    }

    /// `ldap_rename()`; an empty new parent keeps the parent.
    pub fn rename(&mut self, dn: &str, new_rdn: &str, new_parent: &str, delete_old: bool) -> bool {
        let mut parts = vec![
            octets(OCTET_STRING, dn.as_bytes()),
            octets(OCTET_STRING, new_rdn.as_bytes()),
            ber::boolean(delete_old),
        ];
        if !new_parent.is_empty() {
            parts.push(octets(0x80, new_parent.as_bytes()));
        }
        self.simple_result(constructed(0x6c, &parts))
    }

    /// `ldap_unbind()`.
    pub fn unbind(&mut self) {
        if let Some(mut stream) = self.stream.take() {
            let id = self.next_id;
            self.next_id += 1;
            let message = constructed(SEQUENCE, &[integer(INTEGER, id), vec![0x42, 0x00]]);
            // The connection closes either way.
            let _ = stream.write_all(&message).and_then(|()| stream.flush());
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.unbind();
    }
}

/// The arguments of `ldap_sasl_bind()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SaslBind<'a> {
    /// `$dn`.
    pub dn: Option<&'a str>,
    /// `$password`.
    pub password: Option<&'a str>,
    /// `$mech`.
    pub mechanism: Option<&'a str>,
    /// `$realm`.
    pub realm: Option<&'a str>,
    /// `$authc_id`.
    pub authc_id: Option<&'a str>,
    /// `$authz_id`.
    pub authz_id: Option<&'a str>,
    /// `$props`.
    pub props: Option<&'a str>,
}

fn attribute(name: &str, values: &[PhpString]) -> Vec<u8> {
    let encoded: Vec<Vec<u8>> = values
        .iter()
        .map(|v| octets(OCTET_STRING, v.as_bytes()))
        .collect();
    constructed(
        SEQUENCE,
        &[
            octets(OCTET_STRING, name.as_bytes()),
            constructed(SET, &encoded),
        ],
    )
}

fn decode_entry(element: &Element) -> Option<ResultEntry> {
    let children = element.children().ok()?;
    let dn = String::from_utf8_lossy(&children.first()?.content).into_owned();
    let mut attributes = Vec::new();
    for attribute in children.get(1)?.children().ok()? {
        let parts = attribute.children().ok()?;
        let name = String::from_utf8_lossy(&parts.first()?.content).into_owned();
        let values = parts
            .get(1)?
            .children()
            .ok()?
            .into_iter()
            .map(|v| PhpString::from(v.content))
            .collect();
        attributes.push((name, values));
    }
    Some(ResultEntry { dn, attributes })
}

fn parse_uri(uri: &str) -> Option<Address> {
    let (transport, rest) = if let Some(rest) = strip_scheme(uri, "ldaps://") {
        (Transport::Ssl, rest)
    } else if let Some(rest) = strip_scheme(uri, "ldapi://") {
        (Transport::Unix, rest)
    } else if let Some(rest) = strip_scheme(uri, "ldap://") {
        (Transport::Plain, rest)
    } else if uri.contains("://") {
        return None;
    } else {
        (Transport::Plain, uri)
    };
    let authority = rest.split('/').next().unwrap_or_default();
    if transport == Transport::Unix {
        let path = php2rs_compatibility_tools::value::url::rawurldecode(authority.as_bytes());
        let path = String::from_utf8_lossy(&path).into_owned();
        let path = if path.is_empty() {
            "/var/run/ldapi".to_owned()
        } else {
            path
        };
        return Some(Address {
            transport,
            host: path,
            port: 0,
        });
    }
    let default_port = if transport == Transport::Ssl {
        636
    } else {
        389
    };
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(port) => port.parse().ok()?,
            None if after.is_empty() => default_port,
            None => return None,
        };
        (host.to_owned(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host.to_owned(), port.parse().ok()?),
            None => (authority.to_owned(), default_port),
        }
    };
    let host = if host.is_empty() {
        "localhost".to_owned()
    } else {
        host
    };
    Some(Address {
        transport,
        host,
        port,
    })
}

fn strip_scheme<'a>(uri: &'a str, scheme: &str) -> Option<&'a str> {
    let head = uri.get(..scheme.len())?;
    head.eq_ignore_ascii_case(scheme)
        .then(|| &uri[scheme.len()..])
}
