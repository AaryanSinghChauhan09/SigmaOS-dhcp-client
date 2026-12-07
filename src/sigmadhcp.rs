// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 SigmaOS Contributors

//! SigmaDHCP - System DHCP Client
//!
//! SigmaDHCP provides system DHCP client functionality for SigmaOS, SigmaOS-native component

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

/// DHCP state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhcpState {
    /// Initializing
    Initializing,
    /// Selecting
    Selecting,
    /// Requesting
    Requesting,
    /// Bound
    Bound,
    /// Renewing
    Renewing,
    /// Rebinding
    Rebinding,
}

impl fmt::Display for DhcpState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DhcpState::Initializing => write!(f, "initializing"),
            DhcpState::Selecting => write!(f, "selecting"),
            DhcpState::Requesting => write!(f, "requesting"),
            DhcpState::Bound => write!(f, "bound"),
            DhcpState::Renewing => write!(f, "renewing"),
            DhcpState::Rebinding => write!(f, "rebinding"),
        }
    }
}

/// DHCP lease
#[derive(Debug, Clone)]
pub struct DhcpLease {
    /// Interface name
    pub interface: String,
    /// IP address
    pub ip_address: String,
    /// Subnet mask
    pub subnet_mask: String,
    /// Gateway
    pub gateway: String,
    /// DNS servers
    pub dns_servers: Vec<String>,
    /// Lease time in seconds
    pub lease_time: u32,
    /// State
    pub state: DhcpState,
}

impl DhcpLease {
    /// Create a new DHCP lease
    pub fn new(
        interface: String,
        ip_address: String,
        subnet_mask: String,
        gateway: String,
    ) -> Self {
        Self {
            interface,
            ip_address,
            subnet_mask,
            gateway,
            dns_servers: Vec::new(),
            lease_time: 0,
            state: DhcpState::Initializing,
        }
    }

    /// Set DNS servers
    pub fn with_dns_servers(mut self, dns_servers: Vec<String>) -> Self {
        self.dns_servers = dns_servers;
        self
    }

    /// Set lease time
    pub fn with_lease_time(mut self, lease_time: u32) -> Self {
        self.lease_time = lease_time;
        self
    }

    /// Set state
    pub fn with_state(mut self, state: DhcpState) -> Self {
        self.state = state;
        self
    }
}

/// SigmaDHCP - System DHCP Client
pub struct SigmaDHCP {
    /// DHCP leases (interface -> lease)
    leases: BTreeMap<String, DhcpLease>,
    /// Running state
    running: bool,
    /// Lease counter
    lease_counter: u32,
}

impl SigmaDHCP {
    /// Create a new SigmaDHCP instance
    pub fn new() -> Self {
        Self {
            leases: BTreeMap::new(),
            running: false,
            lease_counter: 0,
        }
    }

    /// Start the DHCP client
    pub fn start(&mut self) {
        self.running = true;
    }

    /// Stop the DHCP client
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Check if the client is running
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Add a DHCP lease
    pub fn add_lease(&mut self, lease: DhcpLease) -> Result<(), String> {
        if self.leases.contains_key(&lease.interface) {
            return Err(format!(
                "Lease for interface '{}' already exists",
                lease.interface
            ));
        }

        self.leases.insert(lease.interface.clone(), lease);
        self.lease_counter += 1;
        Ok(())
    }

    /// Remove a DHCP lease
    pub fn remove_lease(&mut self, interface: &str) -> Result<(), String> {
        if self.leases.remove(interface).is_none() {
            return Err(format!("Lease for interface '{}' not found", interface));
        }
        Ok(())
    }

    /// Request a DHCP lease via a real BOOTP/DHCP exchange
    /// (DISCOVER -> OFFER -> REQUEST -> ACK over UDP broadcast).
    ///
    /// Creates the lease entry if absent; on success the entry is
    /// populated with the offered address, gateway, DNS servers, and
    /// lease time and moved to `Bound`. On failure the entry is left
    /// in `Initializing` and the error is returned.
    pub fn request_lease(&mut self, interface: &str) -> Result<(), String> {
        if !self.running {
            return Err("SigmaDHCP not running".to_string());
        }

        self.leases.entry(interface.to_string()).or_insert_with(|| {
            DhcpLease::new(
                interface.to_string(),
                String::new(),
                String::new(),
                String::new(),
            )
        });

        self.leases.get_mut(interface).unwrap().state = DhcpState::Requesting;

        match self.dhcp_handshake(interface, None, None) {
            Ok(lease_fields) => {
                let lease = self.leases.get_mut(interface).unwrap();
                lease.ip_address = lease_fields.0;
                lease.subnet_mask = lease_fields.1;
                lease.gateway = lease_fields.2;
                lease.dns_servers = lease_fields.3;
                lease.lease_time = lease_fields.4;
                lease.state = DhcpState::Bound;
                Ok(())
            }
            Err(e) => {
                if let Some(lease) = self.leases.get_mut(interface) {
                    lease.state = DhcpState::Initializing;
                }
                Err(e)
            }
        }
    }

