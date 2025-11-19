#[cfg(target_os = "macos")]
mod imp {
    use anyhow::{anyhow, Result};
    use core_foundation::base::{CFTypeRef, TCFType};
    use core_foundation::data::CFData;
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::{
        kCFNumberSInt64Type, CFNumber, CFNumberGetType, CFNumberGetValue,
    };
    use core_foundation::string::CFString;
    use core_graphics::display::{
        kCGNullWindowID, kCGWindowImageDefault, kCGWindowListOptionIncludingWindow,
        kCGWindowListOptionOnScreenOnly, CGWindowListCopyWindowInfo,
    };
    use core_graphics::geometry::CGRect;
    use foreign_types::ForeignType;
    use parking_lot::Mutex;
    use std::collections::HashMap;
    use std::convert::TryFrom;

    use wakfocus_core::platform::{
        CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
    };

    pub struct MacPlatform {
        window_pids: Mutex<HashMap<u64, i32>>,
    }

    impl MacPlatform {
        pub fn new() -> Self {
            Self {
                window_pids: Mutex::new(HashMap::new()),
            }
        }
    }

    impl Platform for MacPlatform {
        fn name(&self) -> &'static str {
            "macos"
        }

        fn enumerate_windows(&self) -> Result<Vec<WindowInfo>> {
            let cf_array = unsafe {
                CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID)
            };

            if cf_array.is_null() {
                return Err(anyhow!("CGWindowListCopyWindowInfo returned null"));
            }

            let key_layer = CFString::from_static_string("kCGWindowLayer");
            let key_name = CFString::from_static_string("kCGWindowName");
            let key_number = CFString::from_static_string("kCGWindowNumber");
            let key_bounds = CFString::from_static_string("kCGWindowBounds");
            let key_pid = CFString::from_static_string("kCGWindowOwnerPID");

            let mut windows = Vec::new();
            let mut pid_map = self.window_pids.lock();
            pid_map.clear();

            unsafe {
                let count = core_foundation_sys::array::CFArrayGetCount(cf_array);
                for idx in 0..count {
                    let value = core_foundation_sys::array::CFArrayGetValueAtIndex(cf_array, idx);
                    if value.is_null() {
                        continue;
                    }
                    let dict_ref = value as CFDictionaryRef;
                    let layer = cf_number_i64(dict_ref, &key_layer).unwrap_or(0);
                    if layer != 0 {
                        continue;
                    }

                    let title = match cf_string(dict_ref, &key_name) {
                        Some(title) if !title.is_empty() => title,
                        _ => continue,
                    };

                    let window_id = match cf_number_i64(dict_ref, &key_number) {
                        Some(id) => id as u64,
                        None => continue,
                    };

                    let bounds = match cf_rect(dict_ref, &key_bounds) {
                        Some(rect) => Rect {
                            x: rect.origin.x as i32,
                            y: rect.origin.y as i32,
                            width: rect.size.width as i32,
                            height: rect.size.height as i32,
                        },
                        None => continue,
                    };

                    let pid = cf_number_i64(dict_ref, &key_pid).unwrap_or_default() as i32;
                    pid_map.insert(window_id, pid);

                    windows.push(WindowInfo {
                        handle: WindowHandle::new(window_id),
                        title,
                        bounds,
                    });
                }
                core_foundation_sys::base::CFRelease(cf_array as CFTypeRef);
            }

