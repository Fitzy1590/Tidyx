//! What kind of device a volume sits on, and plain advice from that plus a speed test.
//! Facts come from PowerShell on Windows. The advice only describes; it changes no system setting.
use super::speed::Bench;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Hdd,
    Ssd,
    Nvme,
    Usb,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Facts {
    pub volume: String,
    pub kind: Kind,
    pub model: Option<String>,
    pub fs: Option<String>,
    /// Windows-wide TRIM setting for NTFS. `None` when it could not be read.
    pub trim: Option<bool>,
    pub free_pct: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Good,
    Info,
    Warn,
}

/// Something TidyX can open for the user. Never a change to system settings.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    OptimizeDrives,
    StorageSettings,
    Cleaner,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rec {
    pub id: &'static str,
    pub level: Level,
    pub title: String,
    pub detail: String,
    pub action: Option<Action>,
}

fn rec(id: &'static str, level: Level, title: &str, detail: &str, action: Option<Action>) -> Rec {
    Rec { id, level, title: title.into(), detail: detail.into(), action }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Reads `{"MediaType","BusType","Model","FileSystem"}` as printed by the PowerShell script.
pub fn parse_facts(volume: &str, json: &str) -> Facts {
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap_or_default();
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned);
    let (bus, media) = (s("BusType").unwrap_or_default().to_lowercase(), s("MediaType").unwrap_or_default().to_lowercase());
    let kind = match (bus.as_str(), media.as_str()) {
        ("usb", _) => Kind::Usb,
        ("nvme", _) => Kind::Nvme,
        (_, "ssd") => Kind::Ssd,
        (_, "hdd") => Kind::Hdd,
        _ => Kind::Unknown,
    };
    Facts { volume: volume.into(), kind, model: s("Model"), fs: s("FileSystem"), trim: None, free_pct: None }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// `fsutil behavior query DisableDeleteNotify`: "NTFS DisableDeleteNotify = 0" means TRIM is on.
pub fn parse_trim(out: &str) -> Option<bool> {
    let line = out.lines().find(|l| l.contains("NTFS") && l.contains("DisableDeleteNotify"))?;
    match line.split('=').nth(1)?.split_whitespace().next()? {
        "0" => Some(true),
        "1" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
pub fn facts(volume: &str, free_pct: Option<f64>) -> Facts {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let letter = volume.chars().next().filter(char::is_ascii_alphabetic);
    let mut f = Facts { volume: volume.into(), free_pct, ..Default::default() };
    let Some(l) = letter else { return f };
    const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
$l = $env:TIDYX_LETTER
$pd = Get-Partition -DriveLetter $l | Get-Disk | Get-PhysicalDisk
$v = Get-Volume -DriveLetter $l
[pscustomobject]@{MediaType="$($pd.MediaType)";BusType="$($pd.BusType)";Model="$($pd.FriendlyName)";FileSystem="$($v.FileSystem)"} | ConvertTo-Json -Compress"#;
    if let Ok(o) = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT]).env("TIDYX_LETTER", l.to_string()).creation_flags(0x0800_0000).output() {
        f = Facts { free_pct, ..parse_facts(volume, &String::from_utf8_lossy(&o.stdout)) };
    }
    if let Ok(o) = Command::new("fsutil").args(["behavior", "query", "DisableDeleteNotify"]).creation_flags(0x0800_0000).output() {
        f.trim = parse_trim(&String::from_utf8_lossy(&o.stdout));
    }
    f
}

#[cfg(not(windows))]
pub fn facts(volume: &str, free_pct: Option<f64>) -> Facts {
    Facts { volume: volume.into(), free_pct, ..Default::default() }
}

/// Rules of thumb, not guarantees: the thresholds are typical figures for each kind of device.
pub fn recommend(f: &Facts, b: Option<&Bench>) -> Vec<Rec> {
    let mut v = Vec::new();
    let flash = matches!(f.kind, Kind::Ssd | Kind::Nvme);
    if f.kind == Kind::Hdd {
        v.push(rec("hdd-defrag", Level::Info, "Optimise this hard drive now and then", "Spinning drives slow down as files fragment. Windows Optimize Drives defragments them.", Some(Action::OptimizeDrives)));
    }
    if flash && f.trim == Some(false) {
        v.push(rec("trim-off", Level::Warn, "TRIM is off", "Without TRIM an SSD slows down as it fills. In an administrator terminal: fsutil behavior set DisableDeleteNotify 0", None));
    }
    if let Some(p) = f.free_pct {
        let floor = if flash { 15.0 } else { 10.0 };
        if p < floor {
            let why = if flash { "SSDs write slower when nearly full because they have little spare room." } else { "Nearly full drives fragment faster." };
            v.push(rec("low-free", Level::Warn, &format!("Only {p:.0}% free"), &format!("{why} Aim for at least {floor:.0}% free."), Some(Action::Cleaner)));
        }
    }
    if f.kind == Kind::Usb {
        v.push(rec("usb-port", Level::Info, "Use a USB 3 port and cable", "A blue or SS-marked port, with the cable that came with the drive, avoids the USB 2 limit of about 35 MB/s. In Device Manager, Policies, choose Better performance for speed (Quick removal is safer to unplug).", None));
    }
    if let Some(b) = b {
        let w = b.seq_write_mbps;
        let (floor, hint) = match f.kind {
            Kind::Nvme => (1000.0, "Below typical NVMe speed. Check that the drive sits in a PCIe x4 M.2 slot, update the chipset and NVMe drivers, and look for heat throttling."),
            Kind::Ssd => (200.0, "Below typical SATA SSD speed. Check the SATA cable and port mode (AHCI), and whether the drive is nearly full."),
            Kind::Hdd => (60.0, "Slow even for a hard drive. Check for fragmentation, background disk use in Task Manager, and SMR drives, which slow down on long writes."),
            Kind::Usb => (20.0, "Looks like USB 2 speed or a weak cable. Try another port."),
            Kind::Unknown => (0.0, ""),
        };
        if w > 0.0 && w < floor {
            v.push(rec("slow-write", Level::Warn, &format!("Sequential write {w:.0} MB/s is low for this drive"), hint, None));
        } else if floor > 0.0 {
            v.push(rec("write-ok", Level::Good, &format!("Sequential write {w:.0} MB/s is in the normal range"), "No fix needed for large file copies.", None));
        }
        if flash && b.rand4k_write_iops < 5000.0 {
            v.push(rec("write-cache", Level::Warn, "Small writes are slow", "Write caching may be off. In Device Manager, open the drive's Policies tab and tick Enable write caching on the device.", None));
        }
    }
    if v.is_empty() {
        v.push(rec("none", Level::Info, "Nothing to suggest yet", "Run the test to compare this drive with typical speeds.", None));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench(w: f64, iops: f64) -> Bench {
        Bench { seq_write_mbps: w, seq_read_mbps: w * 2.0, rand4k_read_iops: 50_000.0, rand4k_write_iops: iops, approximate: true }
    }
    fn facts_of(kind: Kind) -> Facts {
        Facts { volume: "D:\\".into(), kind, ..Default::default() }
    }
    fn ids(v: &[Rec]) -> Vec<&'static str> {
        v.iter().map(|r| r.id).collect()
    }

    #[test]
    fn parses_device_kind_from_bus_and_media() {
        let f = parse_facts("C:\\", r#"{"MediaType":"SSD","BusType":"NVMe","Model":"Acme 980","FileSystem":"NTFS"}"#);
        assert_eq!((f.kind, f.model.as_deref(), f.fs.as_deref()), (Kind::Nvme, Some("Acme 980"), Some("NTFS")));
        assert_eq!(parse_facts("E:\\", r#"{"MediaType":"HDD","BusType":"USB"}"#).kind, Kind::Usb);
        assert_eq!(parse_facts("D:\\", r#"{"MediaType":"HDD","BusType":"SATA"}"#).kind, Kind::Hdd);
        assert_eq!(parse_facts("D:\\", "garbage").kind, Kind::Unknown);
    }

    #[test]
    fn reads_trim_from_fsutil_output() {
        assert_eq!(parse_trim("NTFS DisableDeleteNotify = 0  (Disabled)\nReFS DisableDeleteNotify = 0"), Some(true));
        assert_eq!(parse_trim("NTFS DisableDeleteNotify = 1"), Some(false));
        assert_eq!(parse_trim("access denied"), None);
    }

    #[test]
    fn slow_nvme_is_flagged_and_fast_one_is_good() {
        assert!(ids(&recommend(&facts_of(Kind::Nvme), Some(&bench(400.0, 20_000.0)))).contains(&"slow-write"));
        assert_eq!(ids(&recommend(&facts_of(Kind::Nvme), Some(&bench(2500.0, 20_000.0)))), ["write-ok"]);
    }

    #[test]
    fn trim_off_and_low_free_space_only_matter_for_flash() {
        let mut f = Facts { trim: Some(false), free_pct: Some(8.0), ..facts_of(Kind::Ssd) };
        assert_eq!(ids(&recommend(&f, None)), ["trim-off", "low-free"]);
        f.kind = Kind::Hdd;
        assert_eq!(ids(&recommend(&f, None)), ["hdd-defrag", "low-free"]);
        f.free_pct = Some(12.0);
        assert_eq!(ids(&recommend(&f, None)), ["hdd-defrag"]);
    }

    #[test]
    fn slow_small_writes_point_at_write_caching_and_usb_gets_port_advice() {
        assert!(ids(&recommend(&facts_of(Kind::Ssd), Some(&bench(500.0, 900.0)))).contains(&"write-cache"));
        assert!(ids(&recommend(&facts_of(Kind::Usb), None)).contains(&"usb-port"));
    }

    #[test]
    fn unknown_device_without_a_test_gets_a_placeholder() {
        assert_eq!(ids(&recommend(&facts_of(Kind::Unknown), None)), ["none"]);
    }
}
