//! What the file system needs to be told or asked about a download.

use std::path::Path;

/// Marks a finished download as coming from the network, so Gatekeeper checks apps and installers as it does a
/// browser's downloads. Best effort: a volume without extended attributes must not fail the download.
pub fn quarantine(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let value = format!("0081;{now:x};Rays;");
        // SAFETY: both names are NUL-terminated and `value` outlives the call.
        unsafe { libc::setxattr(path.as_ptr(), c"com.apple.quarantine".as_ptr(), value.as_ptr().cast(), value.len(), 0, 0) };
    }
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}

/// Records the link a file came from, in the attribute Get Info shows as "Where from" and Spotlight searches.
/// The login and the query are dropped: signed links carry tokens, and the file travels with this attribute.
pub fn where_from(path: &Path, url: &str) {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(mut link) = reqwest::Url::parse(url) else { return };
        if !matches!(link.scheme(), "http" | "https" | "ftp" | "ftps") {
            return;
        }
        let _ = link.set_username("");
        let _ = link.set_password(None);
        link.set_query(None);
        link.set_fragment(None);
        let escaped = link.as_str().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let value = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><array><string>{escaped}</string></array></plist>"
        );
        let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return };
        // SAFETY: both names are NUL-terminated and `value` outlives the call.
        unsafe { libc::setxattr(path.as_ptr(), c"com.apple.metadata:kMDItemWhereFroms".as_ptr(), value.as_ptr().cast(), value.len(), 0, 0) };
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (path, url);
}

/// Bytes a new file in `dir` may use, or None when that cannot be told. Counts space macOS would purge to make
/// room, and falls back to the plain free count on volumes that do not report it.
pub fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
        // SAFETY: `statvfs` only writes into the zeroed struct it is given.
        let plain = unsafe {
            let mut stat: libc::statvfs = std::mem::zeroed();
            (libc::statvfs(path.as_ptr(), &mut stat) == 0).then(|| u64::from(stat.f_bavail) * stat.f_frsize)
        };
        plain.max(purgeable_aware(dir))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dir;
        None
    }
}

#[cfg(target_os = "macos")]
fn purgeable_aware(dir: &Path) -> Option<u64> {
    use core_foundation_sys::base::{CFRelease, kCFAllocatorDefault};
    use core_foundation_sys::number::{CFNumberGetValue, CFNumberRef, kCFNumberSInt64Type};
    use core_foundation_sys::string::CFStringRef;
    use core_foundation_sys::url::{CFURLCreateFromFileSystemRepresentation, CFURLRef};
    use std::os::unix::ffi::OsStrExt;
    // core-foundation-sys leaves these two out.
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFURLVolumeAvailableCapacityForImportantUsageKey: CFStringRef;
        fn CFURLCopyResourcePropertyForKey(url: CFURLRef, key: CFStringRef, value: *mut std::ffi::c_void, error: *mut std::ffi::c_void) -> u8;
    }
    let bytes = dir.as_os_str().as_bytes();
    // SAFETY: every object created or copied here is checked for null and released once.
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(kCFAllocatorDefault, bytes.as_ptr(), bytes.len() as _, 1);
        if url.is_null() {
            return None;
        }
        let mut number: CFNumberRef = std::ptr::null();
        let copied = CFURLCopyResourcePropertyForKey(url, kCFURLVolumeAvailableCapacityForImportantUsageKey, (&raw mut number).cast(), std::ptr::null_mut());
        CFRelease(url.cast());
        if copied == 0 || number.is_null() {
            return None;
        }
        let mut value = 0i64;
        let read = CFNumberGetValue(number, kCFNumberSInt64Type, (&raw mut value).cast());
        CFRelease(number.cast());
        u64::try_from(value).ok().filter(|&v| read && v > 0)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn where_from_drops_login_and_query() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.bin");
        std::fs::write(&file, b"x").unwrap();
        where_from(&file, "https://user:secret@example.com/a/b.zip?token=abc&x=1#frag");
        let out = std::process::Command::new("/usr/bin/xattr").args(["-p", "com.apple.metadata:kMDItemWhereFroms"]).arg(&file).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("<string>https://example.com/a/b.zip</string>"), "{text}");
        assert!(!text.contains("secret") && !text.contains("token"));
    }

    #[test]
    fn where_from_skips_s3_links() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.bin");
        std::fs::write(&file, b"x").unwrap();
        where_from(&file, "s3://bucket/key");
        let out = std::process::Command::new("/usr/bin/xattr").arg(&file).output().unwrap();
        assert!(!String::from_utf8_lossy(&out.stdout).contains("WhereFroms"));
    }
}
