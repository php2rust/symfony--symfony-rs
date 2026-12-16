//! ext-zookeeper's `\Zookeeper`, the part `ZookeeperStore` calls (feature
//! `zookeeper`): a session with a `ZooKeeper` ensemble and `create()`,
//! `get()` and `delete()`, over `ZooKeeper`'s client protocol (jute records
//! over TCP).
//!
//! As the C client under the extension, the object connects when it is
//! first used (to the hosts of its list, in order), keeps the session
//! alive with pings at a third of the session timeout from a thread of
//! its own, and closes the session when it is dropped, which removes the
//! session's ephemeral nodes. Errors are [`ZookeeperException`]s with the
//! C client's codes (`Zookeeper::NODEEXISTS` is -110).
//!
//! Not ported: watches, ACLs other than the one given to `create()`,
//! authentication, read-only sessions, and moving a session to another
//! server after a connection loss (the next call opens a new session).
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;
use std::{fmt, thread};

/// `Zookeeper::PERM_ALL`.
pub const PERM_ALL: i32 = 31;
/// `Zookeeper::EPHEMERAL`.
pub const EPHEMERAL: i32 = 1;
/// `Zookeeper::SEQUENCE`.
pub const SEQUENCE: i32 = 2;

/// `Zookeeper::CONNECTIONLOSS`.
pub const CONNECTIONLOSS: i32 = -4;
/// `Zookeeper::MARSHALLINGERROR`.
pub const MARSHALLINGERROR: i32 = -5;
/// `Zookeeper::OPERATIONTIMEOUT`.
pub const OPERATIONTIMEOUT: i32 = -7;
/// `Zookeeper::BADARGUMENTS`.
pub const BADARGUMENTS: i32 = -8;
/// `Zookeeper::NONODE`.
pub const NONODE: i32 = -101;
/// `Zookeeper::NOAUTH`.
pub const NOAUTH: i32 = -102;
/// `Zookeeper::BADVERSION`.
pub const BADVERSION: i32 = -103;
/// `Zookeeper::NOCHILDRENFOREPHEMERALS`.
pub const NOCHILDRENFOREPHEMERALS: i32 = -108;
/// `Zookeeper::NODEEXISTS`.
pub const NODEEXISTS: i32 = -110;
/// `Zookeeper::NOTEMPTY`.
pub const NOTEMPTY: i32 = -111;
/// `Zookeeper::SESSIONEXPIRED`.
pub const SESSIONEXPIRED: i32 = -112;
/// `Zookeeper::INVALIDACL`.
pub const INVALIDACL: i32 = -114;

/// The session timeout the extension asks for (`$recv_timeout`, 10 s).
const RECV_TIMEOUT_MS: i32 = 10_000;

const OP_CREATE: i32 = 1;
const OP_DELETE: i32 = 2;
const OP_GET_DATA: i32 = 4;
const OP_PING: i32 = 11;
const OP_CLOSE_SESSION: i32 = -11;

const XID_WATCHER_EVENT: i32 = -1;
const XID_PING: i32 = -2;

/// A `ZookeeperException` (or the subclass the extension throws for the
/// code): `getMessage()` is the C client's `zerror()` text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZookeeperException {
    /// `getCode()`.
    pub code: i32,
}

