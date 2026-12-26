//! What a device reports about itself: the inputs to classification.
//!
//! Everything here is plain data. The Linux backend fills it from sysfs
//! (`/sys/class/input/eventN/device/...`) without opening the device node;
//! tests build it from fixtures.

/// `EV_KEY` (`linux/input-event-codes.h`).
pub const EV_KEY: u16 = 0x01;
/// `EV_REL`.
pub const EV_REL: u16 = 0x02;
/// `EV_ABS`.
pub const EV_ABS: u16 = 0x03;
/// `EV_MSC`.
pub const EV_MSC: u16 = 0x04;
/// `EV_LED`.
pub const EV_LED: u16 = 0x11;

/// `LED_NUML`.
pub const LED_NUML: u16 = 0x00;
/// `LED_CAPSL`.
pub const LED_CAPSL: u16 = 0x01;

/// `KEY_ENTER`.
pub const KEY_ENTER: u16 = 28;
/// `BTN_TOUCH`.
pub const BTN_TOUCH: u16 = 0x14a;
/// `ABS_X`.
pub const ABS_X: u16 = 0x00;
/// `ABS_MT_POSITION_X`.
pub const ABS_MT_POSITION_X: u16 = 0x35;

/// The 26 letter keys: `KEY_Q`..`KEY_P`, `KEY_A`..`KEY_L`, `KEY_Z`..`KEY_M`.
pub const LETTER_KEYS: [u16; 26] = [
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, // Q W E R T Y U I O P
    30, 31, 32, 33, 34, 35, 36, 37, 38, // A S D F G H J K L
    44, 45, 46, 47, 48, 49, 50, // Z X C V B N M
];

/// A set of event codes below `64 * N`, one bit each, as the kernel's
/// capability bitmaps hold them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bits<const N: usize>([u64; N]);

impl<const N: usize> Default for Bits<N> {
    fn default() -> Self {
        Bits([0; N])
    }
}

impl<const N: usize> Bits<N> {
    /// The number of codes the set can hold.
    pub const CAPACITY: usize = N * 64;

    /// A set holding `codes`. Codes past [`Self::CAPACITY`] are ignored.
    pub fn of(codes: &[u16]) -> Self {
        let mut bits = Self::default();
        for &code in codes {
            bits.set(code);
        }
        bits
    }

    /// The set the kernel's sysfs bitmap text describes: hex words
    /// separated by spaces, most significant word first, each word one
    /// `long` (64 bits on every platform cabbie runs on). Returns `None`
    /// for text that is not such a bitmap. Bits past the capacity are
    /// dropped.
    pub fn parse_sysfs(text: &str) -> Option<Self> {
        let words: Vec<&str> = text.split_ascii_whitespace().collect();
        if words.is_empty() {
            return None;
        }
        let mut bits = Self::default();
        for (i, word) in words.iter().rev().enumerate() {
            let value = u64::from_str_radix(word, 16).ok()?;
            if i < N {
                bits.0[i] = value;
            }
        }
        Some(bits)
    }

    /// Adds `code` to the set, if it fits.
    pub fn set(&mut self, code: u16) {
        let code = usize::from(code);
        if code < Self::CAPACITY {
            self.0[code / 64] |= 1 << (code % 64);
        }
    }

    /// Removes `code` from the set.
    pub fn clear(&mut self, code: u16) {
        let code = usize::from(code);
        if code < Self::CAPACITY {
            self.0[code / 64] &= !(1 << (code % 64));
        }
    }

    pub fn has(&self, code: u16) -> bool {
        let code = usize::from(code);
        code < Self::CAPACITY && self.0[code / 64] & (1 << (code % 64)) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&w| w == 0)
    }

    /// Every code in the set, in increasing order.
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0..Self::CAPACITY)
            .filter(|&c| self.0[c / 64] & (1 << (c % 64)) != 0)
            .map(|c| c as u16)
    }
}

/// A device's capabilities, as its sysfs `capabilities/` files list them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Caps {
    /// Event types (`capabilities/ev`).
    pub ev: Bits<1>,
    /// Key and button codes (`capabilities/key`); `KEY_MAX` is 0x2ff.
    pub key: Bits<12>,
    /// Relative axes (`capabilities/rel`).
    pub rel: Bits<1>,
    /// Absolute axes (`capabilities/abs`).
    pub abs: Bits<1>,
    /// LEDs (`capabilities/led`). Apple keyboards have no Num Lock LED.
    pub led: Bits<1>,
}

impl Caps {
    /// Reports `EV_KEY` with all 26 letter keys and `KEY_ENTER`.
    pub fn is_keyboard(&self) -> bool {
        self.ev.has(EV_KEY)
            && self.key.has(KEY_ENTER)
            && LETTER_KEYS.iter().all(|&k| self.key.has(k))
    }

    /// Reports `EV_REL` with at least one relative axis.
    pub fn has_rel(&self) -> bool {
        self.ev.has(EV_REL) && !self.rel.is_empty()
    }

    /// Reports touch axes: multitouch positions, or `ABS_X` with
    /// `BTN_TOUCH` (single-touch touchpads and touchscreens).
    pub fn has_touch(&self) -> bool {
        self.ev.has(EV_ABS)
            && (self.abs.has(ABS_MT_POSITION_X) || (self.abs.has(ABS_X) && self.key.has(BTN_TOUCH)))
    }
}

/// Everything classification reads about one device.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DeviceFacts {
    /// The event node, `/dev/input/eventN`.
    pub node: String,
    /// The `/dev/input/by-id/…` links that point at the node.
    pub by_id: Vec<String>,
    /// The input device's devpath: its sysfs path relative to `/sys`, as
    /// `/devices/…/input/inputM`.
    pub devpath: String,
    pub name: String,
    pub phys: String,
    pub uniq: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub caps: Caps,
}

#[cfg(test)]
mod tests;
