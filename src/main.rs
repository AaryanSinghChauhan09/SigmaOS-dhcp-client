// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
use std::env;
use std::fs;
use std::path::PathBuf;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/dhcp.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/dhcp.json"))
}

fn load() -> sigmaos_dhcp_client::DhcpConfig {
    let path = state_path();
    if path.exists() {
        sigmaos_dhcp_client::DhcpConfig::from_json(&fs::read_to_string(&path).unwrap_or_default())
            .unwrap_or_default()
    } else {
        sigmaos_dhcp_client::DhcpConfig::new()
    }
}

fn save(cfg: &sigmaos_dhcp_client::DhcpConfig) -> Result<(), Box<dyn std::error::Error>> {
    let path = state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, cfg.to_json()?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sigmaos-dhcp-client <command>\ncommands: add list enable disable path");
        return Ok(());
    }
    match args[0].as_str() {
        "add" => {
            if args.len() < 5 {
                return Err(
                    "usage: sigmaos-dhcp-client add <ip> <mac> <hostname> <expires>".into(),
                );
            }
            let mut cfg = load();
            cfg.add_lease(sigmaos_dhcp_client::DhcpLease {
                ip: args[1].clone(),
                mac: args[2].clone(),
                hostname: args[3].clone(),
                expires: args[4].parse().unwrap_or(0),
            })?;
            save(&cfg)?;
            println!("lease '{}' added", args[1]);
        }
        "list" => {
            for lease in load().list_leases() {
                println!("{}: {} ({})", lease.ip, lease.hostname, lease.mac);
            }
        }
        "enable" => {
            let mut cfg = load();
            cfg.enabled = true;
            save(&cfg)?;
            println!("dhcp enabled");
        }
        "disable" => {
            let mut cfg = load();
            cfg.enabled = false;
            save(&cfg)?;
            println!("dhcp disabled");
        }
        "path" => println!("{}", state_path().display()),
        _ => return Err(format!("unknown command: {}", args[0]).into()),
    }
    Ok(())
}
