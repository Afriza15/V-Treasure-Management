//! Thin platform layer. On Android these call methods on MainActivity through JNI;
//! on desktop they use plain files so the app can run on a PC as well.

use std::path::PathBuf;
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

#[cfg(target_os = "android")]
mod imp {
    use jni::objects::{JByteArray, JObject, JString, JValue};

    fn with_activity<R>(f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> Option<R>) -> Option<R> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
        f(&mut env, &activity)
    }

    pub fn utc_offset_secs() -> i32 {
        with_activity(|env, act| env.call_method(act, "utcOffsetSeconds", "()I", &[]).ok()?.i().ok()).unwrap_or(0)
    }

    /// 32-byte database key kept by the Kotlin side. On failure returns a human-readable reason.
    pub fn device_key() -> Result<[u8; 32], String> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| format!("vm: {e}"))?;
        let mut env = vm.attach_current_thread().map_err(|e| format!("attach: {e}"))?;
        let act = unsafe { JObject::from_raw(ctx.context().cast()) };

        // which class did we actually get? (helps when the method lookup fails)
        let class_name = env
            .call_method(&act, "getClass", "()Ljava/lang/Class;", &[])
            .and_then(|c| c.l())
            .and_then(|c| env.call_method(&c, "getName", "()Ljava/lang/String;", &[]))
            .and_then(|n| n.l())
            .and_then(|n| env.get_string(&JString::from(n)).map(|s| String::from(s)))
            .unwrap_or_else(|_| "?".into());
        let _ = env.exception_clear();

        let res = env.call_method(&act, "deviceKey", "()[B", &[]);
        let obj = match res {
            Ok(v) => v.l().map_err(|e| format!("result: {e}"))?,
            Err(e) => {
                let _ = env.exception_clear();
                return Err(format!("call deviceKey on {class_name}: {e}"));
            }
        };
        let bytes = env.convert_byte_array(&JByteArray::from(obj)).map_err(|e| format!("bytes: {e}"))?;
        let len = bytes.len();
        match <[u8; 32]>::try_from(bytes) {
            Ok(k) => Ok(k),
            Err(_) => {
                let detail = env
                    .call_method(&act, "lastError", "()Ljava/lang/String;", &[])
                    .and_then(|v| v.l())
                    .and_then(|v| env.get_string(&JString::from(v)).map(|s| String::from(s)))
                    .unwrap_or_default();
                let _ = env.exception_clear();
                Err(format!("key length {len} on {class_name}: {detail}"))
            }
        }
    }

    /// Hand the balance snapshot to the widget (stored encrypted on the Kotlin side).
    pub fn widget_update(json: &str) {
        with_activity(|env, act| {
            let s = env.new_string(json).ok()?;
            env.call_method(act, "widgetUpdate", "(Ljava/lang/String;)V", &[JValue::Object(&s)]).ok()?;
            Some(())
        });
    }

    /// Fetch and clear entries queued by the widget.
    pub fn widget_take_pending() -> String {
        with_activity(|env, act| {
            let v = env.call_method(act, "widgetTakePending", "()Ljava/lang/String;", &[]).ok()?.l().ok()?;
            let js = JString::from(v);
            let s: String = env.get_string(&js).ok()?.into();
            Some(s)
        })
        .unwrap_or_default()
    }

    /// Open the system file picker. kind: 0 = account logo, 1 = background, 2 = backup file.
    pub fn pick_file(kind: i32) -> bool {
        with_activity(|env, act| {
            env.call_method(act, "pickImage", "(I)V", &[JValue::Int(kind)]).ok()?;
            Some(())
        })
        .is_some()
    }

    /// Ask the user where to save a file (system "save as" dialog).
    pub fn save_file(name: &str, bytes: &[u8]) -> bool {
        with_activity(|env, act| {
            let n = env.new_string(name).ok()?;
            let b = env.byte_array_from_slice(bytes).ok()?;
            env.call_method(act, "saveFile", "(Ljava/lang/String;[B)V", &[JValue::Object(&n), JValue::Object(&b)]).ok()?;
            Some(())
        })
        .is_some()
    }

    pub fn backup_location() -> String {
        String::new()
    }

    #[no_mangle]
    pub extern "system" fn Java_com_vtm_app_MainActivity_nativeOnImage<'l>(
        env: jni::JNIEnv<'l>,
        _this: JObject<'l>,
        kind: jni::sys::jint,
        bytes: JByteArray<'l>,
    ) {
        if let Ok(data) = env.convert_byte_array(&bytes) {
            crate::deliver_file(kind, data);
        }
    }

    // Called by MainActivity.onResume so entries typed in the widget are imported.
    #[no_mangle]
    pub extern "system" fn Java_com_vtm_app_MainActivity_nativeResume<'l>(_env: jni::JNIEnv<'l>, _this: JObject<'l>) {
        crate::deliver_resume();
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use std::io::Write;
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        super::DIR.get().cloned().unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn backup_file() -> PathBuf {
        dir().join("VTM-backup.vtm")
    }

    /// Desktop dev stand-in: set VTM_UTC_OFFSET (seconds) to test; defaults to UTC.
    pub fn utc_offset_secs() -> i32 {
        std::env::var("VTM_UTC_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    /// On a PC the key lives in `vtm.key` next to the data (readable only by the current user
    /// where the OS supports it). This keeps casual snooping out but is weaker than a phone's
    /// hardware-backed Keystore; use the OS account password / disk encryption for real protection.
    pub fn device_key() -> Result<[u8; 32], String> {
        let path = dir().join("vtm.key");
        if let Ok(bytes) = std::fs::read(&path) {
            return <[u8; 32]>::try_from(bytes).map_err(|_| "vtm.key has the wrong size".to_string());
        }
        let key = vtm_core::vault::new_key().map_err(|e| e.to_string())?;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        opts.open(&path).and_then(|mut f| f.write_all(&key)).map_err(|e| format!("write vtm.key: {e}"))?;
        Ok(key)
    }

    pub fn widget_update(_json: &str) {}

    pub fn widget_take_pending() -> String {
        String::new()
    }

    /// Desktop: logos/backgrounds come from $VTM_DEV_IMAGE, the backup from the data folder.
    pub fn pick_file(kind: i32) -> bool {
        let path = if kind == 2 { Some(backup_file()) } else { std::env::var("VTM_DEV_IMAGE").ok().map(PathBuf::from) };
        match path.and_then(|p| std::fs::read(p).ok()) {
            Some(bytes) => {
                crate::deliver_file(kind, bytes);
                true
            }
            None => false,
        }
    }

    pub fn save_file(_name: &str, bytes: &[u8]) -> bool {
        std::fs::write(backup_file(), bytes).is_ok()
    }

    pub fn backup_location() -> String {
        format!("{}", backup_file().display())
    }
}

pub use imp::*;
