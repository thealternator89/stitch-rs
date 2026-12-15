use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use gpui_kit::{AssetSource, Image, ImageFormat, Result, SharedString, assets};

pub const ICON_ICNS_BYTES: &[u8] = include_bytes!("../assets/icon.icns");
pub const ICON_ICO_BYTES: &[u8] = include_bytes!("../assets/icon.ico");
pub const LOGO_FULL_BYTES: &[u8] = include_bytes!("../assets/logo-full.png");
pub const LOGO_FULL_DARK_BYTES: &[u8] = include_bytes!("../assets/logo-full-dark.png");

#[allow(dead_code)]
pub const ICON_ASSET_PATH: &str = "icon.icns";
#[allow(dead_code)]
pub const LOGO_FULL_ASSET_PATH: &str = "logo-full.png";
#[allow(dead_code)]
pub const LOGO_FULL_DARK_ASSET_PATH: &str = "logo-full-dark.png";

/// Returns a cached [`Image`] handle for the Stitch application icon (`assets/icon.icns`).
pub fn icon_image() -> Arc<Image> {
    static ICON: OnceLock<Arc<Image>> = OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            ICON_ICNS_BYTES.to_vec(),
        ))
    })
    .clone()
}

/// Returns a cached [`Image`] handle for the full Stitch logo matching the active color scheme.
pub fn logo_full_image(is_dark: bool) -> Arc<Image> {
    static LOGO_LIGHT: OnceLock<Arc<Image>> = OnceLock::new();
    static LOGO_DARK: OnceLock<Arc<Image>> = OnceLock::new();
    if is_dark {
        LOGO_DARK
            .get_or_init(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    LOGO_FULL_DARK_BYTES.to_vec(),
                ))
            })
            .clone()
    } else {
        LOGO_LIGHT
            .get_or_init(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    LOGO_FULL_BYTES.to_vec(),
                ))
            })
            .clone()
    }
}

/// Composite asset source combining Stitch's embedded branding assets with
/// [`gpui_kit::assets::AllAssets`] (Lucide icon catalog).
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let normalized = path.trim_start_matches("./");
        match normalized {
            "icon.icns" | "assets/icon.icns" | "icon.png" | "assets/icon.png" => {
                Ok(Some(Cow::Borrowed(ICON_ICNS_BYTES)))
            }
            "icon.ico" | "assets/icon.ico" => Ok(Some(Cow::Borrowed(ICON_ICO_BYTES))),
            "logo-full.png" | "assets/logo-full.png" => Ok(Some(Cow::Borrowed(LOGO_FULL_BYTES))),
            "logo-full-dark.png" | "assets/logo-full-dark.png" => {
                Ok(Some(Cow::Borrowed(LOGO_FULL_DARK_BYTES)))
            }
            _ => assets::AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut entries = assets::AllAssets.list(path)?;
        for custom in [
            "icon.icns",
            "assets/icon.icns",
            "icon.ico",
            "assets/icon.ico",
            "logo-full.png",
            "assets/logo-full.png",
            "logo-full-dark.png",
            "assets/logo-full-dark.png",
        ] {
            if custom.starts_with(path) {
                entries.push(SharedString::from(custom));
            }
        }
        Ok(entries)
    }
}

/// Sets the native application/Dock icon at runtime when supported by the OS.
pub fn set_app_dock_icon() {
    #[cfg(target_os = "macos")]
    {
        use objc2::{AnyThread as _, MainThreadMarker};
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::NSData;

        if let Some(mtm) = MainThreadMarker::new() {
            let data = NSData::with_bytes(ICON_ICNS_BYTES);
            if let Some(ns_image) = NSImage::initWithData(NSImage::alloc(), &data) {
                unsafe {
                    NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&ns_image));
                }
            }
        }
    }
}

#[cfg(any(target_os = "windows", test))]
const WINDOWS_APP_ICON_RESOURCE_ID: u16 = 1;

