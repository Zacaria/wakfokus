#[cfg(target_os = "macos")]
mod imp {
    #![allow(unexpected_cfgs)]
    use anyhow::{anyhow, Result};
    use cocoa::appkit::{NSApplicationActivateIgnoringOtherApps, NSRunningApplication};
    use cocoa::base::nil;
    use cocoa::foundation::NSUInteger;
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
    use core_foundation::boolean::CFBoolean;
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
    use core_graphics::geometry::{CGPoint, CGRect, CGSize};
    use foreign_types::ForeignType;
    use libc::pid_t;
    use objc::{msg_send, sel, sel_impl};
    use parking_lot::Mutex;
    use std::collections::{HashMap, HashSet};
    use std::ffi::c_void;
    use std::ptr;

    use wakfocus_core::platform::{
        CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
    };

    type AXUIElementRef = *mut c_void;
    type AXValueRef = *mut c_void;
    type AXError = i32;
    type AXValueType = i32;
    const K_AX_ERROR_SUCCESS: AXError = 0;
    const K_AX_ERROR_API_DISABLED: AXError = -25211;
    const K_AX_VALUE_CGPOINT_TYPE: AXValueType = 1;
    const K_AX_VALUE_CGSIZE_TYPE: AXValueType = 2;
    const GEOMETRY_TOLERANCE: u32 = 16;
    const NS_APPLICATION_ACTIVATE_ALL_WINDOWS: NSUInteger = 1 << 0;
    const NS_APPLICATION_ACTIVATE_IGNORING_OTHER_APPS: NSUInteger = 1 << 1;

    #[derive(Clone, Copy, Debug)]
    struct WindowGeometry {
        origin_x: i32,
        origin_y: i32,
        width: i32,
        height: i32,
    }

    impl WindowGeometry {
        fn new(origin_x: i32, origin_y: i32, width: i32, height: i32) -> Self {
            Self {
                origin_x,
                origin_y,
                width,
                height,
            }
        }

        fn from_ax(position: CGPoint, size: CGSize) -> Self {
            Self::new(
                position.x.round() as i32,
                position.y.round() as i32,
                size.width.round() as i32,
                size.height.round() as i32,
            )
        }

        fn approx_equals(&self, other: &Self) -> bool {
            let close = |a: i32, b: i32| a.abs_diff(b) <= GEOMETRY_TOLERANCE;
            close(self.origin_x, other.origin_x)
                && close(self.origin_y, other.origin_y)
                && close(self.width, other.width)
                && close(self.height, other.height)
        }
    }

    #[derive(Default)]
    pub struct MacPlatform {
        window_pids: Mutex<HashMap<u64, i32>>,
        window_origins: Mutex<HashMap<u64, (i32, i32)>>,
        window_sizes: Mutex<HashMap<u64, (i32, i32)>>,
        window_titles: Mutex<HashMap<u64, String>>,
        inspected_pids: Mutex<HashSet<i32>>,
    }

    impl MacPlatform {
        pub fn new() -> Self {
            Self {
                window_pids: Mutex::new(HashMap::new()),
                window_origins: Mutex::new(HashMap::new()),
                window_sizes: Mutex::new(HashMap::new()),
                window_titles: Mutex::new(HashMap::new()),
                inspected_pids: Mutex::new(HashSet::new()),
            }
        }

        fn window_geometry(&self, handle: WindowHandle) -> Option<WindowGeometry> {
            let origin = {
                let map = self.window_origins.lock();
                map.get(&handle.0).copied()
            };
            let size = {
                let map = self.window_sizes.lock();
                map.get(&handle.0).copied()
            };
            match (origin, size) {
                (Some((x, y)), Some((w, h))) => Some(WindowGeometry::new(x, y, w, h)),
                _ => None,
            }
        }

        fn inspect_pid_ax_tree(&self, pid: i32) {
            let should_dump = {
                let mut inspected = self.inspected_pids.lock();
                inspected.insert(pid)
            };
            if !should_dump {
                return;
            }
            if let Err(err) = dump_ax_tree(pid) {
                tracing::warn!(pid, %err, "failed to dump AX tree");
            }
        }
    }

    fn is_wakfocus_overlay_window(owner: &str, title: &str) -> bool {
        owner == "WakFocus"
            && (title == "WakFocus Overlay" || title.starts_with("WakFocus Kikimeter"))
    }