    /// Release the lease: send DHCPRELEASE to the server, then reset
    /// the entry to `Initializing`.
    pub fn release_lease(&mut self, interface: &str) -> Result<(), String> {
        if !self.running {
            return Err("SigmaDHCP not running".to_string());
        }
        let lease = self
            .leases
            .get(interface)
            .ok_or_else(|| format!("Lease for interface '{interface}' not found"))?
            .clone();

        if lease.state == DhcpState::Bound {
            // DHCPRELEASE is a single fire-and-forget message.
            let _ = dhcp_exchange(
                interface,
                DHCP_MSG_RELEASE,
                parse_ipv4(&lease.ip_address),
                None,
                1,
            );
        }

        let lease = self.leases.get_mut(interface).unwrap();
        lease.state = DhcpState::Initializing;
        lease.ip_address.clear();
        lease.subnet_mask.clear();
        lease.gateway.clear();
        lease.dns_servers.clear();
        lease.lease_time = 0;
        Ok(())
    }

    /// Renew the lease by re-running the handshake with the current
    /// address as the requested IP.
    pub fn renew_lease(&mut self, interface: &str) -> Result<(), String> {
        if !self.running {
            return Err("SigmaDHCP not running".to_string());
        }
        let current_ip = self
            .leases
            .get(interface)
            .map(|l| l.ip_address.clone())
            .unwrap_or_default();
        let requested = parse_ipv4(&current_ip);

        self.leases
            .get_mut(interface)
            .ok_or_else(|| format!("Lease for interface '{interface}' not found"))?
            .state = DhcpState::Renewing;

        match self.dhcp_handshake(interface, requested, None) {
            Ok(fields) => {
                let lease = self.leases.get_mut(interface).unwrap();
                lease.ip_address = fields.0;
                lease.subnet_mask = fields.1;
                lease.gateway = fields.2;
                lease.dns_servers = fields.3;
                lease.lease_time = fields.4;
                lease.state = DhcpState::Bound;
                Ok(())
            }
            Err(e) => {
                if let Some(lease) = self.leases.get_mut(interface) {
                    lease.state = DhcpState::Rebinding;
                }
                Err(e)
            }
        }
    }

    /// Full DISCOVER/OFFER/REQUEST/ACK (or RELEASE) exchange.
    /// Returns (ip, subnet, gateway, dns, lease_time).
    fn dhcp_handshake(
        &self,
        interface: &str,
        requested_ip: Option<[u8; 4]>,
        _server_hint: Option<[u8; 4]>,
    ) -> Result<(String, String, String, Vec<String>, u32), String> {
        // DISCOVER -> OFFER
        let offer = dhcp_exchange(interface, DHCP_MSG_DISCOVER, None, None, 3)?;
        if offer.msg_type != DHCP_MSG_OFFER {
            return Err(format!("expected OFFER, got msg type {}", offer.msg_type));
        }
        let offered_ip = offer.offered_ip;

        // REQUEST (with requested IP + server id) -> ACK. When the
        // caller asked for a specific address (renewal), prefer it
        // over the freshly offered one.
        let want = requested_ip.unwrap_or(offered_ip);
        let ack = dhcp_exchange(interface, DHCP_MSG_REQUEST, Some(want), offer.server_id, 3)?;
        if ack.msg_type == DHCP_MSG_NAK {
            return Err("DHCPNAK received".to_string());
        }
        if ack.msg_type != DHCP_MSG_ACK {
            return Err(format!("expected ACK, got msg type {}", ack.msg_type));
        }

        let dns: Vec<String> = ack.dns_servers.iter().map(|d| ip4(*d)).collect();
        let subnet = ack
            .subnet_mask
            .map(ip4)
            .unwrap_or_else(|| "255.255.255.0".to_string());
        let gateway = ack.router.map(ip4).unwrap_or_default();
        Ok((
            ip4(ack.offered_ip),
            subnet,
            gateway,
            dns,
            ack.lease_time.unwrap_or(3600),
        ))
    }