/// Applies the DPI-appropriate application icon (`ICON_BIG` and `ICON_SMALL`) to a window.
pub fn apply_window_icon(window: &gpui_kit::Window) {
    #[cfg(target_os = "windows")]
    apply_windows_window_icon(window);
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

#[cfg(target_os = "windows")]
fn apply_windows_window_icon(window: &gpui_kit::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::{HMODULE, HWND};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED,
        LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as HWND;
    if hwnd.is_null() {
        return;
    }

    let hmodule: HMODULE = unsafe { GetModuleHandleW(std::ptr::null()) };
    if hmodule.is_null() {
        return;
    }

    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let (big_w, big_h, small_w, small_h) = if dpi > 0 {
        unsafe {
            (
                GetSystemMetricsForDpi(SM_CXICON, dpi),
                GetSystemMetricsForDpi(SM_CYICON, dpi),
                GetSystemMetricsForDpi(SM_CXSMICON, dpi),
                GetSystemMetricsForDpi(SM_CYSMICON, dpi),
            )
        }
    } else {
        unsafe {
            (
                GetSystemMetrics(SM_CXICON),
                GetSystemMetrics(SM_CYICON),
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
            )
        }
    };

    let icon_res_id = WINDOWS_APP_ICON_RESOURCE_ID as usize as *const u16;
    let load_icon = |w: i32, h: i32| -> HICON {
        let mut icon = if w > 0 && h > 0 {
            unsafe { LoadImageW(hmodule, icon_res_id, IMAGE_ICON, w, h, LR_SHARED) }
        } else {
            std::ptr::null_mut()
        };
        if icon.is_null() {
            icon = unsafe {
                LoadImageW(
                    hmodule,
                    icon_res_id,
                    IMAGE_ICON,
                    0,
                    0,
                    LR_DEFAULTSIZE | LR_SHARED,
                )
            };
        }
        icon as HICON
    };

    // LR_SHARED handles are owned by Windows for the module lifetime; never call DestroyIcon.
    let big_icon = load_icon(big_w, big_h);
    if !big_icon.is_null() {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big_icon as isize);
        }
    }

    let small_icon = load_icon(small_w, small_h);
    if !small_icon.is_null() {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small_icon as isize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_embedded_branding_assets_and_cached_images() {
        let icon = AppAssets
            .load(ICON_ASSET_PATH)
            .expect("load icon")
            .expect("icon bytes present");
        assert!(!icon.is_empty());
        assert!(icon.starts_with(b"\x89PNG\r\n\x1a\n"));

        let ico = AppAssets
            .load("assets/icon.ico")
            .expect("load ico")
            .expect("ico bytes present");
        assert!(!ico.is_empty());

        let listed = AppAssets.list("icon").expect("list assets");
        assert!(listed.contains(&SharedString::from("icon.icns")));
        assert!(listed.contains(&SharedString::from("icon.ico")));

        let logo_light = AppAssets
            .load(LOGO_FULL_ASSET_PATH)
            .expect("load light logo")
            .expect("light logo bytes present");
        assert!(logo_light.starts_with(b"\x89PNG\r\n\x1a\n"));

        let logo_dark = AppAssets
            .load(LOGO_FULL_DARK_ASSET_PATH)
            .expect("load dark logo")
            .expect("dark logo bytes present");
        assert!(logo_dark.starts_with(b"\x89PNG\r\n\x1a\n"));

        let listed_logos = AppAssets.list("logo-full").expect("list logo assets");
        assert!(listed_logos.contains(&SharedString::from("logo-full.png")));
        assert!(listed_logos.contains(&SharedString::from("logo-full-dark.png")));

        assert!(!icon_image().bytes().is_empty());

        let light_img = logo_full_image(false);
        let dark_img = logo_full_image(true);
        assert_eq!(light_img.bytes(), LOGO_FULL_BYTES);
        assert_eq!(dark_img.bytes(), LOGO_FULL_DARK_BYTES);
        assert_ne!(light_img.bytes(), dark_img.bytes());
    }

    #[test]
    fn windows_rc_and_ico_define_expected_resource_and_sizes() {
        let rc = include_str!("../assets/stitch.rc");
        let expected_line = format!("{WINDOWS_APP_ICON_RESOURCE_ID} ICON \"icon.ico\"");
        assert!(
            rc.lines().any(|line| line.trim() == expected_line),
            "expected '{expected_line}' in assets/stitch.rc"
        );

        let ico = include_bytes!("../assets/icon.ico");
        assert!(ico.len() >= 6);
        let reserved = u16::from_le_bytes([ico[0], ico[1]]);
        let icon_type = u16::from_le_bytes([ico[2], ico[3]]);
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        assert_eq!(reserved, 0);
        assert_eq!(icon_type, 1);
        assert!(count >= 2);
        assert!(ico.len() >= 6 + count * 16);

        let mut sizes = Vec::with_capacity(count);
        for i in 0..count {
            let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
            let w = if entry[0] == 0 { 256 } else { u16::from(entry[0]) };
            let h = if entry[1] == 0 { 256 } else { u16::from(entry[1]) };
            sizes.push((w, h));
        }
        assert!(
            sizes.contains(&(16, 16)),
            "icon.ico missing 16x16 entry: {sizes:?}"
        );
        assert!(
            sizes.contains(&(32, 32)),
            "icon.ico missing 32x32 entry: {sizes:?}"
        );
    }
}