    fn wakfu_owner(owner: &str) -> bool {
        owner.eq_ignore_ascii_case("wakfu") || owner.eq_ignore_ascii_case("wakfuclient")
    }

    // Cache one AX window list per Wakfu process for this enumeration only.
    fn title_for_untitled_wakfu(
        owner: &str,
        pid: i32,
        rect: CGRect,
        cache: &mut HashMap<i32, Vec<(WindowGeometry, String)>>,
    ) -> Option<String> {
        if !wakfu_owner(owner) || !accessibility_trusted() {
            return None;
        }
        let titles = cache.entry(pid).or_insert_with(|| {
            let mut result = Vec::new();
            unsafe {
                let app = AXUIElementCreateApplication(pid);
                if app.is_null() {
                    return result;
                }
                AXUIElementSetMessagingTimeout(app, 0.25);
                let windows =
                    ax_window_array(app, &CFString::from_static_string("AXWindows"), "AXWindows");
                if let Ok(Some(windows)) = windows {
                    let pos = CFString::from_static_string("AXPosition");
                    let size = CFString::from_static_string("AXSize");
                    let title = CFString::from_static_string("AXTitle");
                    for i in 0..windows.len() {
                        if let Some(item) = windows.get(i) {
                            let window = *item as AXUIElementRef;
                            if let (Ok(Some(geometry)), Ok(Some(name))) = (
                                ax_window_geometry(window, &pos, &size),
                                ax_window_title(window, &title),
                            ) {
                                if !name.trim().is_empty() {
                                    result.push((geometry, name));
                                }
                            }
                        }
                    }
                }
                CFRelease(app as CFTypeRef);
            }
            result
        });
        let geometry = WindowGeometry::from_ax(rect.origin, rect.size);
        titles
            .iter()
            .find(|(candidate, _)| candidate.approx_equals(&geometry))
            .map(|(_, title)| title.clone())
    }

    impl Platform for MacPlatform {
        fn name(&self) -> &'static str {
            "macos"
        }

        fn foreground_identity(&self) -> Result<Option<String>> {
            let cf_array = unsafe {
                CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID)
            };
            if cf_array.is_null() {
                return Err(anyhow!("CGWindowListCopyWindowInfo returned null"));
            }

            let key_layer = CFString::from_static_string("kCGWindowLayer");
            let key_name = CFString::from_static_string("kCGWindowName");
            let key_owner = CFString::from_static_string("kCGWindowOwnerName");
            let mut foreground = None;
            let key_pid = CFString::from_static_string("kCGWindowOwnerPID");
            let key_bounds = CFString::from_static_string("kCGWindowBounds");
            let mut ax_cache = HashMap::new();

            unsafe {
                let count = core_foundation_sys::array::CFArrayGetCount(cf_array);
                for idx in 0..count {
                    let value = core_foundation_sys::array::CFArrayGetValueAtIndex(cf_array, idx);
                    if value.is_null() {
                        continue;
                    }
                    let dict_ref = value as CFDictionaryRef;
                    if cf_number_i64(dict_ref, &key_layer).unwrap_or(0) != 0 {
                        continue;
                    }

                    let mut title = cf_string(dict_ref, &key_name).unwrap_or_default();
                    let owner = cf_string(dict_ref, &key_owner).unwrap_or_default();
                    if title.trim().is_empty() && wakfu_owner(&owner) {
                        if let Some(rect) = cf_rect(dict_ref, &key_bounds) {
                            let pid = cf_number_i64(dict_ref, &key_pid).unwrap_or_default() as i32;
                            title = title_for_untitled_wakfu(&owner, pid, rect, &mut ax_cache)
                                .unwrap_or_default();
                        }
                    }
                    if is_wakfocus_overlay_window(&owner, &title) {
                        continue;
                    }
                    foreground = [title, owner]
                        .into_iter()
                        .find(|identity| !identity.trim().is_empty());
                    if foreground.is_some() {
                        break;
                    }
                }
                core_foundation_sys::base::CFRelease(cf_array as CFTypeRef);
            }

            Ok(foreground)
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

            let key_owner = CFString::from_static_string("kCGWindowOwnerName");
            let mut ax_cache = HashMap::new();
            let mut windows = Vec::new();
            let mut pid_map = self.window_pids.lock();
            let mut origin_map = self.window_origins.lock();
            let mut size_map = self.window_sizes.lock();
            let mut title_map = self.window_titles.lock();
            pid_map.clear();
            origin_map.clear();
            size_map.clear();
            title_map.clear();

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

