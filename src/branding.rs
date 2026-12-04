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
}
