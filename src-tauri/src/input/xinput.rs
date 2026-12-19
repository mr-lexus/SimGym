//! Read-only XInput. A user index identifies a Windows slot, not a physical serial number.
use super::{Axis, Device, Reading};
use windows::Win32::UI::Input::XboxController::*;

pub(super) struct Gamepad {
    index: u32,
    pub info: Device,
    pub state: Reading,
}

impl Gamepad {
    fn new(index: u32, pad: XINPUT_GAMEPAD) -> Self {
        let axes = ["LT", "RT", "LX", "LY", "RX", "RY"]
            .into_iter()
            .enumerate()
            .map(|(slot, name)| Axis {
                slot,
                name: name.into(),
                min: if slot < 2 { 0 } else { i16::MIN.into() },
                max: if slot < 2 { 255 } else { i16::MAX.into() },
            })
            .collect();
        let info = Device {
            id: format!("xinput:{index}"),
            name: format!("XInput #{}", index + 1),
            axes,
            buttons: 10,
            pov: 1,
            error: None,
        };
        let mut state = Reading::from_device(&info);
        decode(&mut state, pad);
        Self { index, info, state }
    }

    pub fn connected() -> Vec<Self> {
        (0..XUSER_MAX_COUNT)
            .filter_map(|index| read(index).map(|p| Self::new(index, p)))
            .collect()
    }

    pub fn poll(&mut self) -> bool {
        if let Some(pad) = read(self.index) {
            decode(&mut self.state, pad);
            self.info.error = None;
            true
        } else {
            self.state.invalidate();
            if self.info.error.is_none() {
                self.info.error = Some("disconnected".into());
            }
            false
        }
    }
}

fn read(index: u32) -> Option<XINPUT_GAMEPAD> {
    let mut state = XINPUT_STATE::default();
    (unsafe { XInputGetState(index, &mut state) } == 0).then_some(state.Gamepad)
}

fn decode(state: &mut Reading, pad: XINPUT_GAMEPAD) {
    state.axes = [
        pad.bLeftTrigger.into(),
        pad.bRightTrigger.into(),
        pad.sThumbLX.into(),
        pad.sThumbLY.into(),
        pad.sThumbRX.into(),
        pad.sThumbRY.into(),
        0,
        0,
    ];
    state.down.clear();
    // Stable binding codes. Reserve 128..131 for POV, just like DirectInput.
    for (i, flag) in [
        XINPUT_GAMEPAD_A,
        XINPUT_GAMEPAD_B,
        XINPUT_GAMEPAD_X,
        XINPUT_GAMEPAD_Y,
        XINPUT_GAMEPAD_LEFT_SHOULDER,
        XINPUT_GAMEPAD_RIGHT_SHOULDER,
        XINPUT_GAMEPAD_BACK,
        XINPUT_GAMEPAD_START,
        XINPUT_GAMEPAD_LEFT_THUMB,
        XINPUT_GAMEPAD_RIGHT_THUMB,
        XINPUT_GAMEPAD_DPAD_UP,
        XINPUT_GAMEPAD_DPAD_RIGHT,
        XINPUT_GAMEPAD_DPAD_DOWN,
        XINPUT_GAMEPAD_DPAD_LEFT,
    ]
    .into_iter()
    .enumerate()
    {
        if pad.wButtons.contains(flag) {
            state.down.push(if i < 10 { i } else { 128 + i - 10 });
        }
    }
    state.valid = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_triggers_sticks_buttons_and_dpad() {
        let mut c = Gamepad::new(
            1,
            XINPUT_GAMEPAD {
                bLeftTrigger: 189,
                bRightTrigger: 255,
                sThumbRX: i16::MIN,
                sThumbRY: i16::MAX,
                wButtons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_START | XINPUT_GAMEPAD_DPAD_LEFT,
                ..Default::default()
            },
        );
        assert_eq!(c.info.id, "xinput:1");
        assert_eq!(c.state.axis(0), Some(189));
        assert_eq!(c.state.axis(1), Some(255));
        assert_eq!(c.state.axis(4), Some(-32768));
        assert_eq!(c.state.axis(5), Some(32767));
        assert_eq!(c.state.axis(6), None);
        assert_eq!(c.state.down, [0, 7, 131]);
        decode(&mut c.state, XINPUT_GAMEPAD::default());
        assert_eq!(c.state.axis(0), Some(0));
        assert!(c.state.down.is_empty());
    }
}