                    let mut title = cf_string(dict_ref, &key_name).unwrap_or_default();
                    if title.trim().is_empty() {
                        let owner = cf_string(dict_ref, &key_owner).unwrap_or_default();
                        if wakfu_owner(&owner) {
                            if let Some(rect) = cf_rect(dict_ref, &key_bounds) {
                                let pid =
                                    cf_number_i64(dict_ref, &key_pid).unwrap_or_default() as i32;
                                title = title_for_untitled_wakfu(&owner, pid, rect, &mut ax_cache)
                                    .unwrap_or_default();
                            }
                        }
                    }
                    if title.trim().is_empty() {
                        continue;
                    }

                    let window_id = match cf_number_i64(dict_ref, &key_number) {
                        Some(id) => id as u64,
                        None => continue,
                    };

                    let bounds = match cf_rect(dict_ref, &key_bounds) {
                        Some(rect) => {
                            let origin_x = rect.origin.x.round() as i32;
                            let origin_y = rect.origin.y.round() as i32;
                            let width = rect.size.width.round() as i32;
                            let height = rect.size.height.round() as i32;
                            origin_map.insert(window_id, (origin_x, origin_y));
                            size_map.insert(window_id, (width, height));
                            Rect {
                                x: 0,
                                y: 0,
                                width,
                                height,
                            }
                        }
                        None => continue,
                    };

                    let pid = cf_number_i64(dict_ref, &key_pid).unwrap_or_default() as i32;
                    pid_map.insert(window_id, pid);
                    title_map.insert(window_id, title.clone());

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
            // Convert window-relative coordinates into screen coordinates using
            // the origin captured during window enumeration.
            let (origin_x, origin_y) = {
                let map = self.window_origins.lock();
                map.get(&handle.0)
                    .copied()
                    .ok_or_else(|| anyhow!("Fenêtre introuvable. Ouvrez Wakfu puis réessayez."))?
            };

            let rect = core_graphics::geometry::CGRect::new(
                &core_graphics::geometry::CGPoint::new(
                    (origin_x + region.x) as f64,
                    (origin_y + region.y) as f64,
                ),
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
            // Refresh window metadata to avoid stale PID/geometry before focusing.
            if let Err(err) = self.enumerate_windows() {
                tracing::warn!(handle = handle.0, %err, "window refresh failed before focus");
            }

            let pid = {
                let map = self.window_pids.lock();
                map.get(&handle.0).copied()
            }
            .ok_or_else(|| anyhow!("unknown window handle"))?;

            let expected_title = {
                let map = self.window_titles.lock();
                map.get(&handle.0).cloned()
            };

            if !accessibility_trusted() {
                return Err(anyhow!(
                "Autorisez WakFocus dans Confidentialité > Accessibilité pour activer le focus."
            ));
            }

            if tracing::enabled!(tracing::Level::TRACE) {
                self.inspect_pid_ax_tree(pid);
            }
            tracing::trace!(handle = handle.0, pid, "activating target process");
            activate_process(pid)?;

            let geometry = self.window_geometry(handle);

            let focus_result =
                focus_via_accessibility(pid, handle.0, geometry, expected_title.as_deref());
            if let Err(err) = focus_result {
                tracing::warn!(handle = handle.0, %err, "AX focus failed after activation");
                // Retry once after a fresh enumeration to handle transient AXWindow exposure.
                let _ = self.enumerate_windows();
                let geometry_retry = self.window_geometry(handle);
                let expected_title_retry = {
                    let map = self.window_titles.lock();
                    map.get(&handle.0).cloned()
                };
                focus_via_accessibility(
                    pid,
                    handle.0,
                    geometry_retry,
                    expected_title_retry.as_deref(),
                )?;
            }

            unsafe {
                let app = NSRunningApplication::runningApplicationWithProcessIdentifier(
                    nil,
                    pid as pid_t,
                );
                if !app.is_null() {
                    let _: () =
                        msg_send![app, activateWithOptions: NSApplicationActivateIgnoringOtherApps];
                }
            }

            Ok(())
        }

