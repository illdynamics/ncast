//! Ncast interface/route enumeration, endpoint parsing and DNS-SD advertisement.
//!
//! Discovery is untrusted: resolving an address never grants trust or
//! permission. The caller must still authenticate the peer and obtain explicit
//! local consent before any media.
#![forbid(unsafe_code)]

use getifaddrs::{getifaddrs, InterfaceFlags};
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

pub const SERVICE_TYPE: &str = "_ncast._tcp.local.";

#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    #[error("interface enumeration failed: {0}")]
    Interface(#[from] std::io::Error),
    #[error("mDNS service error: {0}")]
    Mdns(String),
    #[error("invalid endpoint: {0}")]
    Endpoint(String),
    #[error("no addresses resolved for host")]
    NoAddresses,
}

pub type Result<T> = std::result::Result<T, DiscoveryError>;

/// One address-bearing network interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceInfo {
    pub name: String,
    pub index: Option<u32>,
    pub addr: IpAddr,
    pub netmask: Option<IpAddr>,
    pub flags: InterfaceFlags,
}

/// Enumerate interfaces and their addresses.
pub fn enumerate_interfaces() -> Result<Vec<InterfaceInfo>> {
    let mut out = Vec::new();
    for iface in getifaddrs()? {
        if let Some(ip) = iface.address.ip_addr() {
            out.push(InterfaceInfo {
                name: iface.name.clone(),
                index: iface.index,
                addr: ip,
                netmask: iface.address.netmask(),
                flags: iface.flags,
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CandidatePolicy {
    #[allow(dead_code)]
    pub allow_loopback: bool,
    #[allow(dead_code)]
    pub allow_link_local: bool,
    #[allow(dead_code)]
    pub allow_unspecified: bool,
}

/// Select usable candidates without trusting them for authorization.
pub fn candidate_ips(policy: CandidatePolicy) -> Result<Vec<IpAddr>> {
    let mut out = Vec::new();
    for iface in enumerate_interfaces()? {
        let ip = iface.addr;
        if !iface.flags.contains(InterfaceFlags::UP)
            || !iface.flags.contains(InterfaceFlags::RUNNING)
        {
            continue;
        }
        if is_loopback(ip) && !policy.allow_loopback {
            continue;
        }
        if is_link_local(ip) && !policy.allow_link_local {
            continue;
        }
        if is_unspecified(ip) && !policy.allow_unspecified {
            continue;
        }
        if !out.contains(&ip) {
            out.push(ip);
        }
    }
    Ok(out)
}

pub fn is_loopback(ip: IpAddr) -> bool {
    ip.is_loopback()
}

pub fn is_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    }
}

pub fn is_unspecified(ip: IpAddr) -> bool {
    ip.is_unspecified()
}

pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// A manual host/IP endpoint (IPv4 or bracketed IPv6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
}

impl Endpoint {
    pub fn parse(s: &str) -> Result<Self> {
        if s.trim().is_empty() || s.contains(' ') || s.contains('/') {
            return Err(DiscoveryError::Endpoint(s.to_owned()));
        }
        if let Some(rest) = s.strip_prefix('[') {
            let (host, tail) = rest
                .split_once(']')
                .ok_or(DiscoveryError::Endpoint(s.to_owned()))?;
            let port = tail
                .strip_prefix(':')
                .ok_or(DiscoveryError::Endpoint(s.to_owned()))?;
            return Ok(Self {
                host: host.to_owned(),
                port: parse_port(port)?,
            });
        }
        let (host, port) = s
            .rsplit_once(':')
            .ok_or(DiscoveryError::Endpoint(s.to_owned()))?;
        if host.is_empty() || host.contains(':') {
            return Err(DiscoveryError::Endpoint(s.to_owned()));
        }
        Ok(Self {
            host: host.to_owned(),
            port: parse_port(port)?,
        })
    }

    pub fn resolve(&self) -> Result<Vec<SocketAddr>> {
        let addrs: Vec<SocketAddr> = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|_| DiscoveryError::NoAddresses)?
            .collect();
        if addrs.is_empty() {
            return Err(DiscoveryError::NoAddresses);
        }
        Ok(addrs)
    }
}

fn parse_port(s: &str) -> Result<u16> {
    let port: u16 = s
        .parse()
        .map_err(|_| DiscoveryError::Endpoint(s.to_owned()))?;
    if port == 0 {
        return Err(DiscoveryError::Endpoint(
            "port 0 is not a service endpoint".into(),
        ));
    }
    Ok(port)
}

/// DNS-SD advertisement for `_ncast._tcp.local.`. Only the explicitly supplied
/// interface addresses are advertised. TXT metadata contains no secrets.
pub struct Advertiser {
    daemon: ServiceDaemon,
    fullname: Option<String>,
}

impl Advertiser {
    pub fn new() -> Result<Self> {
        let daemon = ServiceDaemon::new().map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
        // Unscoped legacy constructor. New application code should use scoped().
        Ok(Self {
            daemon,
            fullname: None,
        })
    }

    /// Advertise only on the interface owning the selected address.
    pub fn scoped(address: IpAddr) -> Result<Self> {
        let daemon = scoped_daemon(address)?;
        Ok(Self {
            daemon,
            fullname: None,
        })
    }

    pub fn register(
        &mut self,
        instance: &str,
        host: &str,
        port: u16,
        addrs: &[IpAddr],
        properties: &[(&str, &str)],
    ) -> Result<()> {
        if self.fullname.is_some() {
            return Err(DiscoveryError::Mdns("already registered".into()));
        }
        let hostname = format!("{}.local.", host.trim_end_matches(".local."));
        let addrs = addrs
            .iter()
            .map(|ip| ip.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            instance,
            &hostname,
            addrs.as_str(),
            port,
            properties,
        )
        .map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
        self.fullname = Some(info.get_fullname().to_string());
        self.daemon
            .register(info)
            .map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
        Ok(())
    }

    pub fn unregister(&mut self) -> Result<()> {
        if let Some(fullname) = self.fullname.take() {
            let receiver = self
                .daemon
                .unregister(&fullname)
                .map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
            // Drain the result channel so unregistration completes deterministically.
            while receiver.recv().is_ok() {}
        }
        let receiver = self
            .daemon
            .shutdown()
            .map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
        while receiver.recv().is_ok() {}
        Ok(())
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        let _ = self.daemon.shutdown();
    }
}

/// Discovery data is an unverified hint; the session must verify the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredReceiver {
    pub name: String,
    pub endpoint: SocketAddr,
    pub fingerprint: String,
}