impl ZookeeperException {
    /// The exception's class.
    pub fn class(&self) -> &'static str {
        match self.code {
            NONODE => "ZookeeperNoNodeException",
            CONNECTIONLOSS => "ZookeeperConnectionException",
            SESSIONEXPIRED => "ZookeeperSessionException",
            NOAUTH => "ZookeeperAuthenticationException",
            OPERATIONTIMEOUT => "ZookeeperOperationTimeoutException",
            MARSHALLINGERROR => "ZookeeperMarshallingException",
            _ => "ZookeeperException",
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &'static str {
        match self.code {
            0 => "ok",
            -1 => "system error",
            -2 => "run time inconsistency",
            -3 => "data inconsistency",
            CONNECTIONLOSS => "connection loss",
            MARSHALLINGERROR => "marshalling error",
            -6 => "unimplemented",
            OPERATIONTIMEOUT => "operation timeout",
            BADARGUMENTS => "bad arguments",
            -9 => "invalid zhandle state",
            -100 => "api error",
            NONODE => "no node",
            NOAUTH => "not authenticated",
            BADVERSION => "bad version",
            NOCHILDRENFOREPHEMERALS => "no children for ephemerals",
            NODEEXISTS => "node exists",
            NOTEMPTY => "not empty",
            SESSIONEXPIRED => "session expired",
            -113 => "invalid callback",
            INVALIDACL => "invalid acl",
            -115 => "authentication failed",
            -116 => "zookeeper is closing",
            _ => "unknown error",
        }
    }
}

impl fmt::Display for ZookeeperException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ZookeeperException {}

/// A result of a call.
pub type ZkResult<T> = Result<T, ZookeeperException>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An open session: its connection and the next request id.
struct Session {
    stream: Mutex<Option<TcpStream>>,
    xid: AtomicI32,
}

impl Session {
    /// Sends a request and reads its reply (pings and watch events that
    /// come first are skipped).
    fn request(&self, opcode: i32, body: &[u8]) -> ZkResult<Vec<u8>> {
        let xid = if opcode == OP_PING {
            XID_PING
        } else {
            self.xid.fetch_add(1, Ordering::SeqCst)
        };
        let mut guard = lock(&self.stream);
        let Some(stream) = guard.as_mut() else {
            return Err(ZookeeperException {
                code: CONNECTIONLOSS,
            });
        };
        let result = exchange(stream, xid, opcode, body);
        if result.is_err() {
            *guard = None;
        }
        let (err, payload) = result.map_err(|_| ZookeeperException {
            code: CONNECTIONLOSS,
        })?;
        if err != 0 {
            return Err(ZookeeperException { code: err });
        }
        Ok(payload)
    }

    fn is_open(&self) -> bool {
        lock(&self.stream).is_some()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // zookeeper_close(): ends the session, which deletes its ephemeral nodes
        let xid = self.xid.fetch_add(1, Ordering::SeqCst);
        if let Some(stream) = lock(&self.stream).as_mut() {
            let _ = exchange(stream, xid, OP_CLOSE_SESSION, &[]);
        }
    }
}

/// Writes a request frame and reads frames up to its reply: the error code
/// and the payload.
fn exchange(
    stream: &mut TcpStream,
    xid: i32,
    opcode: i32,
    body: &[u8],
) -> std::io::Result<(i32, Vec<u8>)> {
    let mut request = Vec::with_capacity(8 + body.len());
    request.extend_from_slice(&xid.to_be_bytes());
    request.extend_from_slice(&opcode.to_be_bytes());
    request.extend_from_slice(body);
    write_frame(stream, &request)?;
    loop {
        let frame = read_frame(stream)?;
        let mut reader = Reader(&frame);
        let reply_xid = reader.int()?;
        let _zxid = reader.long()?;
        let err = reader.int()?;
        if reply_xid == xid {
            return Ok((err, reader.0.to_vec()));
        }
        if reply_xid != XID_PING && reply_xid != XID_WATCHER_EVENT {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
    }
}

fn write_frame(stream: &mut TcpStream, data: &[u8]) -> std::io::Result<()> {
    let length = i32::try_from(data.len()).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    let mut frame = length.to_be_bytes().to_vec();
    frame.extend_from_slice(data);
    stream.write_all(&frame)
}

fn read_frame(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length =
        usize::try_from(i32::from_be_bytes(length)).map_err(|_| std::io::ErrorKind::InvalidData)?;
    let mut data = vec![0; length];
    stream.read_exact(&mut data)?;
    Ok(data)
}

/// Reads jute records.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> std::io::Result<&[u8]> {
        if self.0.len() < n {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    fn int(&mut self) -> std::io::Result<i32> {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(self.take(4)?);
        Ok(i32::from_be_bytes(bytes))
    }

    fn long(&mut self) -> std::io::Result<i64> {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8)?);
        Ok(i64::from_be_bytes(bytes))
    }

    /// A buffer: `None` for length -1.
    fn buffer(&mut self) -> std::io::Result<Option<Vec<u8>>> {
        let length = self.int()?;
        if length < 0 {
            return Ok(None);
        }
        let length = usize::try_from(length).map_err(|_| std::io::ErrorKind::InvalidData)?;
        Ok(Some(self.take(length)?.to_vec()))
    }
}

