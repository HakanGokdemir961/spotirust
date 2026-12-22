use super::*;
use std::cell::Cell;
use windows::{
    Foundation::TypedEventHandler,
    Media::{
        MediaPlaybackStatus, SystemMediaTransportControls as Controls,
        SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as ButtonArgs,
    },
    Win32::System::WinRT::ISystemMediaTransportControlsInterop,
};
use windows_sys::Win32::System::SystemServices::*;

pub(super) const MEDIA_BUTTON: u32 = WM_APP + 1;

pub(super) fn controls_available(mode: Mode, has_player: bool) -> bool {
    mode == Mode::Active || (has_player && matches!(mode, Mode::Off | Mode::Ready))
}

#[test]
fn background_controls_follow_playback_source() {
    assert!(controls_available(Mode::Off, true));
    assert!(!controls_available(Mode::Off, false));
    assert!(controls_available(Mode::Active, false));
    assert!(!controls_available(Mode::Pairing, true));
    let action = |button, playing| {
        media_action(
            MEDIA_BUTTON,
            button_command(button).unwrap() as usize,
            0,
            playing,
        )
    };
    assert!(matches!(action(Button::Play, false), Some(Command::Toggle)));
    assert!(action(Button::Play, true).is_none());
    assert!(matches!(action(Button::Pause, true), Some(Command::Toggle)));
    assert!(action(Button::Pause, false).is_none());
    assert!(matches!(action(Button::Next, true), Some(Command::Next)));
    assert!(matches!(
        action(Button::Previous, true),
        Some(Command::Previous)
    ));
    assert!(matches!(action(Button::Stop, true), Some(Command::Toggle)));
}

fn button_command(button: Button) -> Option<u32> {
    Some(match button {
        Button::Play => APPCOMMAND_MEDIA_PLAY,
        Button::Pause => APPCOMMAND_MEDIA_PAUSE,
        Button::Stop => APPCOMMAND_MEDIA_STOP,
        Button::Next => APPCOMMAND_MEDIA_NEXTTRACK,
        Button::Previous => APPCOMMAND_MEDIA_PREVIOUSTRACK,
        _ => return None,
    })
}

struct Transport {
    controls: Controls,
    token: i64,
    playing: Option<bool>,
}
impl Transport {
    fn attach(window: HWND) -> Result<Self> {
        let factory = windows::core::factory::<Controls, ISystemMediaTransportControlsInterop>()?;
        let controls: Controls =
            unsafe { factory.GetForWindow(windows::Win32::Foundation::HWND(window))? };
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsStopEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        let hwnd = window as usize;
        // WinRT can call back on another thread. Dispatch on the UI thread.
        let handler = TypedEventHandler::<Controls, ButtonArgs>::new(move |_, args| {
            if let Some(cmd) = button_command(args.ok()?.Button()?) {
                unsafe {
                    PostMessageW(hwnd as HWND, MEDIA_BUTTON, cmd as usize, 0);
                }
            }
            Ok(())
        });
        let token = controls.ButtonPressed(&handler)?;
        let transport = Self {
            controls,
            token,
            playing: None,
        };
        transport.controls.SetIsEnabled(true)?;
        Ok(transport)
    }
    fn update(&mut self, playing: bool) {
        if self.playing != Some(playing) {
            let status = if playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            };
            if self.controls.SetPlaybackStatus(status).is_ok() {
                self.playing = Some(playing);
            }
        }
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.token);
        let _ = self.controls.SetIsEnabled(false);
    }
}

const MEDIA_KEYS: [u16; 4] = [
    VK_MEDIA_PLAY_PAUSE,
    VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PREV_TRACK,
    VK_MEDIA_STOP,
];