    /// Get a DHCP lease
    pub fn get_lease(&self, interface: &str) -> Option<&DhcpLease> {
        self.leases.get(interface)
    }

    /// List all leases
    pub fn list_leases(&self) -> Vec<&DhcpLease> {
        self.leases.values().collect()
    }

    /// List bound leases
    pub fn list_bound_leases(&self) -> Vec<&DhcpLease> {
        self.leases
            .values()
            .filter(|l| l.state == DhcpState::Bound)
            .collect()
    }

    /// Get lease count
    pub fn lease_count(&self) -> usize {
        self.leases.len()
    }

    /// Get DHCP client statistics
    pub fn dhcp_stats(&self) -> BTreeMap<String, String> {
        let mut stats = BTreeMap::new();
        stats.insert("total_leases".to_string(), self.lease_count().to_string());
        stats.insert(
            "bound_leases".to_string(),
            self.list_bound_leases().len().to_string(),
        );
        stats.insert("running".to_string(), self.running.to_string());
        stats
    }
}

impl Default for SigmaDHCP {
    fn default() -> Self {
        Self::new()
    }
}

static SIGMADHCP_INSTANCE: std::sync::OnceLock<std::sync::Mutex<SigmaDHCP>> =
    std::sync::OnceLock::new();

/// Initialize the global SigmaDHCP instance
pub fn init_sigmadhcp() {
    let _ = SIGMADHCP_INSTANCE.set(std::sync::Mutex::new(SigmaDHCP::new()));
}

/// Get the global SigmaDHCP instance
pub fn get_sigmadhcp() -> std::sync::MutexGuard<'static, SigmaDHCP> {
    SIGMADHCP_INSTANCE
        .get()
        .expect("SigmaDHCP not initialized")
        .lock()
        .expect("SigmaDHCP lock poisoned")
}