        fn permission_state(&self, needs_capture: bool) -> PermissionState {
            if needs_capture && !screen_capture_permitted() {
                PermissionState::ScreenRecordingRequired
            } else if !accessibility_trusted() {
                PermissionState::AccessibilityRequired
            } else {
                PermissionState::Granted
            }
        }
    }

    fn dump_ax_tree(pid: i32) -> Result<()> {
        unsafe {
            let app = AXUIElementCreateApplication(pid);
            if app.is_null() {
                return Err(anyhow!("AXUIElementCreateApplication returned null"));
            }
            let windows_attr = CFString::from_static_string("AXWindows");
            log_ax_window_array(app, pid, &windows_attr, "AXWindows")?;
            let all_attr = CFString::from_static_string("AXAllWindows");
            log_ax_window_array(app, pid, &all_attr, "AXAllWindows")?;
            let main_attr = CFString::from_static_string("AXMainWindow");
            log_single_window(app, pid, &main_attr, "AXMainWindow")?;
            CFRelease(app as CFTypeRef);
        }
        Ok(())
    }

    fn log_ax_window_array(
        app: AXUIElementRef,
        pid: i32,
        attr: &CFString,
        source: &str,
    ) -> Result<()> {
        if let Some(array) = ax_window_array(app, attr, source)? {
            tracing::info!(pid, source, count = array.len(), "dumping AX window array");
            for idx in 0..array.len() {
                if let Some(item) = array.get(idx) {
                    log_ax_window(*item as AXUIElementRef, pid, source, idx as usize)?;
                }
            }
        }
        Ok(())
    }

    fn log_single_window(app: AXUIElementRef, pid: i32, attr: &CFString, name: &str) -> Result<()> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status = AXUIElementCopyAttributeValue(app, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS || value.is_null() {
                tracing::trace!(pid, attr = name, status, "AX single attribute unavailable");
                return Ok(());
            }
            let window = value as AXUIElementRef;
            log_ax_window(window, pid, name, 0)?;
            CFRelease(value);
        }
        Ok(())
    }

    fn log_ax_window(ax_window: AXUIElementRef, pid: i32, source: &str, idx: usize) -> Result<()> {
        let number_attr = CFString::from_static_string("AXWindowNumber");
        let title_attr = CFString::from_static_string("AXTitle");
        let role_attr = CFString::from_static_string("AXRole");
        let subrole_attr = CFString::from_static_string("AXSubrole");
        let position_attr = CFString::from_static_string("AXPosition");
        let size_attr = CFString::from_static_string("AXSize");

        let number = ax_window_number(ax_window, &number_attr)?.unwrap_or(0);
        let title = ax_string_attr(ax_window, &title_attr, "AXTitle")?.unwrap_or_default();
        let role = ax_string_attr(ax_window, &role_attr, "AXRole")?.unwrap_or_default();
        let subrole = ax_string_attr(ax_window, &subrole_attr, "AXSubrole")?.unwrap_or_default();
        let geometry = ax_window_geometry(ax_window, &position_attr, &size_attr)?
            .map(|geom| format!("{:?}", geom));

        tracing::info!(
            pid,
            source,
            idx,
            number,
            title,
            role,
            subrole,
            geometry,
            "AX window entry"
        );
        Ok(())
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

    pub fn ensure_accessibility_permission() {
        if accessibility_trusted() {
            return;
        }

        unsafe {
            let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
            let value = CFBoolean::true_value();
            let dict = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), value.as_CFType())]);
            AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef());
        }
    }

    fn accessibility_trusted() -> bool {
        unsafe { AXIsProcessTrustedWithOptions(ptr::null()) }
    }

    fn focus_via_accessibility(
        pid: i32,
        window_id: u64,
        geometry: Option<WindowGeometry>,
        expected_title: Option<&str>,
    ) -> Result<()> {
        unsafe {
            let app = AXUIElementCreateApplication(pid);
            if app.is_null() {
                return Err(anyhow!("AXUIElementCreateApplication returned null"));
            }

            if let Err(error) = set_ax_frontmost(app) {
                tracing::warn!(%error, "unable to set application frontmost");
            }
            let result = (|| {
                let window_number_attr = CFString::from_static_string("AXWindowNumber");
                let focused_attr = CFString::from_static_string("AXFocusedWindow");
                let main_attr = CFString::from_static_string("AXMainWindow");
                let window_focused_attr = CFString::from_static_string("AXFocused");
                let window_main_attr = CFString::from_static_string("AXMain");
                let raise_action = CFString::from_static_string("AXRaise");
                let position_attr = CFString::from_static_string("AXPosition");
                let size_attr = CFString::from_static_string("AXSize");
                let title_attr = CFString::from_static_string("AXTitle");
                let bool_true = CFBoolean::true_value();

                let windows_attr = CFString::from_static_string("AXWindows");
                if let Some(array) = ax_window_array(app, &windows_attr, "AXWindows")? {
                    if focus_from_window_array(
                        app,
                        &array,
                        "AXWindows",
                        window_id,
                        geometry.as_ref(),
                        expected_title,
                        &window_number_attr,
                        &focused_attr,
                        &main_attr,
                        &window_focused_attr,
                        &window_main_attr,
                        &raise_action,
                        &position_attr,
                        &size_attr,
                        &title_attr,
                        &bool_true,
                    )? {
                        return Ok(());
                    }
                }

                let all_attr = CFString::from_static_string("AXAllWindows");
                if let Some(array) = ax_window_array(app, &all_attr, "AXAllWindows")? {
                    if focus_from_window_array(
                        app,
                        &array,
                        "AXAllWindows",
                        window_id,
                        geometry.as_ref(),
                        expected_title,
                        &window_number_attr,
                        &focused_attr,
                        &main_attr,
                        &window_focused_attr,
                        &window_main_attr,
                        &raise_action,
                        &position_attr,
                        &size_attr,
                        &title_attr,
                        &bool_true,
                    )? {
                        return Ok(());
                    }
                }

                if focus_from_system_windows(
                    app,
                    window_id,
                    geometry.as_ref(),
                    expected_title,
                    &window_number_attr,
                    &focused_attr,
                    &main_attr,
                    &window_focused_attr,
                    &window_main_attr,
                    &raise_action,
                    &position_attr,
                    &size_attr,
                    &title_attr,
                    &bool_true,
                )? {
                    return Ok(());
                }

                tracing::warn!(
                    handle = window_id,
                    geometry = geometry.is_some(),
                    "AX window not found"
                );
                Err(anyhow!("AX window not found"))
            })();

            CFRelease(app as CFTypeRef);
            result
        }
    }

    fn activate_process(pid: i32) -> Result<()> {
        unsafe {
            let app =
                NSRunningApplication::runningApplicationWithProcessIdentifier(nil, pid as pid_t);
            if app.is_null() {
                return Err(anyhow!(
                    "unable to locate NSRunningApplication for pid {pid}"
                ));
            }
            let options =
                NS_APPLICATION_ACTIVATE_ALL_WINDOWS | NS_APPLICATION_ACTIVATE_IGNORING_OTHER_APPS;
            let _: () = msg_send![app, activateWithOptions: options];
            Ok(())
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Pass the existing AX matching and focus attributes through unchanged"
    )]
    fn focus_from_system_windows(
        app: AXUIElementRef,
        window_id: u64,
        geometry: Option<&WindowGeometry>,
        expected_title: Option<&str>,
        window_number_attr: &CFString,
        focused_attr: &CFString,
        main_attr: &CFString,
        window_focused_attr: &CFString,
        window_main_attr: &CFString,
        raise_action: &CFString,
        position_attr: &CFString,
        size_attr: &CFString,
        title_attr: &CFString,
        bool_true: &CFBoolean,
    ) -> Result<bool> {
        unsafe {
            let system = AXUIElementCreateSystemWide();
            if system.is_null() {
                tracing::trace!("system-wide AX element unavailable");
                return Ok(false);
            }

            let result = (|| {
                let windows_attr = CFString::from_static_string("AXWindows");
                if let Some(array) = ax_window_array(system, &windows_attr, "System.AXWindows")? {
                    if focus_from_window_array(
                        app,
                        &array,
                        "System.AXWindows",
                        window_id,
                        geometry,
                        expected_title,
                        window_number_attr,
                        focused_attr,
                        main_attr,
                        window_focused_attr,
                        window_main_attr,
                        raise_action,
                        position_attr,
                        size_attr,
                        title_attr,
                        bool_true,
                    )? {
                        return Ok(true);
                    }
                }

                let all_attr = CFString::from_static_string("AXAllWindows");
                if let Some(array) = ax_window_array(system, &all_attr, "System.AXAllWindows")? {
                    if focus_from_window_array(
                        app,
                        &array,
                        "System.AXAllWindows",
                        window_id,
                        geometry,
                        expected_title,
                        window_number_attr,
                        focused_attr,
                        main_attr,
                        window_focused_attr,
                        window_main_attr,
                        raise_action,
                        position_attr,
                        size_attr,
                        title_attr,
                        bool_true,
                    )? {
                        return Ok(true);
                    }
                }

                Ok(false)
            })();

            CFRelease(system as CFTypeRef);
            result
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Window matching and focus require the existing AX attributes"
    )]
    fn focus_from_window_array(
        app: AXUIElementRef,
        array: &CFArray<CFTypeRef>,
        source: &str,
        window_id: u64,
        geometry: Option<&WindowGeometry>,
        expected_title: Option<&str>,
        window_number_attr: &CFString,
        focused_attr: &CFString,
        main_attr: &CFString,
        window_focused_attr: &CFString,
        window_main_attr: &CFString,
        raise_action: &CFString,
        position_attr: &CFString,
        size_attr: &CFString,
        title_attr: &CFString,
        bool_true: &CFBoolean,
    ) -> Result<bool> {
        if array.is_empty() {
            tracing::trace!(source = source, "AX window array empty");
            return Ok(false);
        }

        tracing::trace!(
            source = source,
            count = array.len(),
            "scanning AX window array"
        );

        for idx in 0..array.len() {
            let Some(item) = array.get(idx) else {
                continue;
            };
            let ax_window = *item as AXUIElementRef;
            if ax_window.is_null() {
                continue;
            }

            let match_source = match window_matches(
                ax_window,
                window_number_attr,
                window_id,
                geometry,
                position_attr,
                size_attr,
                expected_title,
                title_attr,
            )? {
                Some(kind) => kind,
                None => {
                    tracing::trace!(
                        handle = window_id,
                        idx,
                        source = source,
                        "AX window mismatch"
                    );
                    continue;
                }
            };

            let match_kind = match match_source {
                MatchSource::WindowId => "window_id",
                MatchSource::Geometry => "geometry",
                MatchSource::Title => "title",
            };
            tracing::trace!(
                handle = window_id,
                idx,
                source = source,
                match_kind,
                "focusing matched AX window"
            );

            focus_ax_window(
                app,
                ax_window,
                focused_attr,
                main_attr,
                window_focused_attr,
                window_main_attr,
                raise_action,
                bool_true,
            )?;
            return Ok(true);
        }

        if let Some(first) = array.get(0) {
            tracing::trace!(
                handle = window_id,
                count = array.len(),
                source = source,
                "no AX window match, focusing first entry"
            );
            let ax_window = *first as AXUIElementRef;
            if !ax_window.is_null() {
                focus_ax_window(
                    app,
                    ax_window,
                    focused_attr,
                    main_attr,
                    window_focused_attr,
                    window_main_attr,
                    raise_action,
                    bool_true,
                )?;
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn set_ax_frontmost(app: AXUIElementRef) -> Result<()> {
        let attr = CFString::from_static_string("AXFrontmost");
        let value = CFBoolean::true_value();
        unsafe {
            ax_error(
                AXUIElementSetAttributeValue(app, attr.as_concrete_TypeRef(), value.as_CFTypeRef()),
                "AXFrontmost",
            )
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Focusing requires separate application and window AX attributes"
    )]
    fn focus_ax_window(
        app: AXUIElementRef,
        ax_window: AXUIElementRef,
        focused_attr: &CFString,
        main_attr: &CFString,
        window_focused_attr: &CFString,
        window_main_attr: &CFString,
        raise_action: &CFString,
        bool_true: &CFBoolean,
    ) -> Result<()> {
        unsafe {
            ax_error(
                AXUIElementPerformAction(ax_window, raise_action.as_concrete_TypeRef()),
                "AXRaise",
            )?;
            if let Err(error) = set_ax_frontmost(app) {
                tracing::warn!(%error, "unable to set application frontmost");
            }
            for (element, attribute, value, name) in [
                (
                    ax_window,
                    window_focused_attr,
                    bool_true.as_CFTypeRef(),
                    "AXFocused",
                ),
                (
                    ax_window,
                    window_main_attr,
                    bool_true.as_CFTypeRef(),
                    "AXMain",
                ),
                (app, focused_attr, ax_window as CFTypeRef, "AXFocusedWindow"),
                (app, main_attr, ax_window as CFTypeRef, "AXMainWindow"),
            ] {
                if let Err(error) = ax_error(
                    AXUIElementSetAttributeValue(element, attribute.as_concrete_TypeRef(), value),
                    name,
                ) {
                    tracing::debug!(%error, "optional AX attribute unavailable");
                }
            }
        }
        Ok(())
    }

    fn ax_window_array(
        app: AXUIElementRef,
        attr: &CFString,
        name: &str,
    ) -> Result<Option<CFArray<CFTypeRef>>> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status = AXUIElementCopyAttributeValue(app, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS {
                if status == K_AX_ERROR_API_DISABLED {
                    return Err(ax_permission_error(status, name));
                }
                tracing::trace!(attr = name, status, "AX attribute unavailable");
                return Ok(None);
            }
            if value.is_null() {
                tracing::trace!(attr = name, "AX attribute returned null value");
                return Ok(None);
            }
            Ok(Some(CFArray::wrap_under_create_rule(value as CFArrayRef)))
        }
    }

    enum MatchSource {
        WindowId,
        Geometry,
        Title,
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Match the window by ID, title or geometry using their AX attributes"
    )]
    fn window_matches(
        ax_window: AXUIElementRef,
        attr: &CFString,
        target: u64,
        geometry: Option<&WindowGeometry>,
        position_attr: &CFString,
        size_attr: &CFString,
        expected_title: Option<&str>,
        title_attr: &CFString,
    ) -> Result<Option<MatchSource>> {
        if let Some(number) = ax_window_number(ax_window, attr)? {
            if number == target {
                return Ok(Some(MatchSource::WindowId));
            }
        }

        if let (Some(expected), Some(actual)) =
            (expected_title, ax_window_title(ax_window, title_attr)?)
        {
            if actual == expected {
                return Ok(Some(MatchSource::Title));
            }
        }

        if let Some(expected) = geometry {
            if let Some(actual) = ax_window_geometry(ax_window, position_attr, size_attr)? {
                if actual.approx_equals(expected) {
                    return Ok(Some(MatchSource::Geometry));
                }
            }
        }

        Ok(None)
    }

    fn ax_window_number(ax_window: AXUIElementRef, attr: &CFString) -> Result<Option<u64>> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status =
                AXUIElementCopyAttributeValue(ax_window, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS || value.is_null() {
                if status == K_AX_ERROR_API_DISABLED {
                    return Err(ax_permission_error(status, "AXWindowNumber"));
                }
                return Ok(None);
            }
            let number =
                CFNumber::wrap_under_create_rule(value as core_foundation::number::CFNumberRef);
            Ok(number.to_i64().map(|n| n as u64))
        }
    }

    fn ax_window_geometry(
        ax_window: AXUIElementRef,
        position_attr: &CFString,
        size_attr: &CFString,
    ) -> Result<Option<WindowGeometry>> {
        let position = ax_point(ax_window, position_attr, "AXPosition")?;
        let size = ax_size(ax_window, size_attr, "AXSize")?;
        match (position, size) {
            (Some(pos), Some(sz)) => Ok(Some(WindowGeometry::from_ax(pos, sz))),
            _ => Ok(None),
        }
    }

    fn ax_window_title(ax_window: AXUIElementRef, title_attr: &CFString) -> Result<Option<String>> {
        ax_string_attr(ax_window, title_attr, "AXTitle")
    }

    fn ax_point(
        ax_window: AXUIElementRef,
        attr: &CFString,
        attr_name: &str,
    ) -> Result<Option<CGPoint>> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status =
                AXUIElementCopyAttributeValue(ax_window, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS || value.is_null() {
                if status == K_AX_ERROR_API_DISABLED {
                    return Err(ax_permission_error(status, attr_name));
                }
                return Ok(None);
            }
            let ax_value = value as AXValueRef;
            if AXValueGetType(ax_value) != K_AX_VALUE_CGPOINT_TYPE {
                CFRelease(value);
                return Ok(None);
            }
            let mut point = CGPoint::new(0.0, 0.0);
            let valid = AXValueGetValue(
                ax_value,
                K_AX_VALUE_CGPOINT_TYPE,
                &mut point as *mut _ as *mut c_void,
            );
            CFRelease(value);
            Ok(valid.then_some(point))
        }
    }

    fn ax_string_attr(
        ax_window: AXUIElementRef,
        attr: &CFString,
        attr_name: &str,
    ) -> Result<Option<String>> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status =
                AXUIElementCopyAttributeValue(ax_window, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS || value.is_null() {
                if status == K_AX_ERROR_API_DISABLED {
                    return Err(ax_permission_error(status, attr_name));
                }
                return Ok(None);
            }
            let cf_string =
                CFString::wrap_under_create_rule(value as core_foundation::string::CFStringRef);
            Ok(Some(cf_string.to_string()))
        }
    }

    fn ax_size(
        ax_window: AXUIElementRef,
        attr: &CFString,
        attr_name: &str,
    ) -> Result<Option<CGSize>> {
        unsafe {
            let mut value: CFTypeRef = ptr::null_mut();
            let status =
                AXUIElementCopyAttributeValue(ax_window, attr.as_concrete_TypeRef(), &mut value);
            if status != K_AX_ERROR_SUCCESS || value.is_null() {
                if status == K_AX_ERROR_API_DISABLED {
                    return Err(ax_permission_error(status, attr_name));
                }
                return Ok(None);
            }
            let ax_value = value as AXValueRef;
            if AXValueGetType(ax_value) != K_AX_VALUE_CGSIZE_TYPE {
                CFRelease(value);
                return Ok(None);
            }
            let mut size = CGSize::new(0.0, 0.0);
            let valid = AXValueGetValue(
                ax_value,
                K_AX_VALUE_CGSIZE_TYPE,
                &mut size as *mut _ as *mut c_void,
            );
            CFRelease(value);
            Ok(valid.then_some(size))
        }
    }

    fn ax_error(code: AXError, context: &str) -> Result<()> {
        if code == K_AX_ERROR_SUCCESS {
            Ok(())
        } else if code == K_AX_ERROR_API_DISABLED {
            Err(anyhow!(
                "Autorisez WakFocus dans Confidentialité > Accessibilité (code {code})"
            ))
        } else {
            Err(anyhow!("{context} failed with AX error {code}"))
        }
    }

    fn ax_permission_error(code: AXError, attr: &str) -> anyhow::Error {
        if code == K_AX_ERROR_API_DISABLED {
            anyhow!(
                "Autorisez WakFocus dans Confidentialité > Accessibilité pour activer le focus."
            )
        } else {
            anyhow!("{attr} attribute unavailable (error {code})")
        }
    }

    extern "C" {
        static kAXTrustedCheckOptionPrompt: core_foundation::string::CFStringRef;

        fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
        fn AXUIElementCreateApplication(pid: pid_t) -> AXUIElementRef;
        fn AXUIElementCreateSystemWide() -> AXUIElementRef;
        fn AXUIElementCopyAttributeValue(
            element: AXUIElementRef,
            attribute: core_foundation::string::CFStringRef,
            value: *mut CFTypeRef,
        ) -> AXError;
        fn AXUIElementSetAttributeValue(
            element: AXUIElementRef,
            attribute: core_foundation::string::CFStringRef,
            value: CFTypeRef,
        ) -> AXError;
        fn AXUIElementPerformAction(
            element: AXUIElementRef,
            action: core_foundation::string::CFStringRef,
        ) -> AXError;
        fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, timeout: f32) -> AXError;
        fn CGImageGetDataProvider(
            image: core_graphics::sys::CGImageRef,
        ) -> core_graphics::sys::CGDataProviderRef;
        fn CGDataProviderCopyData(
            provider: core_graphics::sys::CGDataProviderRef,
        ) -> core_foundation::data::CFDataRef;
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
        fn AXValueGetType(value: AXValueRef) -> AXValueType;
        fn AXValueGetValue(value: AXValueRef, theType: AXValueType, valuePtr: *mut c_void) -> bool;
    }

    #[cfg(test)]
    mod tests {
        use super::is_wakfocus_overlay_window;

        #[test]
        fn only_companion_overlays_are_skipped_for_foreground_detection() {
            assert!(is_wakfocus_overlay_window("WakFocus", "WakFocus Overlay"));
            assert!(is_wakfocus_overlay_window("WakFocus", "WakFocus Kikimeter"));
            assert!(is_wakfocus_overlay_window(
                "WakFocus",
                "WakFocus Kikimeter Handle"
            ));
            assert!(!is_wakfocus_overlay_window("WakFocus", "WakFocus"));
            assert!(!is_wakfocus_overlay_window("java", "WakFocus Kikimeter"));
        }
    }
}

#[cfg(target_os = "macos")]
pub use imp::{ensure_accessibility_permission, ensure_screen_capture_permission, MacPlatform};

#[cfg(not(target_os = "macos"))]
#[derive(Default)]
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
        Err(anyhow::anyhow!("mac capture unavailable on this platform"))
    }

    fn focus_window(&self, _handle: wakfocus_core::platform::WindowHandle) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("focus not supported"))
    }

    fn permission_state(&self, _needs_capture: bool) -> wakfocus_core::platform::PermissionState {
        wakfocus_core::platform::PermissionState::Granted
    }
}
