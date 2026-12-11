//! Real ADB-backed filesystem. COMPILE-CHECKED ONLY: no device or `adb` server was available when written.
//! Findings from adb_client 4.0.1 source:
//! - `ADBTcpDevice::new` connects straight to IP:port (TLS via rustls), no `adb` binary needed.
//! - Pairing exists only through `ADBServer::pair`, which asks a running `adb` server to pair.
//! - Sync v1 sizes are 32-bit.
use super::fs::{RemoteEntry, RemoteFs};
use crate::error::{AppError, Result};
use adb_client::server::ADBServer;
use adb_client::tcp::ADBTcpDevice;
use adb_client::{ADBDeviceExt, ADBListItemType};
use std::io::{Read, Write};
use std::net::{SocketAddr, SocketAddrV4};

pub const MDNS_CONNECT_SERVICE: &str = "_adb-tls-connect._tcp.local.";
pub const MDNS_PAIRING_SERVICE: &str = "_adb-tls-pairing._tcp.local.";

fn e(err: impl std::fmt::Display) -> AppError {
    AppError::new("adb", err.to_string())
}

/// Pairs with a device using the 6-digit code from Developer options. Needs an `adb` server on this machine.
pub fn pair_via_server(adb_server: SocketAddrV4, device_pairing_addr: SocketAddrV4, code: &str) -> Result<()> {
    ADBServer::new(adb_server).pair(device_pairing_addr, code.to_owned()).map_err(e)
}

pub struct AdbDevice {
    dev: ADBTcpDevice,
}

impl AdbDevice {
    /// Connects to an already-paired device (Wireless debugging port, or 5555 after `adb tcpip`).
    pub fn connect(addr: SocketAddr) -> Result<Self> {
        Ok(Self { dev: ADBTcpDevice::new(addr).map_err(e)? })
    }
}

impl RemoteFs for AdbDevice {
    fn list(&self, path: &str) -> Result<Vec<RemoteEntry>> {
        let mut out = Vec::new();
        for it in self.dev.list(path).map_err(e)? {
            let (is_dir, i) = match it {
                ADBListItemType::Directory(i) => (true, i),
                ADBListItemType::File(i) => (false, i),
                _ => continue, // symlinks, sockets, devices are not transferred
            };
            if i.name != "." && i.name != ".." {
                out.push(RemoteEntry { name: i.name, is_dir, size: i.size as u64, modified: i.time });
            }
        }
        Ok(out)
    }
    fn pull(&self, path: &str, out: &mut dyn Write) -> Result<()> {
        self.dev.pull(path, out).map_err(e)
    }
    fn push(&self, input: &mut dyn Read, path: &str) -> Result<()> {
        self.dev.push(input, path).map_err(e)
    }
    fn mkdir_p(&self, path: &str) -> Result<()> {
        let quoted = format!("mkdir -p '{}'", path.replace('\'', "'\\''"));
        self.dev.shell_command(&quoted, None, None).map_err(e)?;
        Ok(())
    }
}
