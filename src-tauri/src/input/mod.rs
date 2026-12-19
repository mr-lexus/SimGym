//! One owner per DirectInput interface. Only the plain snapshots cross threads.
use serde::Serialize;

#[cfg(windows)]
mod directinput;
#[cfg(windows)]
mod xinput;
#[cfg(windows)]
pub use directinput::{Input, Timer};

#[derive(Clone, Debug, Serialize)]
pub struct Axis {
    pub slot: usize,
    pub name: String,
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub axes: Vec<Axis>,
    pub buttons: u32,
    pub pov: u32,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Reading {
    pub id: String,
    pub axes: [i32; 8],
    // DIJOYSTATE2 supplies zeroes even for axes the device doesn't have.
    pub present: u8,
    // 0..127 = buttons, then four directions for each POV.
    pub down: Vec<usize>,
    pub valid: bool,
}

impl Reading {
    pub fn from_device(device: &Device) -> Self {
        Self {
            id: device.id.clone(),
            present: device.axes.iter().fold(0, |mask, a| mask | (1 << a.slot)),
            ..Self::default()
        }
    }

    pub fn axis(&self, slot: usize) -> Option<i32> {
        let value = self.axes.get(slot)?;
        (self.valid && self.present & (1 << slot) != 0).then_some(*value)
    }

    pub fn invalidate(&mut self) {
        self.valid = false;
        self.down.clear();
    }
}