#[derive(Default)]
pub(super) struct MediaKeys {
    retry: Option<Instant>,
    transport: Option<Transport>,
    registered: Vec<u16>,
}
impl MediaKeys {
    pub(super) fn sync(&mut self, window: HWND, active: bool, status: Option<bool>) {
        if window.is_null() {
            return;
        }
        if !active {
            self.transport = None;
            self.retry = None;
            for key in self.registered.drain(..) {
                unsafe {
                    UnregisterHotKey(window, key as i32);
                }
            }
            return;
        }
        let now = Instant::now();
        if self.retry.is_none_or(|deadline| now >= deadline) {
            for key in MEDIA_KEYS {
                if !self.registered.contains(&key)
                    && unsafe { RegisterHotKey(window, key as i32, MOD_NOREPEAT, key as u32) } != 0
                {
                    self.registered.push(key);
                }
            }
            if status.is_some() && self.transport.is_none() {
                self.transport = Transport::attach(window).ok();
            }
            self.retry = Some(now + Duration::from_secs(3));
        }
        if let Some(playing) = status {
            if let Some(transport) = &mut self.transport {
                transport.update(playing);
            }
        } else {
            self.transport = None;
        }
    }
}
pub(super) fn media_action(msg: u32, wp: WPARAM, lp: LPARAM, playing: bool) -> Option<Command> {
    let action = match msg {
        MEDIA_BUTTON => wp as u32,
        WM_APPCOMMAND => ((lp >> 16) & 0xfff) as u32,
        WM_HOTKEY | WM_KEYDOWN => match wp as u16 {
            VK_MEDIA_NEXT_TRACK => APPCOMMAND_MEDIA_NEXTTRACK,
            VK_MEDIA_PREV_TRACK => APPCOMMAND_MEDIA_PREVIOUSTRACK,
            VK_MEDIA_PLAY_PAUSE => APPCOMMAND_MEDIA_PLAY_PAUSE,
            VK_MEDIA_STOP => APPCOMMAND_MEDIA_STOP,
            _ => return None,
        },
        _ => return None,
    };
    match action {
        APPCOMMAND_MEDIA_NEXTTRACK => Some(Command::Next),
        APPCOMMAND_MEDIA_PREVIOUSTRACK => Some(Command::Previous),
        APPCOMMAND_MEDIA_PLAY_PAUSE => Some(Command::Toggle),
        APPCOMMAND_MEDIA_PLAY if !playing => Some(Command::Toggle),
        APPCOMMAND_MEDIA_STOP | APPCOMMAND_MEDIA_PAUSE if playing => Some(Command::Toggle),
        _ => None,
    }
}
use windows_sys::Win32::UI::Controls::{
    EM_GETPASSWORDCHAR, EM_GETSEL, EM_REPLACESEL, EM_SCROLLCARET,
};