            Ok(windows)
        }

        fn capture_region(
            &self,
            handle: WindowHandle,
            region: CaptureRegion,
        ) -> Result<FrameBuffer> {
            let rect = core_graphics::geometry::CGRect::new(
                &core_graphics::geometry::CGPoint::new(region.x as f64, region.y as f64),
                &core_graphics::geometry::CGSize::new(region.width as f64, region.height as f64),
            );

            let image = unsafe {
                core_graphics::display::CGWindowListCreateImage(
                    rect,
                    kCGWindowListOptionIncludingWindow,
                    handle.0 as u32,
                    kCGWindowImageDefault,
                )
            };

            if image.is_null() {
                return Err(anyhow!("CGWindowListCreateImage returned null"));
            }

            let cg_image = unsafe { core_graphics::image::CGImage::from_ptr(image) };
            let provider_ref = unsafe { CGImageGetDataProvider(cg_image.as_ptr()) };
            if provider_ref.is_null() {
                return Err(anyhow!("missing data provider"));
            }

            let data_ref = unsafe { CGDataProviderCopyData(provider_ref) };
            if data_ref.is_null() {
                return Err(anyhow!("unable to copy window data"));
            }

            let data = unsafe { CFData::wrap_under_create_rule(data_ref) };
            let bytes = data.bytes();

            let width = u32::try_from(cg_image.width()).unwrap_or(u32::MAX);
            let height = u32::try_from(cg_image.height()).unwrap_or(u32::MAX);

            Ok(FrameBuffer {
                width,
                height,
                pixels: bytes.to_vec(),
            })
        }

        fn focus_window(&self, handle: WindowHandle) -> Result<()> {
            let pid_map = self.window_pids.lock();
            if let Some(pid) = pid_map.get(&handle.0) {
                // Minimal placeholder: macOS accessibility focus is not implemented yet.
                // Returning success prevents crashes while we flesh out AX integration.
                tracing::debug!(
                    window = handle.0,
                    pid,
                    "macOS focus requested (not implemented)"
                );
                Ok(())
            } else {
                Err(anyhow!("unknown window handle"))
            }
        }

        fn permission_state(&self) -> PermissionState {
            if !screen_capture_permitted() {
                PermissionState::ScreenRecordingRequired
            } else {
                PermissionState::Granted
            }
        }
    }

    unsafe fn cf_number_i64(dict: CFDictionaryRef, key: &CFString) -> Option<i64> {
        let value = core_foundation_sys::dictionary::CFDictionaryGetValue(
            dict,
            key.as_concrete_TypeRef() as *const _ as *const _,
        );
        if value.is_null() {
            return None;
        }
        let number_ref = value as core_foundation::number::CFNumberRef;
        let number = CFNumber::wrap_under_get_rule(number_ref);
        if CFNumberGetType(number_ref) != kCFNumberSInt64Type {
            let mut result = 0i64;
            if CFNumberGetValue(
                number_ref,
                kCFNumberSInt64Type,
                &mut result as *mut _ as *mut _,
            ) {
                Some(result)
            } else {
                None
            }
        } else {
            number.to_i64()
        }
    }

    unsafe fn cf_string(dict: CFDictionaryRef, key: &CFString) -> Option<String> {
        let value = core_foundation_sys::dictionary::CFDictionaryGetValue(
            dict,
            key.as_concrete_TypeRef() as *const _ as *const _,
        );
        if value.is_null() {
            return None;
        }
        let string_ref = value as core_foundation::string::CFStringRef;
        let cf_string = CFString::wrap_under_get_rule(string_ref);
        Some(cf_string.to_string())
    }

    unsafe fn cf_rect(dict: CFDictionaryRef, key: &CFString) -> Option<CGRect> {
        let value = core_foundation_sys::dictionary::CFDictionaryGetValue(
            dict,
            key.as_concrete_TypeRef() as *const _ as *const _,
        );
        if value.is_null() {
            return None;
        }
        let bounds_dict = value as CFDictionaryRef;
        let cf_dict = CFDictionary::wrap_under_get_rule(bounds_dict);
        CGRect::from_dict_representation(&cf_dict)
    }

    fn screen_capture_permitted() -> bool {
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    fn request_screen_capture_access() -> bool {
        unsafe { CGRequestScreenCaptureAccess() }
    }

    /// Ask macOS to show the Screen Recording permission dialog if needed.
    /// Call this once on the main thread at startup.
    pub fn ensure_screen_capture_permission() {
        if screen_capture_permitted() {
            return;
        }

        let granted = request_screen_capture_access();
        if granted {
            tracing::info!("Screen Recording permission granted by user");
        } else {
            tracing::warn!("Screen Recording permission denied or dialog dismissed");
        }
    }

    extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
        fn CGImageGetDataProvider(
            image: core_graphics::sys::CGImageRef,
        ) -> core_graphics::sys::CGDataProviderRef;
        fn CGDataProviderCopyData(
            provider: core_graphics::sys::CGDataProviderRef,
        ) -> core_foundation::data::CFDataRef;
    }
}

#[cfg(target_os = "macos")]
pub use imp::{ensure_screen_capture_permission, MacPlatform};

#[cfg(not(target_os = "macos"))]
pub struct MacPlatform;

#[cfg(not(target_os = "macos"))]
impl MacPlatform {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(target_os = "macos"))]
impl wakfocus_core::platform::Platform for MacPlatform {
    fn name(&self) -> &'static str {
        "mac-stub"
    }

    fn enumerate_windows(&self) -> anyhow::Result<Vec<wakfocus_core::platform::WindowInfo>> {
        Ok(Vec::new())
    }

    fn capture_region(
        &self,
        _handle: wakfocus_core::platform::WindowHandle,
        _region: wakfocus_core::platform::CaptureRegion,
    ) -> anyhow::Result<wakfocus_core::platform::FrameBuffer> {
        Err(anyhow::anyhow!("mac capture unavailable on this platform"))
    }

    fn focus_window(&self, _handle: wakfocus_core::platform::WindowHandle) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("focus not supported"))
    }

    fn permission_state(&self) -> wakfocus_core::platform::PermissionState {
        wakfocus_core::platform::PermissionState::Granted
    }
}