/// Writes jute records.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn int(&mut self, value: i32) -> &mut Self {
        self.0.extend_from_slice(&value.to_be_bytes());
        self
    }

    fn long(&mut self, value: i64) -> &mut Self {
        self.0.extend_from_slice(&value.to_be_bytes());
        self
    }

    fn bool(&mut self, value: bool) -> &mut Self {
        self.0.push(u8::from(value));
        self
    }

    fn buffer(&mut self, value: &[u8]) -> ZkResult<&mut Self> {
        let length =
            i32::try_from(value.len()).map_err(|_| ZookeeperException { code: BADARGUMENTS })?;
        self.int(length);
        self.0.extend_from_slice(value);
        Ok(self)
    }
}

/// An ACL entry of `create()`: `['perms' => ..., 'scheme' => ...,
/// 'id' => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acl {
    /// `perms`.
    pub perms: i32,
    /// `scheme`.
    pub scheme: String,
    /// `id`.
    pub id: String,
}

/// The C client's path check: absolute, no empty, `.` or `..` segment, no
/// trailing `/` (except the root) and no NUL.
fn check_path(path: &str) -> ZkResult<()> {
    let bad = ZookeeperException { code: BADARGUMENTS };
    if !path.starts_with('/') || path.contains('\0') {
        return Err(bad);
    }
    if path == "/" {
        return Ok(());
    }
    if path.ends_with('/') {
        return Err(bad);
    }
    if path[1..]
        .split('/')
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(bad);
    }
    Ok(())
}

/// `new \Zookeeper($host)`.
pub struct Zookeeper {
    hosts: String,
    session: Mutex<Option<Arc<Session>>>,
}

impl fmt::Debug for Zookeeper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Zookeeper")
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

impl Zookeeper {
    /// `new \Zookeeper($host)`: `host:port` pairs separated by commas. The
    /// session starts on the first call.
    pub fn new(hosts: &str) -> Self {
        Self {
            hosts: hosts.to_owned(),
            session: Mutex::new(None),
        }
    }

    /// The host list given to the constructor.
    pub fn hosts(&self) -> &str {
        &self.hosts
    }

    /// The open session, or a new one.
    fn session(&self) -> ZkResult<Arc<Session>> {
        let mut slot = lock(&self.session);
        if let Some(session) = slot.as_ref().filter(|s| s.is_open()) {
            return Ok(Arc::clone(session));
        }
        let session = Arc::new(self.connect()?);
        start_pings(Arc::downgrade(&session));
        *slot = Some(Arc::clone(&session));
        Ok(session)
    }