fn scoped_daemon(address: IpAddr) -> Result<ServiceDaemon> {
    if !enumerate_interfaces()?.iter().any(|i| i.addr == address) {
        return Err(DiscoveryError::Endpoint(
            "selected address is not local".into(),
        ));
    }
    let daemon = ServiceDaemon::new().map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
    if let Err(error) = daemon
        .disable_interface(IfKind::All)
        .and_then(|_| daemon.enable_interface(IfKind::Addr(address)))
    {
        let _ = daemon.shutdown();
        return Err(DiscoveryError::Mdns(error.to_string()));
    }
    Ok(daemon)
}

/// Bounded, explicitly initiated discovery on a selected interface.
pub fn discover_receivers(
    address: IpAddr,
    timeout: std::time::Duration,
) -> Result<Vec<DiscoveredReceiver>> {
    let daemon = scoped_daemon(address)?;
    let result = (|| {
        let events = daemon
            .browse(SERVICE_TYPE)
            .map_err(|e| DiscoveryError::Mdns(e.to_string()))?;
        let deadline = std::time::Instant::now() + timeout.min(std::time::Duration::from_secs(5));
        let mut found = std::collections::BTreeMap::new();
        while let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) {
            match events.recv_timeout(remaining) {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let Some(fp) = info.get_property_val_str("fp") else {
                        continue;
                    };
                    if fp.len() != 64
                        || !fp.bytes().all(|b| b.is_ascii_hexdigit())
                        || info.get_port() == 0
                    {
                        continue;
                    }
                    for scoped in info.get_addresses() {
                        let ip = scoped.to_ip_addr();
                        if ip.is_ipv4() != address.is_ipv4()
                            || ip == address
                            || ip.is_loopback()
                            || ip.is_unspecified()
                            || ip.is_multicast()
                            || is_link_local(ip)
                        {
                            continue;
                        }
                        let endpoint = SocketAddr::new(ip, info.get_port());
                        let fingerprint = fp.to_ascii_lowercase();
                        if found.len() < 128 {
                            found.insert(
                                (info.get_fullname().to_owned(), endpoint),
                                DiscoveredReceiver {
                                    name: info.get_fullname().to_owned(),
                                    endpoint,
                                    fingerprint,
                                },
                            );
                        }
                    }
                }
                Ok(ServiceEvent::ServiceRemoved(_, name)) => {
                    found.retain(|(fullname, _), _| fullname != &name);
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let _ = daemon.stop_browse(SERVICE_TYPE);
        Ok(found.into_values().collect())
    })();
    let _ = daemon.shutdown();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_ipv4() {
        let e = Endpoint::parse("192.168.1.20:47878").unwrap();
        assert_eq!(e.host, "192.168.1.20");
        assert_eq!(e.port, 47878);
    }

    #[test]
    fn endpoint_ipv6_bracketed() {
        let e = Endpoint::parse("[2001:db8::1]:47878").unwrap();
        assert_eq!(e.host, "2001:db8::1");
        assert_eq!(e.port, 47878);
    }

    #[test]
    fn endpoint_rejects_unsafe() {
        for bad in ["http://evil", "a:0", "[::1]", "a b:1", "a/b:1"] {
            assert!(Endpoint::parse(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn ip_classifications() {
        use std::net::{Ipv4Addr, Ipv6Addr};
        assert!(is_loopback(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(is_private(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(is_link_local(IpAddr::V6(Ipv6Addr::new(
            0xfe80, 0, 0, 0, 0, 0, 0, 1
        ))));
        assert!(is_unspecified(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));
    }

    #[test]
    fn candidate_defaults_exclude_loopback() {
        let policy = CandidatePolicy::default();
        let ips = candidate_ips(policy).unwrap();
        assert!(!ips.iter().any(|ip| is_loopback(*ip)));
    }
}
