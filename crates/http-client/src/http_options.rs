//! Port of Symfony\Component\HttpClient\HttpOptions.php: a builder for the
//! options array of `HttpClientInterface::request()`.
//!
//! Upstream: symfony/http-client HttpOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// `HttpOptions`.
#[derive(Debug, Clone, Default)]
pub struct HttpOptions {
    options: PhpArray,
}

impl HttpOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// `toArray()`.
    pub fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn set(&mut self, name: &str, value: impl Into<Value>) -> &mut Self {
        self.options.insert(name, value.into());
        self
    }

    /// `$this->options[$option][$key] = $value`: a missing or `null`
    /// entry becomes an array first, as PHP's auto-vivification does.
    fn set_in(&mut self, option: &str, key: &[u8], value: Value) -> &mut Self {
        let mut entries = match self.options.get(&Key::from(option)) {
            Some(Value::Array(entries)) => entries.clone(),
            _ => PhpArray::new(),
        };
        entries.insert(Key::from_bytes(key), value);
        self.set(option, entries)
    }

    /// `setAuthBasic($user, $password = '')`.
    pub fn set_auth_basic(&mut self, user: &[u8], password: &[u8]) -> &mut Self {
        let mut auth = user.to_vec();
        if !password.is_empty() {
            auth.push(b':');
            auth.extend_from_slice(password);
        }
        self.set("auth_basic", PhpString::from(auth))
    }

    /// `setAuthBearer($token)`.
    pub fn set_auth_bearer(&mut self, token: &[u8]) -> &mut Self {
        self.set("auth_bearer", PhpString::from(token))
    }

    /// `setQuery($query)`.
    pub fn set_query(&mut self, query: PhpArray) -> &mut Self {
        self.set("query", query)
    }

    /// `setHeader($key, $value)`.
    pub fn set_header(&mut self, key: &[u8], value: &[u8]) -> &mut Self {
        self.set_in("headers", key, Value::String(PhpString::from(value)))
    }

    /// `setHeaders($headers)`.
    pub fn set_headers(&mut self, headers: PhpArray) -> &mut Self {
        self.set("headers", headers)
    }

    /// `setBody($body)`.
    pub fn set_body(&mut self, body: Value) -> &mut Self {
        self.set("body", body)
    }

    /// `setJson($json)`.
    pub fn set_json(&mut self, json: Value) -> &mut Self {
        self.set("json", json)
    }

    /// `setUserData($data)`.
    pub fn set_user_data(&mut self, data: Value) -> &mut Self {
        self.set("user_data", data)
    }

    /// `setMaxRedirects($max)`.
    pub fn set_max_redirects(&mut self, max: i64) -> &mut Self {
        self.set("max_redirects", max)
    }

    /// `setHttpVersion($version)`.
    pub fn set_http_version(&mut self, version: &[u8]) -> &mut Self {
        self.set("http_version", PhpString::from(version))
    }

    /// `setBaseUri($uri)`.
    pub fn set_base_uri(&mut self, uri: &[u8]) -> &mut Self {
        self.set("base_uri", PhpString::from(uri))
    }

    /// `setVars($vars)`.
    pub fn set_vars(&mut self, vars: PhpArray) -> &mut Self {
        self.set("vars", vars)
    }

    /// `buffer($buffer)`: whether to buffer the response, or a stream to
    /// write it to, or a closure deciding it from the response headers.
    pub fn buffer(&mut self, buffer: impl Into<Value>) -> &mut Self {
        self.set("buffer", buffer)
    }

    /// `setOnProgress($callback)`.
    pub fn set_on_progress(&mut self, callback: Value) -> &mut Self {
        self.set("on_progress", callback)
    }

    /// `resolve($hostIps)`.
    pub fn resolve(&mut self, host_ips: PhpArray) -> &mut Self {
        self.set("resolve", host_ips)
    }

    /// `setProxy($proxy)`.
    pub fn set_proxy(&mut self, proxy: &[u8]) -> &mut Self {
        self.set("proxy", PhpString::from(proxy))
    }

    /// `setNoProxy($noProxy)`.
    pub fn set_no_proxy(&mut self, no_proxy: &[u8]) -> &mut Self {
        self.set("no_proxy", PhpString::from(no_proxy))
    }

    /// `setTimeout($timeout)`.
    pub fn set_timeout(&mut self, timeout: f64) -> &mut Self {
        self.set("timeout", timeout)
    }

    /// `setMaxDuration($maxDuration)`.
    pub fn set_max_duration(&mut self, max_duration: f64) -> &mut Self {
        self.set("max_duration", max_duration)
    }

    /// `setMaxConnectDuration($maxConnectDuration)`.
    pub fn set_max_connect_duration(&mut self, max_connect_duration: f64) -> &mut Self {
        self.set("max_connect_duration", max_connect_duration)
    }

    /// `bindTo($bindto)`.
    pub fn bind_to(&mut self, bindto: &[u8]) -> &mut Self {
        self.set("bindto", PhpString::from(bindto))
    }

    /// `verifyPeer($verify)`.
    pub fn verify_peer(&mut self, verify: bool) -> &mut Self {
        self.set("verify_peer", verify)
    }

    /// `verifyHost($verify)`.
    pub fn verify_host(&mut self, verify: bool) -> &mut Self {
        self.set("verify_host", verify)
    }

    /// `setCaFile($cafile)`.
    pub fn set_ca_file(&mut self, cafile: &[u8]) -> &mut Self {
        self.set("cafile", PhpString::from(cafile))
    }

    /// `setCaPath($capath)`.
    pub fn set_ca_path(&mut self, capath: &[u8]) -> &mut Self {
        self.set("capath", PhpString::from(capath))
    }

    /// `setLocalCert($cert)`.
    pub fn set_local_cert(&mut self, cert: &[u8]) -> &mut Self {
        self.set("local_cert", PhpString::from(cert))
    }

    /// `setLocalPk($pk)`.
    pub fn set_local_pk(&mut self, pk: &[u8]) -> &mut Self {
        self.set("local_pk", PhpString::from(pk))
    }

    /// `setPassphrase($passphrase)`.
    pub fn set_passphrase(&mut self, passphrase: &[u8]) -> &mut Self {
        self.set("passphrase", PhpString::from(passphrase))
    }

    /// `setCiphers($ciphers)`.
    pub fn set_ciphers(&mut self, ciphers: &[u8]) -> &mut Self {
        self.set("ciphers", PhpString::from(ciphers))
    }

    /// `setPeerFingerprint($fingerprint)`: a string or an array.
    pub fn set_peer_fingerprint(&mut self, fingerprint: Value) -> &mut Self {
        self.set("peer_fingerprint", fingerprint)
    }

    /// `capturePeerCertChain($capture)`.
    pub fn capture_peer_cert_chain(&mut self, capture: bool) -> &mut Self {
        self.set("capture_peer_cert_chain", capture)
    }

    /// `setExtra($name, $value)`.
    pub fn set_extra(&mut self, name: &[u8], value: Value) -> &mut Self {
        self.set_in("extra", name, value)
    }
}
