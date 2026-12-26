//! Reading device facts from sysfs, without opening any device node.
//!
//! For `/dev/input/eventN` the kernel publishes everything classification
//! needs under `/sys/class/input/eventN/device/`: `name`, `phys`, `uniq`,
//! `id/{bustype,vendor,product,version}` and
//! `capabilities/{ev,key,rel,abs,led}`.
//! The input device's devpath is where that `device` link resolves,
//! relative to `/sys`. `cabbie devices` and the daemon's enumeration read
//! only these files, so listing devices never touches an event node, and in
//! test mode cabbie can reject a device by name before opening anything.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::facts::{Bits, Caps, DeviceFacts};
use crate::linux::is_event_node;

/// Where the kernel's files are: `/sys` and `/dev` on a real system, a
/// temporary tree in tests.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Roots {
    pub sys: PathBuf,
    pub dev: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Roots {
            sys: PathBuf::from("/sys"),
            dev: PathBuf::from("/dev"),
        }
    }
}

impl Roots {
    /// `<dev>/input`.
    pub fn input_dir(&self) -> PathBuf {
        self.dev.join("input")
    }

    /// The event node for `event`, `<dev>/input/eventN`.
    pub fn node(&self, event: &str) -> PathBuf {
        self.input_dir().join(event)
    }

    fn device_dir(&self, event: &str) -> PathBuf {
        self.sys.join("class/input").join(event).join("device")
    }
}

/// The `eventN` part of a node path, if it is one.
pub fn event_name(node: &Path) -> Option<&str> {
    node.file_name()
        .and_then(|n| n.to_str())
        .filter(|n| is_event_node(n))
}

/// The event node names in `<dev>/input`, in numeric order. Lists the
/// directory only; nothing is opened.
pub fn event_nodes(roots: &Roots) -> io::Result<Vec<String>> {
    let mut names: Vec<String> = fs::read_dir(roots.input_dir())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| is_event_node(n))
        .collect();
    names.sort_by_key(|n| n["event".len()..].parse::<u64>().unwrap_or(u64::MAX));
    Ok(names)
}

fn read_trimmed(path: &Path) -> io::Result<String> {
    let text = fs::read_to_string(path)?;
    Ok(text.trim_end_matches('\n').to_owned())
}

/// Reads an optional attribute: missing or unreadable is empty.
fn read_or_empty(path: &Path) -> String {
    read_trimmed(path).unwrap_or_default()
}

fn read_hex_u16(path: &Path) -> io::Result<u16> {
    let text = read_trimmed(path)?;
    u16::from_str_radix(text.trim(), 16).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {text:?}", path.display()),
        )
    })
}

fn read_bits<const N: usize>(path: &Path) -> io::Result<Bits<N>> {
    match fs::read_to_string(path) {
        Ok(text) => Bits::parse_sysfs(&text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {text:?}", path.display()),
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Bits::default()),
        Err(e) => Err(e),
    }
}

/// The device name of `event`, from sysfs.
pub fn read_name(roots: &Roots, event: &str) -> io::Result<String> {
    read_trimmed(&roots.device_dir(event).join("name"))
}

/// The `/dev/input/by-id` links that resolve to `event`, sorted. A missing
/// `by-id` directory is no links.
fn by_id_links(roots: &Roots, event: &str) -> Vec<String> {
    let dir = roots.input_dir().join("by-id");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut links: Vec<String> = entries
        .filter_map(|e| {
            let path = e.ok()?.path();
            let target = fs::read_link(&path).ok()?;
            if target.file_name()? != event {
                return None;
            }
            // Report the real path even when the roots are a test tree.
            Some(format!("/dev/input/by-id/{}", path.file_name()?.to_str()?))
        })
        .collect();
    links.sort();
    links
}

/// Everything classification needs about `event`, from sysfs only.
/// `node` in the result is the real `/dev/input/eventN` path.
pub fn read_facts(roots: &Roots, event: &str) -> io::Result<DeviceFacts> {
    let dir = roots.device_dir(event);
    let sys = fs::canonicalize(&roots.sys)?;
    let resolved = fs::canonicalize(&dir)?;
    let devpath = resolved
        .strip_prefix(&sys)
        .map(|p| format!("/{}", p.display()))
        .unwrap_or_else(|_| resolved.display().to_string());
    let id = dir.join("id");
    let caps = dir.join("capabilities");
    Ok(DeviceFacts {
        node: format!("/dev/input/{event}"),
        by_id: by_id_links(roots, event),
        devpath,
        name: read_trimmed(&dir.join("name"))?,
        phys: read_or_empty(&dir.join("phys")),
        uniq: read_or_empty(&dir.join("uniq")),
        bus: read_hex_u16(&id.join("bustype"))?,
        vendor: read_hex_u16(&id.join("vendor"))?,
        product: read_hex_u16(&id.join("product"))?,
        version: read_hex_u16(&id.join("version"))?,
        caps: Caps {
            ev: read_bits(&caps.join("ev"))?,
            key: read_bits(&caps.join("key"))?,
            rel: read_bits(&caps.join("rel"))?,
            abs: read_bits(&caps.join("abs"))?,
            led: read_bits(&caps.join("led"))?,
        },
    })
}

/// Where udev keeps its database (`/run/udev/data`).
pub const UDEV_DATA: &str = "/run/udev/data";

/// Whether udev has finished with `event`: it writes the node's database
/// entry, `<udev_data>/c<major>:<minor>`, after applying the node's
/// permissions and adding its `/dev/input/by-id` links. With no udev
/// database at all (no udev on this system), or no readable `dev`
/// attribute (the node is going away; opening it reports that), there is
/// nothing to wait for. Reads only; nothing is opened.
pub fn udev_ready(roots: &Roots, udev_data: &Path, event: &str) -> bool {
    if !udev_data.is_dir() {
        return true;
    }
    let dev = roots.sys.join("class/input").join(event).join("dev");
    let Ok(text) = read_trimmed(&dev) else {
        return true;
    };
    let numbers = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    match text.split_once(':') {
        Some((major, minor)) if numbers(major) && numbers(minor) => {
            udev_data.join(format!("c{major}:{minor}")).exists()
        }
        _ => true,
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod udev_tests;
