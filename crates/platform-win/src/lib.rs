#[cfg(windows)]
mod imp {
    use std::mem;

    use anyhow::{anyhow, Result};
    use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, IsWindowVisible, ReleaseDC, SetFocus, SetForegroundWindow, ShowWindow,
        SW_RESTORE,
    };

    use wakfocus_core::platform::{
        CaptureRegion, FrameBuffer, PermissionState, Platform, Rect as FocusRect, WindowHandle,
        WindowInfo,
    };

    #[derive(Default)]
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

        fn capture_region(
            &self,
            handle: WindowHandle,
            region: CaptureRegion,
        ) -> Result<FrameBuffer> {
            unsafe { capture_region_impl(handle, region) }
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

        fn permission_state(&self, _needs_capture: bool) -> PermissionState {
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

    unsafe fn capture_region_impl(
        handle: WindowHandle,
        region: CaptureRegion,
    ) -> Result<FrameBuffer> {
        let hwnd = HWND(handle.0 as isize);
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect)
            .ok()
            .map_err(|err| anyhow!("GetWindowRect failed: {err}"))?;

        let width = region.width as i32;
        let height = region.height as i32;
        if width <= 0 || height <= 0 {
            return Err(anyhow!("invalid capture size"));
        }

        let hdc_window = windows::Win32::UI::WindowsAndMessaging::GetWindowDC(hwnd);
        if hdc_window.0 == 0 {
            return Err(anyhow!("GetWindowDC failed"));
        }
        let hdc_mem = CreateCompatibleDC(hdc_window);
        if hdc_mem.0 == 0 {
            ReleaseDC(hwnd, hdc_window);
            return Err(anyhow!("CreateCompatibleDC failed"));
        }

        let hbitmap = CreateCompatibleBitmap(hdc_window, width, height);
        if hbitmap.0 == 0 {
            DeleteDC(hdc_mem);
            ReleaseDC(hwnd, hdc_window);
            return Err(anyhow!("CreateCompatibleBitmap failed"));
        }

        let old = SelectObject(hdc_mem, hbitmap);

        let src_x = region.x;
        let src_y = region.y;

        let copied = BitBlt(
            hdc_mem, 0, 0, width, height, hdc_window, src_x, src_y, SRCCOPY,
        )
        .ok()
        .map_err(|err| anyhow!("BitBlt failed: {err}"));
        if let Err(error) = copied {
            SelectObject(hdc_mem, old);
            DeleteObject(HANDLE(hbitmap.0));
            DeleteDC(hdc_mem);
            ReleaseDC(hwnd, hdc_window);
            return Err(error);
        }

        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: windows::Win32::Graphics::Gdi::BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };

        SelectObject(hdc_mem, old);
        let rows = GetDIBits(
            hdc_mem,
            hbitmap,
            0,
            height as u32,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        DeleteObject(HANDLE(hbitmap.0));
        DeleteDC(hdc_mem);
        ReleaseDC(hwnd, hdc_window);
        if rows != height {
            return Err(anyhow!("GetDIBits failed"));
        }

        Ok(FrameBuffer {
            width: width as u32,
            height: height as u32,
            pixels: buffer,
        })
    }
}

#[cfg(windows)]
pub use imp::WindowsPlatform;

#[cfg(not(windows))]
#[derive(Default)]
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

    fn capture_region(
        &self,
        _handle: wakfocus_core::platform::WindowHandle,
        _region: wakfocus_core::platform::CaptureRegion,
    ) -> anyhow::Result<wakfocus_core::platform::FrameBuffer> {
        Err(anyhow::anyhow!(
            "windows capture unavailable on this platform"
        ))
    }

    fn focus_window(&self, _handle: wakfocus_core::platform::WindowHandle) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("focus not supported"))
    }

    fn permission_state(&self, _needs_capture: bool) -> wakfocus_core::platform::PermissionState {
        wakfocus_core::platform::PermissionState::Granted
    }
}
