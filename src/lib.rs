#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-dmi-information: real DMI/SMBIOS reader via /sys/class/dmi/id.
//!
//! Inspired by `dmidecode(8)` and Debian's `decode-dimms`/`hwinfo`:
//! exposes BIOS, board, chassis, product, and system-vendor fields read
//! from sysfs. Some files are root-only (0400); unreadable entries are
//! reported as such rather than failing the whole read.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Root of the DMI id directory. Env override for tests.
pub fn dmi_root() -> PathBuf {
    std::env::var("SIGMAOS_DMI_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/sys/class/dmi/id"))
}

/// A single DMI field: raw file contents trimmed, or an error note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmiField {
    /// File name inside the dmi/id directory, e.g. `product_name`.
    pub name: String,
    /// Trimmed contents, or `None` when the file could not be read
    /// (typical for root-only files when running unprivileged).
    pub value: Option<String>,
    /// Read error string when `value` is `None`.
    pub error: Option<String>,
}

impl DmiField {
    pub fn is_readable(&self) -> bool {
        self.value.is_some()
    }
}

/// Typed view over the raw DMI fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DmiInfo {
    /// All discovered fields keyed by file name.
    pub fields: BTreeMap<String, DmiField>,
}

impl DmiInfo {
    /// Convenience accessor: field value or `None`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields.get(name).and_then(|f| f.value.as_deref())
    }

    pub fn product_name(&self) -> Option<&str> {
        self.get("product_name")
    }
    pub fn sys_vendor(&self) -> Option<&str> {
        self.get("sys_vendor")
    }
    pub fn bios_vendor(&self) -> Option<&str> {
        self.get("bios_vendor")
    }
    pub fn bios_version(&self) -> Option<&str> {
        self.get("bios_version")
    }
    pub fn bios_date(&self) -> Option<&str> {
        self.get("bios_date")
    }
    pub fn board_vendor(&self) -> Option<&str> {
        self.get("board_vendor")
    }
    pub fn board_name(&self) -> Option<&str> {
        self.get("board_name")
    }
    pub fn chassis_vendor(&self) -> Option<&str> {
        self.get("chassis_vendor")
    }
    pub fn chassis_type(&self) -> Option<&str> {
        self.get("chassis_type")
    }
    pub fn product_serial(&self) -> Option<&str> {
        self.get("product_serial")
    }
    pub fn product_uuid(&self) -> Option<&str> {
        self.get("product_uuid")
    }
    pub fn product_sku(&self) -> Option<&str> {
        self.get("product_sku")
    }

    /// Count of readable vs unreadable fields.
    pub fn stats(&self) -> (usize, usize) {
        let (mut ok, mut bad) = (0, 0);
        for f in self.fields.values() {
            if f.is_readable() {
                ok += 1;
            } else {
                bad += 1;
            }
        }
        (ok, bad)
    }
}

/// Read every regular file in a dmi/id-style directory.
/// Missing directory yields an empty `DmiInfo` (not an error) so callers
/// can probe non-DMI systems.
pub fn read_dmi(root: &Path) -> io::Result<DmiInfo> {
    let mut fields = BTreeMap::new();
    let rd = match fs::read_dir(root) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(DmiInfo::default()),
        Err(e) => return Err(e),
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let (value, error) = match fs::read_to_string(&path) {
            Ok(s) => (Some(s.trim().to_string()), None),
            Err(e) => (None, Some(e.to_string())),
        };
        fields.insert(name.clone(), DmiField { name, value, error });
    }
    Ok(DmiInfo { fields })
}

/// Read the system DMI info (env-overridable root).
pub fn system_info() -> io::Result<DmiInfo> {
    read_dmi(&dmi_root())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fixture_tree() {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sdmi-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("product_name"), "TestBoard 9000\n").unwrap();
        fs::write(dir.join("sys_vendor"), "TestVendor\n").unwrap();
        fs::write(dir.join("bios_date"), "01/02/2024\n").unwrap();
        let info = read_dmi(&dir).unwrap();
        assert_eq!(info.product_name(), Some("TestBoard 9000"));
        assert_eq!(info.sys_vendor(), Some("TestVendor"));
        assert_eq!(info.stats(), (3, 0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_dir_is_empty() {
        let info = read_dmi(Path::new("/nonexistent-dmi-dir")).unwrap();
        assert!(info.fields.is_empty());
        assert_eq!(info.product_name(), None);
    }

    #[test]
    fn skips_subdirectories() {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sdmi2-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("subdir")).unwrap();
        fs::write(dir.join("chassis_type"), "3\n").unwrap();
        let info = read_dmi(&dir).unwrap();
        assert_eq!(info.fields.len(), 1);
        assert_eq!(info.chassis_type(), Some("3"));
        let _ = fs::remove_dir_all(&dir);
    }
}