    /// Connects to the first host that answers and starts a session.
    fn connect(&self) -> ZkResult<Session> {
        let loss = ZookeeperException {
            code: CONNECTIONLOSS,
        };
        for host in self
            .hosts
            .split(',')
            .map(str::trim)
            .filter(|h| !h.is_empty())
        {
            let address = if host.contains(':') {
                host.to_owned()
            } else {
                format!("{host}:2181")
            };
            let Ok(addresses) = address.to_socket_addrs() else {
                continue;
            };
            for address in addresses {
                let timeout = Duration::from_millis(u64::from(RECV_TIMEOUT_MS.unsigned_abs()));
                let Ok(mut stream) = TcpStream::connect_timeout(&address, timeout) else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(timeout));
                let _ = stream.set_nodelay(true);
                let mut request = Writer::default();
                request.int(0).long(0).int(RECV_TIMEOUT_MS).long(0);
                request.buffer(&[0; 16])?;
                request.bool(false);
                if write_frame(&mut stream, &request.0).is_err() {
                    continue;
                }
                let Ok(frame) = read_frame(&mut stream) else {
                    continue;
                };
                let mut reader = Reader(&frame);
                let (Ok(_protocol), Ok(negotiated), Ok(session_id)) =
                    (reader.int(), reader.int(), reader.long())
                else {
                    continue;
                };
                if negotiated <= 0 || session_id == 0 {
                    return Err(ZookeeperException {
                        code: SESSIONEXPIRED,
                    });
                }
                return Ok(Session {
                    stream: Mutex::new(Some(stream)),
                    xid: AtomicI32::new(1),
                });
            }
        }
        Err(loss)
    }

    /// `create($path, $value, $acls, $flags)`: the path of the new node.
    ///
    /// # Errors
    ///
    /// The `ZookeeperException` of the server (`NODEEXISTS`, `NONODE` for a
    /// missing parent, ...) or of the connection.
    pub fn create(&self, path: &str, value: &[u8], acls: &[Acl], flags: i32) -> ZkResult<String> {
        check_path(path)?;
        let mut body = Writer::default();
        body.buffer(path.as_bytes())?.buffer(value)?;
        body.int(i32::try_from(acls.len()).unwrap_or(i32::MAX));
        for acl in acls {
            body.int(acl.perms);
            body.buffer(acl.scheme.as_bytes())?
                .buffer(acl.id.as_bytes())?;
        }
        body.int(flags);
        let reply = self.session()?.request(OP_CREATE, &body.0)?;
        let created = Reader(&reply)
            .buffer()
            .map_err(|_| ZookeeperException {
                code: MARSHALLINGERROR,
            })?
            .unwrap_or_default();
        Ok(String::from_utf8_lossy(&created).into_owned())
    }

    /// `get($path)`: the node's data, `None` for PHP's `null` (no data).
    ///
    /// # Errors
    ///
    /// `ZookeeperNoNodeException` (`NONODE`) without the node, and the
    /// errors of the connection.
    pub fn get(&self, path: &str) -> ZkResult<Option<Vec<u8>>> {
        check_path(path)?;
        let mut body = Writer::default();
        body.buffer(path.as_bytes())?.bool(false);
        let reply = self.session()?.request(OP_GET_DATA, &body.0)?;
        Reader(&reply).buffer().map_err(|_| ZookeeperException {
            code: MARSHALLINGERROR,
        })
    }

    /// `delete($path)`: any version.
    ///
    /// # Errors
    ///
    /// `ZookeeperNoNodeException` without the node, and the errors of the
    /// connection.
    pub fn delete(&self, path: &str) -> ZkResult<()> {
        check_path(path)?;
        let mut body = Writer::default();
        body.buffer(path.as_bytes())?.int(-1);
        self.session()?.request(OP_DELETE, &body.0)?;
        Ok(())
    }
}

/// Pings the server at a third of the session timeout while the session
/// is open.
fn start_pings(session: Weak<Session>) {
    let interval = Duration::from_millis(u64::from(RECV_TIMEOUT_MS.unsigned_abs()) / 3);
    let _ = thread::Builder::new()
        .name("zookeeper-ping".to_owned())
        .spawn(move || {
            loop {
                thread::sleep(interval);
                let Some(session) = session.upgrade() else {
                    return;
                };
                if !session.is_open() || session.request(OP_PING, &[]).is_err() {
                    return;
                }
            }
        });
}