thread_local! {
    // The single Win32 EDIT control toggles between undo and redo via WM_UNDO.
    static CAN_REDO: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn text_changed() {
    CAN_REDO.set(false);
}

// Called before TranslateMessage so a handled key cannot insert a control character.
pub(super) unsafe fn handle(window: HWND, edit: HWND, key: u16) -> bool {
    let down = |vk: u16| GetKeyState(vk as i32) < 0;
    if down(VK_MENU) {
        return false; // Preserve AltGr input on international keyboards.
    }
    let ctrl = down(VK_CONTROL);
    let shift = down(VK_SHIFT);
    match (ctrl, shift, key) {
        (_, _, key) if MEDIA_KEYS.contains(&key) => {
            SendMessageW(window, WM_KEYDOWN, key as usize, 0);
        }
        (_, _, VK_RETURN | VK_ESCAPE) | (true, false, VK_K | VK_M) => {
            SendMessageW(window, WM_APP, key as usize, 0);
        }
        (true, false, VK_A) => {
            SendMessageW(edit, EM_SETSEL, 0, -1);
        }
        (true, false, VK_C | VK_INSERT | VK_X) | (false, true, VK_DELETE) => {
            if SendMessageW(edit, EM_GETPASSWORDCHAR, 0, 0) == 0 {
                let msg = if matches!(key, VK_C | VK_INSERT) {
                    WM_COPY
                } else {
                    WM_CUT
                };
                SendMessageW(edit, msg, 0, 0);
            }
        }
        (true, false, VK_V) | (false, true, VK_INSERT) => {
            SendMessageW(edit, WM_PASTE, 0, 0);
        }
        (true, _, VK_Z) | (true, false, VK_Y) => {
            let redo = shift || key == VK_Y;
            if CAN_REDO.get() == redo && SendMessageW(edit, WM_UNDO, 0, 0) != 0 {
                CAN_REDO.set(!redo);
            }
        }
        (true, false, VK_BACK | VK_DELETE) => delete_word(edit, key),
        // Native navigation (including Ctrl+Shift+arrows), selection and typing.
        _ => return false,
    }
    true
}

unsafe fn selection(edit: HWND) -> (usize, usize) {
    // Even the longest field in Spotirust is limited to 2048 UTF-16 units.
    let range = SendMessageW(edit, EM_GETSEL, 0, 0) as usize;
    (range & 0xffff, (range >> 16) & 0xffff)
}

unsafe fn delete_word(edit: HWND, key: u16) {
    let (start, end) = selection(edit);
    if start == end {
        // Ctrl is still down. Use EDIT's own word boundaries, including masked fields.
        let arrow = if key == VK_BACK { VK_LEFT } else { VK_RIGHT };
        SendMessageW(edit, WM_KEYDOWN, arrow as usize, 1);
        let (boundary, _) = selection(edit);
        if start == boundary {
            return;
        }
        SendMessageW(
            edit,
            EM_SETSEL,
            start.min(boundary),
            start.max(boundary) as isize,
        );
    }
    SendMessageW(edit, EM_REPLACESEL, 1, [0u16].as_ptr() as isize);
    SendMessageW(edit, EM_SCROLLCARET, 0, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_edit_shortcuts() {
        unsafe {
            let class = wide("Spotirust.TestKeyboard");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(event),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let parent = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                420,
                50,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            let edit = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD | ES_AUTOHSCROLL as u32,
                0,
                0,
                400,
                30,
                parent,
                null_mut(),
                instance,
                null(),
            );
            assert!(!edit.is_null());
            let text = || {
                let mut buf = [0u16; 128];
                let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
                String::from_utf16_lossy(&buf[..n as usize])
            };
            // SetKeyboardState only affects this test thread's input queue.
            let mut original = [0u8; 256];
            assert_ne!(GetKeyboardState(original.as_mut_ptr()), 0);
            let press = |key, modifiers: &[u16]| {
                let mut keys = [0u8; 256];
                for &vk in modifiers {
                    keys[vk as usize] = 0x80;
                }
                assert_ne!(SetKeyboardState(keys.as_ptr()), 0);
                let handled = handle(parent, edit, key);
                if !handled {
                    SendMessageW(edit, WM_KEYDOWN, key as usize, 1);
                }
                assert_ne!(SetKeyboardState(original.as_ptr()), 0);
                handled
            };
            let ctrl = &[VK_CONTROL];
            let both = &[VK_CONTROL, VK_SHIFT];
            let query = "şarkı 🎵 dene";
            SetWindowTextW(edit, wide(query).as_ptr());
            assert!(press(VK_A, ctrl));
            assert_eq!(selection(edit), (0, query.encode_utf16().count()));
            assert!(press(VK_BACK, ctrl));
            assert_eq!(text(), "");
            assert!(press(VK_Z, ctrl));
            assert_eq!(text(), query);
            assert!(press(VK_Y, ctrl));
            assert_eq!(text(), "");
            press(VK_Z, ctrl);
            press(VK_Z, both);
            assert_eq!(text(), "");
            press(VK_Z, ctrl);
            SendMessageW(edit, WM_CHAR, 'x' as usize, 1);
            press(VK_Y, ctrl);
            assert_eq!(text(), "x");

            SetWindowTextW(edit, wide("yeni şarkı").as_ptr());
            SendMessageW(edit, EM_SETSEL, 10, 10);
            press(VK_BACK, ctrl);
            assert_eq!(text(), "yeni ");
            SetWindowTextW(edit, wide("yeni şarkı").as_ptr());
            SendMessageW(edit, EM_SETSEL, 0, 0);
            press(VK_DELETE, ctrl);
            assert_eq!(text(), "şarkı");
            assert!(!press(VK_RIGHT, both));
            assert_eq!(selection(edit), (0, 5));
            assert!(!press(VK_A, &[VK_CONTROL, VK_MENU]));
            assert!(!press(VK_SPACE, &[]));

            SendMessageW(edit, EM_SETPASSWORDCHAR, 0x25cf, 0);
            SetWindowTextW(edit, wide("dummy").as_ptr());
            press(VK_A, ctrl);
            assert_eq!(selection(edit), (0, 5));
            assert!(press(VK_X, ctrl));
            assert_eq!(text(), "dummy");
            SendMessageW(edit, WM_CHAR, 'a' as usize, 1);
            assert_eq!(text(), "a");
            DestroyWindow(parent);
            UnregisterClassW(class.as_ptr(), instance);
        }
    }
}
