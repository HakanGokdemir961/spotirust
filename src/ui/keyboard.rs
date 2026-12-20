use super::*;
use std::cell::Cell;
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
