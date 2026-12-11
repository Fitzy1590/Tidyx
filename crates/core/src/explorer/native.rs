use std::path::Path;

/// Opens the Windows file Properties dialog for `path`. Returns false when the platform has none,
/// so the caller can fall back to the in-app panel.
#[cfg(windows)]
pub fn show_native_properties(path: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::{SHObjectProperties, SHOP_FILEPATH};
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call; a null owner window and page are allowed.
    unsafe { SHObjectProperties(std::ptr::null_mut(), SHOP_FILEPATH as u32, wide.as_ptr(), std::ptr::null()) != 0 }
}

#[cfg(not(windows))]
pub fn show_native_properties(_: &Path) -> bool {
    false
}
