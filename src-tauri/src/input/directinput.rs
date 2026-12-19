use super::{Axis, Device, Reading, xinput::Gamepad};
use std::{
    ffi::c_void,
    mem::size_of,
    ptr,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Devices::HumanInterfaceDevice::*,
        Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, WAIT_OBJECT_0},
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            LibraryLoader::GetModuleHandleW,
            Threading::*,
        },
    },
    core::{BOOL, GUID, Interface, PCWSTR, Result},
};

// The Windows SDK defines the data format in dinput8.lib, outside Win32 metadata.
#[link(name = "dinput8", kind = "static", modifiers = "-bundle")]
unsafe extern "C" {
    static c_dfDIJoystick2: DIDATAFORMAT;
}
// DirectInput data formats reference the axis GUIDs from dxguid.lib.
#[link(name = "dxguid", kind = "static", modifiers = "-bundle")]
unsafe extern "C" {}

fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&x| x == 0).unwrap_or(s.len())])
}

unsafe extern "system" fn enumerate(d: *mut DIDEVICEINSTANCEW, ctx: *mut c_void) -> BOOL {
    // EnumDevices calls this synchronously, with the vector passed by refresh().
    unsafe { (*ctx.cast::<Vec<DIDEVICEINSTANCEW>>()).push(*d) };
    BOOL(1)
}

fn device_id(d: &DIDEVICEINSTANCEW) -> String {
    format!("{:?}/{:?}", d.guidInstance, d.guidProduct)
}

fn xinput_path(path: &str) -> bool {
    path.to_ascii_uppercase()
        .split(['&', '#', '\\'])
        .any(|s| s.starts_with("IG_"))
}

// A single Xbox pad can also be enumerated as a legacy joystick with merged triggers.
fn is_xinput(device: &IDirectInputDevice8W) -> bool {
    let mut path = DIPROPGUIDANDPATH {
        diph: DIPROPHEADER {
            dwSize: size_of::<DIPROPGUIDANDPATH>() as u32,
            dwHeaderSize: size_of::<DIPROPHEADER>() as u32,
            dwObj: 0,
            dwHow: DIPH_DEVICE,
        },
        ..Default::default()
    };
    // dinput.h: DIPROP_GUIDANDPATH = MAKEDIPROP(12).
    unsafe { device.GetProperty(ptr::without_provenance::<GUID>(12), &mut path.diph) }.is_ok()
        && xinput_path(&wide(&path.wszPath))
}

struct Controller {
    device: IDirectInputDevice8W,
    info: Device,
    state: Reading,
}

impl Controller {
    fn open(
        di: &IDirectInput8W,
        instance: &DIDEVICEINSTANCEW,
        hwnd: HWND,
        check_xinput: bool,
    ) -> Result<Option<Self>> {
        unsafe {
            let mut handle = None;
            di.CreateDevice(&instance.guidInstance, &mut handle, None)?;
            let device = handle.ok_or_else(windows::core::Error::empty)?;
            if check_xinput && is_xinput(&device) {
                return Ok(None);
            }
            device.SetDataFormat(ptr::addr_of!(c_dfDIJoystick2).cast_mut())?;
            device.SetCooperativeLevel(
                hwnd,
                DISCL_NONEXCLUSIVE
                    | if hwnd.is_invalid() {
                        DISCL_BACKGROUND
                    } else {
                        DISCL_FOREGROUND
                    },
            )?;
            let mut caps = DIDEVCAPS {
                dwSize: size_of::<DIDEVCAPS>() as u32,
                ..Default::default()
            };
            device.GetCapabilities(&mut caps)?;
            let id = device_id(instance);
            let mut info = Device {
                id,
                name: wide(&instance.tszProductName),
                axes: Vec::new(),
                buttons: caps.dwButtons,
                pov: caps.dwPOVs,
                error: None,
            };
            for slot in 0..8 {
                let offset = slot as u32 * 4;
                let mut obj = DIDEVICEOBJECTINSTANCEW {
                    dwSize: size_of::<DIDEVICEOBJECTINSTANCEW>() as u32,
                    ..Default::default()
                };
                if device
                    .GetObjectInfo(&mut obj, offset, DIPH_BYOFFSET)
                    .is_err()
                {
                    continue;
                }
                let mut range = DIPROPRANGE {
                    diph: DIPROPHEADER {
                        dwSize: size_of::<DIPROPRANGE>() as u32,
                        dwHeaderSize: size_of::<DIPROPHEADER>() as u32,
                        dwObj: offset,
                        dwHow: DIPH_BYOFFSET,
                    },
                    lMin: 0,
                    lMax: 65535,
                };
                // dinput.h encodes DIPROP_RANGE as MAKEDIPROP(4).
                if device
                    .GetProperty(ptr::without_provenance::<GUID>(4), &mut range.diph)
                    .is_err()
                    || range.lMin >= range.lMax
                {
                    range.lMin = 0;
                    range.lMax = 65535;
                }
                info.axes.push(Axis {
                    slot,
                    name: wide(&obj.tszName),
                    min: range.lMin,
                    max: range.lMax,
                });
            }
            let state = Reading::from_device(&info);
            Ok(Some(Self {
                device,
                info,
                state,
            }))
        }
    }