/// Convenience function to request a DHCP lease
pub fn request_dhcp_lease(interface: &str) -> Result<(), String> {
    get_sigmadhcp().request_lease(interface)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dhcp_state_display() {
        assert_eq!(DhcpState::Initializing.to_string(), "initializing");
        assert_eq!(DhcpState::Bound.to_string(), "bound");
    }

    #[test]
    fn test_dhcp_lease() {
        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        )
        .with_dns_servers(vec!["8.8.8.8".to_string()])
        .with_lease_time(3600)
        .with_state(DhcpState::Bound);

        assert_eq!(lease.interface, "eth0");
        assert_eq!(lease.lease_time, 3600);
        assert_eq!(lease.state, DhcpState::Bound);
    }

    #[test]
    fn test_sigmadhcp() {
        let mut dhcp = SigmaDHCP::new();
        assert!(!dhcp.is_running());
        dhcp.start();
        assert!(dhcp.is_running());
        dhcp.stop();
        assert!(!dhcp.is_running());
    }

    #[test]
    fn test_sigmadhcp_add_lease() {
        let mut dhcp = SigmaDHCP::new();

        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        );

        assert!(dhcp.add_lease(lease).is_ok());
        assert_eq!(dhcp.lease_count(), 1);
    }

    #[test]
    fn test_sigmadhcp_request_lease() {
        let mut dhcp = SigmaDHCP::new();
        dhcp.start();

        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        );

        dhcp.add_lease(lease).unwrap();
        // No such interface: MAC lookup fails before any network I/O.
        let lease2 = DhcpLease::new(
            "no0".to_string(),
            String::new(),
            String::new(),
            String::new(),
        );
        dhcp.add_lease(lease2).unwrap();
        assert!(dhcp.request_lease("no0").is_err());
        assert_eq!(
            dhcp.get_lease("no0").unwrap().state,
            DhcpState::Initializing
        );
    }

    #[test]
    fn test_sigmadhcp_renew_lease() {
        let mut dhcp = SigmaDHCP::new();
        dhcp.start();

        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        );

        dhcp.add_lease(lease).unwrap();
        // Nonexistent interface fails fast at MAC lookup.
        dhcp.add_lease(DhcpLease::new(
            "no0".to_string(),
            String::new(),
            String::new(),
            String::new(),
        ))
        .unwrap();
        assert!(dhcp.renew_lease("no0").is_err());
    }

    #[test]
    fn test_sigmadhcp_list_bound_leases() {
        let mut dhcp = SigmaDHCP::new();

        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        )
        .with_state(DhcpState::Bound);

        dhcp.add_lease(lease).unwrap();

        let bound = dhcp.list_bound_leases();
        assert_eq!(bound.len(), 1);
    }

    #[test]
    fn test_sigmadhcp_stats() {
        let mut dhcp = SigmaDHCP::new();

        let lease = DhcpLease::new(
            "eth0".to_string(),
            "192.168.1.100".to_string(),
            "255.255.255.0".to_string(),
            "192.168.1.1".to_string(),
        )
        .with_state(DhcpState::Bound);

        dhcp.add_lease(lease).unwrap();

        let stats = dhcp.dhcp_stats();
        assert_eq!(stats.get("total_leases"), Some(&"1".to_string()));
        assert_eq!(stats.get("bound_leases"), Some(&"1".to_string()));
    }

    #[test]
    fn test_dhcp_packet_roundtrip() {
        let mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
        let pkt = build_packet(0xAABBCCDD, mac, DHCP_MSG_OFFER, "testhost", None, None);
        assert!(pkt.len() > 240);
        assert_eq!(&pkt[236..240], &DHCP_MAGIC_COOKIE);

        // Build a fake OFFER reply by patching msg type and yiaddr.
        let mut reply = pkt.clone();
        reply[0] = 2; // BOOTREPLY
        reply[16..20].copy_from_slice(&[192, 168, 1, 50]);
        // Find option 53 in our own packet? Our packet is a request;
        // instead hand-craft a minimal reply.
        let mut r = vec![0u8; 240];
        r[0] = 2;
        r[1] = 1;
        r[2] = 6;
        r[4..8].copy_from_slice(&0xAABBCCDDu32.to_be_bytes());
        r[16..20].copy_from_slice(&[10, 0, 0, 7]);
        r[236..240].copy_from_slice(&DHCP_MAGIC_COOKIE);
        // options: msg type OFFER(2), server id, subnet, router, dns, lease, end
        let opts: &[u8] = &[
            53, 1, 2, 54, 4, 10, 0, 0, 1, 1, 4, 255, 255, 255, 0, 3, 4, 10, 0, 0, 1, 6, 8, 10, 0,
            0, 1, 10, 0, 0, 2, 51, 4, 0, 0, 0, 60, 255,
        ];
        r.extend_from_slice(opts);
        let parsed = parse_reply(&r, 0xAABBCCDD).expect("parse failed");
        assert_eq!(parsed.msg_type, DHCP_MSG_OFFER);
        assert_eq!(parsed.offered_ip, [10, 0, 0, 7]);
        assert_eq!(parsed.server_id, Some([10, 0, 0, 1]));
        assert_eq!(parsed.subnet_mask, Some([255, 255, 255, 0]));
        assert_eq!(parsed.router, Some([10, 0, 0, 1]));
        assert_eq!(parsed.dns_servers.len(), 2);
        assert_eq!(parsed.lease_time, Some(60));

        // Wrong xid must be rejected.
        assert!(parse_reply(&r, 0xDEADBEEF).is_none());
        let _ = reply;
    }

    #[test]
    fn test_parse_ipv4() {
        assert_eq!(parse_ipv4("192.168.1.1"), Some([192, 168, 1, 1]));
        assert_eq!(parse_ipv4("bad"), None);
        assert_eq!(parse_ipv4("1.2.3.256"), None);
    }

    #[test]
    fn test_request_dhcp_lease_convenience() {
        init_sigmadhcp();

        {
            let mut dhcp = get_sigmadhcp();
            dhcp.start();

            let lease = DhcpLease::new(
                "eth0".to_string(),
                "192.168.1.100".to_string(),
                "255.255.255.0".to_string(),
                "192.168.1.1".to_string(),
            );

            dhcp.add_lease(lease).unwrap();
        }

        let result = request_dhcp_lease("no0");
        assert!(result.is_err());
    }
}

// ---------------------------------------------------------------------------
// Real BOOTP/DHCP client (RFC 2131) over UDP broadcast
// ---------------------------------------------------------------------------

