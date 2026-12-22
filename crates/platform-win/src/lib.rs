#[cfg(windows)]
mod imp {
    use anyhow::{anyhow, Result};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, IsWindowVisible, SetFocus, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    use wakfocus_core::platform::{
        PermissionState, Platform, Rect as FocusRect, WindowHandle, WindowInfo,
    };

    pub struct WindowsPlatform;

    impl WindowsPlatform {
        pub fn new() -> Self {
            Self
        }
    }

    impl Platform for WindowsPlatform {
        fn name(&self) -> &'static str {
            "windows"
        }

        fn foreground_identity(&self) -> Result<Option<String>> {
            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.0 == 0 {
                    return Ok(None);
                }
                Ok(window_info(hwnd).map(|window| window.title))
            }
        }

        fn enumerate_windows(&self) -> Result<Vec<WindowInfo>> {
            unsafe {
                let mut windows = Vec::new();
                EnumWindows(Some(enum_callback), LPARAM(&mut windows as *mut _ as isize))
                    .ok()
                    .map_err(|err| anyhow!("EnumWindows failed: {err}"))?;
                Ok(windows)
            }
        }

        fn focus_window(&self, handle: WindowHandle) -> Result<()> {
            unsafe {
                let hwnd = HWND(handle.0 as isize);
                // Restore if minimized
                ShowWindow(hwnd, SW_RESTORE);
                BringWindowToTop(hwnd)
                    .ok()
                    .map_err(|err| anyhow!("BringWindowToTop failed: {err}"))?;
                SetForegroundWindow(hwnd)
                    .ok()
                    .map_err(|err| anyhow!("SetForegroundWindow failed: {err}"))?;
                SetFocus(hwnd);
                Ok(())
            }
        }

        fn permission_state(&self) -> PermissionState {
            PermissionState::Granted
        }
    }

    unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let windows = &mut *(lparam.0 as *mut Vec<WindowInfo>);
        if IsWindowVisible(hwnd).as_bool() {
            if let Some(info) = window_info(hwnd) {
                windows.push(info);
            }
        }
        BOOL(1)
    }

    unsafe fn window_info(hwnd: HWND) -> Option<WindowInfo> {
        let length = GetWindowTextLengthW(hwnd);
        if length == 0 {
            return None;
        }

        let mut buffer = vec![0u16; length as usize + 1];
        let read = GetWindowTextW(hwnd, &mut buffer);
        if read == 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buffer[..read as usize]);

        let mut rect = RECT::default();
        if !GetWindowRect(hwnd, &mut rect).as_bool() {
            return None;
        }

        Some(WindowInfo {
            handle: WindowHandle::new(hwnd.0 as u64),
            title,
            bounds: FocusRect {
                x: rect.left,
                y: rect.top,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
            },
        })
    }
}

#[cfg(windows)]
pub use imp::WindowsPlatform;

#[cfg(not(windows))]
pub struct WindowsPlatform;

#[cfg(not(windows))]
impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(windows))]
impl wakfocus_core::platform::Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "windows-stub"
    }

    fn foreground_identity(&self) -> anyhow::Result<Option<String>> {
        Ok(None)
    }

    fn enumerate_windows(&self) -> anyhow::Result<Vec<wakfocus_core::platform::WindowInfo>> {
        Ok(Vec::new())
    }

    fn focus_window(&self, _handle: wakfocus_core::platform::WindowHandle) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("focus not supported"))
    }

    fn permission_state(&self) -> wakfocus_core::platform::PermissionState {
        wakfocus_core::platform::PermissionState::Granted
    }
}