    fn read(&mut self) -> Result<()> {
        self.state.invalidate();
        let mut data = DIJOYSTATE2::default();
        unsafe {
            self.device.Poll()?;
            self.device.GetDeviceState(
                size_of::<DIJOYSTATE2>() as u32,
                ptr::from_mut(&mut data).cast(),
            )?;
        }
        self.state.axes = [
            data.lX,
            data.lY,
            data.lZ,
            data.lRx,
            data.lRy,
            data.lRz,
            data.rglSlider[0],
            data.rglSlider[1],
        ];
        for (i, b) in data.rgbButtons.into_iter().enumerate() {
            if b & 128 != 0 {
                self.state.down.push(i);
            }
        }
        for (i, p) in data
            .rgdwPOV
            .into_iter()
            .take(self.info.pov as usize)
            .enumerate()
        {
            if p < 36000 {
                self.state
                    .down
                    .push(128 + i * 4 + ((p as usize + 4500) / 9000) % 4);
            }
        }
        self.info.error = None;
        self.state.valid = true;
        Ok(())
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.Unacquire();
        }
    }
}

struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub struct Input {
    controllers: Vec<Controller>,
    gamepads: Vec<Gamepad>,
    unavailable: Vec<Device>,
    di: IDirectInput8W,
    hwnd: HWND,
    _com: Com,
}

impl Input {
    /// A zero window is for the read-only CLI diagnostic. The app always uses its main HWND.
    pub fn new(window: usize) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let com = Com;
            let mut raw = ptr::null_mut();
            DirectInput8Create(
                HINSTANCE(GetModuleHandleW(None)?.0),
                0x0800,
                &IDirectInput8W::IID,
                &mut raw,
                None,
            )?;
            let mut input = Self {
                controllers: Vec::new(),
                gamepads: Vec::new(),
                unavailable: Vec::new(),
                di: IDirectInput8W::from_raw(raw),
                hwnd: HWND(window as *mut _),
                _com: com,
            };
            input.refresh()?;
            Ok(input)
        }
    }
    pub fn refresh(&mut self) -> Result<()> {
        let mut instances: Vec<DIDEVICEINSTANCEW> = Vec::new();
        unsafe {
            self.di.EnumDevices(
                DI8DEVCLASS_GAMECTRL,
                Some(enumerate),
                ptr::from_mut(&mut instances).cast(),
                DIEDFL_ATTACHEDONLY,
            )?;
        }
        let pads = Gamepad::connected();
        let check_xinput = !pads.is_empty();
        let reuse = check_xinput == !self.gamepads.is_empty();
        self.gamepads = pads;
        self.unavailable.clear();
        let mut previous = std::mem::take(&mut self.controllers);
        for instance in &instances {
            let id = device_id(instance);
            if reuse
                && let Some(i) = previous
                    .iter()
                    .position(|c| c.info.id == id && c.state.valid)
            {
                self.controllers.push(previous.swap_remove(i));
                continue;
            }
            match Controller::open(&self.di, instance, self.hwnd, check_xinput) {
                Ok(Some(c)) => self.controllers.push(c),
                Ok(None) => (),
                Err(e) => self.unavailable.push(Device {
                    id,
                    name: wide(&instance.tszProductName),
                    axes: Vec::new(),
                    buttons: 0,
                    pov: 0,
                    error: Some(format!("deviceOpen|{e}")),
                }),
            }
        }
        Ok(())
    }
    pub fn devices(&self) -> impl Iterator<Item = &Device> {
        self.controllers
            .iter()
            .map(|c| &c.info)
            .chain(self.gamepads.iter().map(|g| &g.info))
            .chain(&self.unavailable)
    }
    pub fn release(&mut self) {
        for c in &mut self.controllers {
            c.state.invalidate();
            unsafe {
                let _ = c.device.Unacquire();
            }
        }
        for g in &mut self.gamepads {
            g.state.invalidate();
        }
    }
    pub fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.controllers
            .iter()
            .map(|c| &c.state)
            .chain(self.gamepads.iter().map(|g| &g.state))
    }
    pub fn copy_readings(&self, target: &mut Vec<Reading>) {
        if target.len() != self.controllers.len() + self.gamepads.len() {
            *target = self.readings().cloned().collect();
            return;
        }
        for (src, dst) in self.readings().zip(target) {
            dst.id.clone_from(&src.id);
            dst.axes = src.axes;
            dst.present = src.present;
            dst.down.clone_from(&src.down);
            dst.valid = src.valid;
        }
    }
    pub fn acquire(&mut self) {
        for c in &mut self.controllers {
            if let Err(e) = unsafe { c.device.Acquire() } {
                c.info.error = Some(format!("deviceAcquire|{e}"));
            }
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut ok = true;
        for c in &mut self.controllers {
            if let Err(e) = c.read() {
                ok = false;
                if c.info.error.is_none() {
                    c.info.error = Some(format!("deviceRead|{e}"));
                }
            }
        }
        for g in &mut self.gamepads {
            ok &= g.poll();
        }
        ok
    }
}

#[test]
fn identify_xinput_interfaces_without_using_product_names() {
    assert!(xinput_path(r"\\?\hid#vid_045e&pid_028e&ig_00#123"));
    assert!(!xinput_path(r"\\?\hid#vid_045e&pid_028e&mi_01#123"));
    assert!(!xinput_path("RIG_01"));
}

pub struct Timer(Option<HANDLE>);
impl Default for Timer {
    fn default() -> Self {
        Self(unsafe {
            CreateWaitableTimerExW(
                None,
                PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .ok()
        })
    }
}
impl Timer {
    pub fn until(&self, deadline: Instant) {
        let d = deadline.saturating_duration_since(Instant::now());
        if d.is_zero() {
            return;
        }
        if let Some(h) = self.0 {
            let due = -((d.as_nanos() / 100).max(1) as i64);
            unsafe {
                if SetWaitableTimer(h, &due, 0, None, None, false).is_ok()
                    && WaitForSingleObject(h, 100) == WAIT_OBJECT_0
                {
                    return;
                }
            }
        }
        std::thread::sleep(
            deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100)),
        );
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}