const DHCP_SERVER_PORT: u16 = 67;
const DHCP_CLIENT_PORT: u16 = 68;
const DHCP_MAGIC_COOKIE: [u8; 4] = [0x63, 0x82, 0x53, 0x63];
const DHCP_OPT_PAD: u8 = 0;
const DHCP_OPT_SUBNET: u8 = 1;
const DHCP_OPT_ROUTER: u8 = 3;
const DHCP_OPT_DNS: u8 = 6;
const DHCP_OPT_HOSTNAME: u8 = 12;
const DHCP_OPT_MSG_TYPE: u8 = 53;
const DHCP_OPT_LEASE_TIME: u8 = 51;
const DHCP_OPT_SERVER_ID: u8 = 54;
const DHCP_OPT_PARAM_REQ: u8 = 55;
const DHCP_OPT_END: u8 = 255;
const DHCP_MSG_DISCOVER: u8 = 1;
const DHCP_MSG_OFFER: u8 = 2;
const DHCP_MSG_REQUEST: u8 = 3;
const DHCP_MSG_ACK: u8 = 5;
const DHCP_MSG_NAK: u8 = 6;
const DHCP_MSG_RELEASE: u8 = 7;

/// Parsed fields extracted from a DHCP reply.
#[derive(Debug, Clone, Default)]
pub struct DhcpReply {
    pub msg_type: u8,
    pub offered_ip: [u8; 4],
    pub server_id: Option<[u8; 4]>,
    pub subnet_mask: Option<[u8; 4]>,
    pub router: Option<[u8; 4]>,
    pub dns_servers: Vec<[u8; 4]>,
    pub hostname: Option<String>,
    pub lease_time: Option<u32>,
}

