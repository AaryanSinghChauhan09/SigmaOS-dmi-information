#![forbid(unsafe_code)]
//! SigmaOS-dmi-information — DMI/SMBIOS information CLI.
//!
//! Commands:
//!   dmi info            — key fields summary
//!   dmi all             — every readable field
//!   dmi get <field>     — one field (e.g. product_name, bios_date)
//!   dmi raw             — raw dump incl. unreadable markers
//!   dmi stats           — readable/unreadable counts
//!
//! Source: /sys/class/dmi/id (override with SIGMAOS_DMI_ROOT).

use std::process::ExitCode;

use dmi_information::system_info;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-dmi-information: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-dmi-information <command>\n\
         \n\
         commands:\n\
         \x20 info\n\
         \x20 all\n\
         \x20 get <field>\n\
         \x20 raw\n\
         \x20 stats";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let Some((cmd, rest)) = args.split_first() else {
        usage();
    };
    let info = match system_info() {
        Ok(i) => i,
        Err(e) => return fail(format!("cannot read DMI info: {e}")),
    };
    if info.fields.is_empty() {
        return fail("no DMI data (not a DMI/SMBIOS system or restricted)");
    }
    match cmd.as_str() {
        "info" => {
            let show = |label: &str, v: Option<&str>| {
                if let Some(v) = v {
                    println!("{label:<16} {v}");
                }
            };
            show("System Vendor", info.sys_vendor());
            show("Product Name", info.product_name());
            show("Product SKU", info.product_sku());
            show("Product Serial", info.product_serial());
            show("Product UUID", info.product_uuid());
            show("Board Vendor", info.board_vendor());
            show("Board Name", info.board_name());
            show("Chassis Vendor", info.chassis_vendor());
            show("Chassis Type", info.chassis_type());
            show("BIOS Vendor", info.bios_vendor());
            show("BIOS Version", info.bios_version());
            show("BIOS Date", info.bios_date());
            ExitCode::SUCCESS
        }
        "all" => {
            for f in info.fields.values() {
                match &f.value {
                    Some(v) => println!("{:<24} {}", f.name, v),
                    None => println!(
                        "{:<24} [unreadable: {}]",
                        f.name,
                        f.error.as_deref().unwrap_or("?")
                    ),
                }
            }
            ExitCode::SUCCESS
        }
        "raw" => {
            for f in info.fields.values() {
                println!("{}", f.name);
                match &f.value {
                    Some(v) => println!("    {v}"),
                    None => println!("    <unreadable>"),
                }
            }
            ExitCode::SUCCESS
        }
        "get" => {
            let Some(name) = rest.first() else {
                return fail("usage: get <field>");
            };
            match info.get(name) {
                Some(v) => {
                    println!("{v}");
                    ExitCode::SUCCESS
                }
                None => fail(format!("field {name:?} not readable")),
            }
        }
        "stats" => {
            let (ok, bad) = info.stats();
            println!("fields: {} readable, {} unreadable", ok, bad);
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
