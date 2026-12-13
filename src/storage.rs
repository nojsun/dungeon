//! Persistent key/value storage: browser localStorage on the web, a JSON file on native.

#[cfg(target_arch = "wasm32")]
mod imp {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn lb_store_set(kp: *const u8, kl: u32, vp: *const u8, vl: u32);
        fn lb_store_len(kp: *const u8, kl: u32) -> i32;
        fn lb_store_get(kp: *const u8, kl: u32, buf: *mut u8);
        fn lb_store_remove(kp: *const u8, kl: u32);
        fn lb_prompt(tp: *const u8, tl: u32, vp: *const u8, vl: u32) -> i32;
    }

    /// Ask for a line of text with the browser's own prompt (brings up phone keyboards).
    pub fn prompt(title: &str, value: &str) -> Option<String> {
        unsafe {
            let n = lb_prompt(title.as_ptr(), title.len() as u32, value.as_ptr(), value.len() as u32);
            if n < 0 {
                return None;
            }
            let mut buf = vec![0u8; n as usize];
            lb_store_get(title.as_ptr(), 0, buf.as_mut_ptr());
            String::from_utf8(buf).ok()
        }
    }

    /// Lets the JS plugin loader confirm the plugin matches this build.
    #[no_mangle]
    pub extern "C" fn lb_storage_crate_version() -> u32 {
        1
    }

    pub fn set(key: &str, value: &str) {
        unsafe { lb_store_set(key.as_ptr(), key.len() as u32, value.as_ptr(), value.len() as u32) }
    }

    pub fn get(key: &str) -> Option<String> {
        unsafe {
            let n = lb_store_len(key.as_ptr(), key.len() as u32);
            if n < 0 {
                return None;
            }
            let mut buf = vec![0u8; n as usize];
            lb_store_get(key.as_ptr(), key.len() as u32, buf.as_mut_ptr());
            String::from_utf8(buf).ok()
        }
    }

    pub fn remove(key: &str) {
        unsafe { lb_store_remove(key.as_ptr(), key.len() as u32) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        let base = if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        };
        base.unwrap_or_else(|| PathBuf::from(".")).join("lineage-below")
    }

    fn path(key: &str) -> PathBuf {
        let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        dir().join(format!("{safe}.json"))
    }

    pub fn set(key: &str, value: &str) {
        let p = path(key);
        let _ = std::fs::create_dir_all(dir());
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, value).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }

    pub fn get(key: &str) -> Option<String> {
        std::fs::read_to_string(path(key)).ok()
    }

    pub fn remove(key: &str) {
        let _ = std::fs::remove_file(path(key));
    }
}

pub use imp::{get, remove, set};

/// A browser text prompt on the web; on desktop there is none (the game takes typed keys).
#[cfg(target_arch = "wasm32")]
pub use imp::prompt;
#[cfg(not(target_arch = "wasm32"))]
pub fn prompt(_title: &str, _value: &str) -> Option<String> {
    None
}