fn ip4(b: [u8; 4]) -> String {
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

/// Read the interface's MAC address from sysfs.
fn iface_mac(interface: &str) -> Result<[u8; 6], String> {
    let text = std::fs::read_to_string(format!("/sys/class/net/{interface}/address"))
        .map_err(|e| format!("cannot read MAC for {interface}: {e}"))?;
    let mut mac = [0u8; 6];
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() != 6 {
        return Err(format!("invalid MAC '{text}' for {interface}"));
    }
    for (i, p) in parts.iter().enumerate() {
        mac[i] = u8::from_str_radix(p, 16)
            .map_err(|_| format!("invalid MAC '{text}' for {interface}"))?;
    }
    Ok(mac)
}

/// Build a 300-byte BOOTP/DHCP packet (236 fixed + options + padding
/// to the minimum Ethernet payload-friendly size is unnecessary; the
/// UDP layer handles sizing).
fn build_packet(
    xid: u32,
    mac: [u8; 6],
    msg_type: u8,
    hostname: &str,
    requested_ip: Option<[u8; 4]>,
    server_id: Option<[u8; 4]>,
) -> Vec<u8> {
    let mut p = vec![0u8; 240];
    p[0] = 1; // BOOTREQUEST
    p[1] = 1; // Ethernet
    p[2] = 6; // MAC length
              // xid at 4..8
    p[4..8].copy_from_slice(&xid.to_be_bytes());
    p[10] = 0x80; // flags: broadcast reply wanted
                  // chaddr at 28..34
    p[28..34].copy_from_slice(&mac);
    p[236..240].copy_from_slice(&DHCP_MAGIC_COOKIE);

    let mut opts = Vec::new();
    // Client identifier (option 61): htype 1 + MAC.
    opts.push(61);
    opts.push(7);
    opts.push(1);
    opts.extend_from_slice(&mac);
    // Vendor class (option 60).
    let vc = b"SigmaDHCP";
    opts.push(60);
    opts.push(vc.len() as u8);
    opts.extend_from_slice(vc);
    if !hostname.is_empty() {
        opts.push(DHCP_OPT_HOSTNAME);
        opts.push(hostname.len().min(64) as u8);
        opts.extend_from_slice(&hostname.as_bytes()[..hostname.len().min(64)]);
    }
    if let Some(ip) = requested_ip {
        opts.push(50); // requested IP address
        opts.push(4);
        opts.extend_from_slice(&ip);
    }
    if let Some(sid) = server_id {
        opts.push(DHCP_OPT_SERVER_ID);
        opts.push(4);
        opts.extend_from_slice(&sid);
    }
    // Standard parameter request list.
    opts.push(DHCP_OPT_PARAM_REQ);
    opts.push(7);
    opts.extend_from_slice(&[1, 3, 6, 15, 51, 54, 58]);
    opts.push(DHCP_OPT_MSG_TYPE);
    opts.push(1);
    opts.push(msg_type);
    opts.push(DHCP_OPT_END);

    p.extend_from_slice(&opts);
    p
}

/// Parse a DHCP reply packet into `DhcpReply`.
fn parse_reply(pkt: &[u8], xid: u32) -> Option<DhcpReply> {
    if pkt.len() < 240 + 4 {
        return None;
    }
    if pkt[0] != 2 {
        return None; // not BOOTREPLY
    }
    if u32::from_be_bytes(pkt[4..8].try_into().ok()?) != xid {
        return None;
    }
    if pkt[236..240] != DHCP_MAGIC_COOKIE {
        return None;
    }
    // yiaddr at 16..20
    let mut offered_ip = [0u8; 4];
    offered_ip.copy_from_slice(&pkt[16..20]);

    let mut reply = DhcpReply {
        msg_type: 0,
        offered_ip,
        ..Default::default()
    };

    // Walk options TLVs.
    let mut i = 240;
    while i < pkt.len() {
        let code = pkt[i];
        i += 1;
        if code == DHCP_OPT_PAD {
            continue;
        }
        if code == DHCP_OPT_END {
            break;
        }
        if i >= pkt.len() {
            break;
        }
        let len = pkt[i] as usize;
        i += 1;
        if i + len > pkt.len() {
            break;
        }
        let val = &pkt[i..i + len];
        i += len;
        match code {
            DHCP_OPT_MSG_TYPE if len == 1 => reply.msg_type = val[0],
            DHCP_OPT_SUBNET if len == 4 => {
                reply.subnet_mask = Some(val.try_into().ok()?);
            }
            DHCP_OPT_ROUTER if len == 4 => reply.router = Some(val.try_into().ok()?),
            DHCP_OPT_DNS if len >= 4 => {
                for chunk in val.chunks(4) {
                    if chunk.len() == 4 {
                        reply.dns_servers.push(chunk.try_into().ok()?);
                    }
                }
            }
            DHCP_OPT_SERVER_ID if len == 4 => {
                reply.server_id = Some(val.try_into().ok()?);
            }
            DHCP_OPT_LEASE_TIME if len == 4 => {
                reply.lease_time = Some(u32::from_be_bytes(val.try_into().ok()?));
            }
            DHCP_OPT_HOSTNAME => {
                reply.hostname = Some(String::from_utf8_lossy(val).into_owned());
            }
            _ => {}
        }
    }
    Some(reply)
}

/// Perform one DHCP message exchange and return the parsed reply.
/// Retries up to `attempts` times waiting `timeout` per attempt.
fn dhcp_exchange(
    interface: &str,
    msg_type: u8,
    requested_ip: Option<[u8; 4]>,
    server_id: Option<[u8; 4]>,
    attempts: u32,
) -> Result<DhcpReply, String> {
    let mac = iface_mac(interface)?;
    let hostname = std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let xid: u32 = {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        (n ^ (n >> 32)) as u32
    };

    // socket2 for SO_BROADCAST/SO_REUSEADDR, then convert to std
    // UdpSocket for ordinary send/recv.
    let sock2 = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )
    .map_err(|e| format!("socket: {e}"))?;
    sock2
        .set_reuse_address(true)
        .map_err(|e| format!("reuseaddr: {e}"))?;
    sock2
        .set_broadcast(true)
        .map_err(|e| format!("broadcast: {e}"))?;
    sock2
        .bind(&socket2::SockAddr::from(std::net::SocketAddr::from((
            [0, 0, 0, 0],
            DHCP_CLIENT_PORT,
        ))))
        .map_err(|e| format!("bind :{DHCP_CLIENT_PORT}: {e}"))?;
    let sock: std::net::UdpSocket = sock2.into();
    sock.set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .map_err(|e| format!("timeout: {e}"))?;
    sock.set_write_timeout(Some(std::time::Duration::from_secs(3)))
        .map_err(|e| format!("timeout: {e}"))?;

    let pkt = build_packet(xid, mac, msg_type, &hostname, requested_ip, server_id);
    let dest = std::net::SocketAddr::from(([255, 255, 255, 255], DHCP_SERVER_PORT));

    let mut last_err = String::from("no reply");
    for _ in 0..attempts {
        if let Err(e) = sock.send_to(&pkt, dest) {
            last_err = format!("send: {e}");
            continue;
        }
        let mut buf = [0u8; 1500];
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => {
                if let Some(reply) = parse_reply(&buf[..n], xid) {
                    if reply.msg_type != 0 {
                        return Ok(reply);
                    }
                }
                last_err = "malformed reply".to_string();
            }
            Err(e) => last_err = format!("recv: {e}"),
        }
    }
    Err(last_err)
}

/// Parse "a.b.c.d" into octets; returns None on failure.
fn parse_ipv4(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        out[i] = p.parse().ok()?;
    }
    Some(out)
}
