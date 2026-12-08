#[cfg(not(target_os = "windows"))]
use super::library::WallpaperFitMode;
#[cfg(target_os = "windows")]
use super::library::{WallpaperFitMode, strip_verbatim_prefix};
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(target_os = "windows")]
impl ComGuard {
    fn init() -> Self {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ComGuard {
    fn drop(&mut self) {
        use windows::Win32::System::Com::CoUninitialize;
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(target_os = "windows")]
fn map_fit_mode(mode: WallpaperFitMode) -> windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION {
    use windows::Win32::UI::Shell::{DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_STRETCH};
    match mode {
        WallpaperFitMode::Fill => DWPOS_FILL,
        WallpaperFitMode::Fit => DWPOS_FIT,
        WallpaperFitMode::Stretch => DWPOS_STRETCH,
        WallpaperFitMode::Center => DWPOS_CENTER,
    }
}

#[cfg(target_os = "windows")]
pub(super) fn get_current_wallpaper_path() -> Option<PathBuf> {
    use std::ffi::c_void;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    let mut buffer = vec![0u16; 4096];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            Some(buffer.as_mut_ptr() as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() {
        return None;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    if end == 0 {
        return None;
    }
    let raw = String::from_utf16_lossy(&buffer[..end]);
    if raw.trim().is_empty() {
        return None;
    }
    Some(strip_verbatim_prefix(Path::new(&raw)))
}

#[cfg(target_os = "windows")]
fn apply_via_com(clean_path: &Path, fit_mode: WallpaperFitMode) -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    use windows::core::{HSTRING, PCWSTR};

    let _guard = ComGuard::init();
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        desktop.SetPosition(map_fit_mode(fit_mode))?;
        let wide_target = HSTRING::from(clean_path.as_os_str());
        desktop.SetWallpaper(PCWSTR::null(), &wide_target)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub(super) fn apply_wallpaper(path: &Path, fit_mode: WallpaperFitMode) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };

    let clean_path = strip_verbatim_prefix(path);
    if apply_via_com(&clean_path, fit_mode).is_ok() {
        return Ok(());
    }

    let wide: Vec<u16> = clean_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|err| format!("Failed to apply Windows wallpaper: {err}"))
}

#[cfg(not(target_os = "windows"))]
pub(super) fn get_current_wallpaper_path() -> Option<PathBuf> {
    None
}

#[cfg(not(target_os = "windows"))]
pub(super) fn apply_wallpaper(_path: &Path, _fit_mode: WallpaperFitMode) -> Result<(), String> {
    Err(String::from(
        "Changing wallpaper is currently supported on Windows only",
    ))
}
