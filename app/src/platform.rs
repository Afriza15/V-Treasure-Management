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
    use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
    use jni::sys::jint;
    use jni::{JNIEnv, NativeMethod};
    use std::ffi::c_void;

    /// Turn a pending Java exception into readable text.
    fn describe(env: &mut JNIEnv, e: jni::errors::Error) -> String {
        if env.exception_check().unwrap_or(false) {
            if let Ok(t) = env.exception_occurred() {
                let _ = env.exception_clear();
                if let Ok(s) = env.call_method(&t, "toString", "()Ljava/lang/String;", &[]).and_then(|v| v.l()) {
                    if let Ok(js) = env.get_string(&JString::from(s)) {
                        return String::from(js);
                    }
                }
            }
            let _ = env.exception_clear();
        }
        e.to_string()
    }

    /// Rust only holds the Application context. App classes are not visible to `FindClass` from a
    /// native thread, so the `Bridge` class is loaded through the application's class loader.
    fn with_bridge<R>(f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> Result<R, String>) -> Result<R, String> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| format!("vm: {e}"))?;
        let mut env = vm.attach_current_thread().map_err(|e| format!("attach: {e}"))?;
        let app = unsafe { JObject::from_raw(ctx.context().cast()) };
        let result = (|| {
            let loader = env
                .call_method(&app, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
                .and_then(|v| v.l())
                .map_err(|e| format!("classloader: {}", describe(&mut env, e)))?;
            let name = env.new_string("com.vtm.app.Bridge").map_err(|e| format!("string: {e}"))?;
            let cls = env
                .call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])
                .and_then(|v| v.l())
                .map_err(|e| format!("load Bridge: {}", describe(&mut env, e)))?;
            f(&mut env, &app, &JClass::from(cls))
        })();
        if result.is_err() {
            let _ = env.exception_clear();
        }
        result
    }

    extern "system" fn native_on_file<'l>(env: JNIEnv<'l>, _cls: JClass<'l>, kind: jint, bytes: JByteArray<'l>) {
        if let Ok(data) = env.convert_byte_array(&bytes) {
            crate::deliver_file(kind, data);
        }
    }

    extern "system" fn native_resume<'l>(_env: JNIEnv<'l>, _cls: JClass<'l>) {
        crate::deliver_resume();
    }

    extern "system" fn native_back<'l>(_env: JNIEnv<'l>, _cls: JClass<'l>) {
        crate::deliver_back();
    }

    /// Close the app (Back pressed on the home page).
    pub fn exit_app() {
        let _ = with_bridge(|env, _a, cls| env.call_static_method(cls, "exitApp", "()V", &[]).map(|_| ()).map_err(|e| describe(env, e)));
    }

    /// Register the Rust callbacks on `Bridge` (no symbol-name lookup needed).
    pub fn init() {
        let _ = with_bridge(|env, _app, cls| {
            env.register_native_methods(
                cls,
                &[
                    NativeMethod { name: "nativeOnFile".into(), sig: "(I[B)V".into(), fn_ptr: native_on_file as *mut c_void },
                    NativeMethod { name: "nativeResume".into(), sig: "()V".into(), fn_ptr: native_resume as *mut c_void },
                    NativeMethod { name: "nativeBack".into(), sig: "()V".into(), fn_ptr: native_back as *mut c_void },
                ],
            )
            .map_err(|e| describe(env, e))
        });
    }

    pub fn utc_offset_secs() -> i32 {
        with_bridge(|env, _a, cls| {
            env.call_static_method(cls, "utcOffsetSeconds", "()I", &[]).and_then(|v| v.i()).map_err(|e| describe(env, e))
        })
        .unwrap_or(0)
    }

    /// 32-byte database key kept by the Kotlin side. On failure returns a human-readable reason.
    pub fn device_key() -> Result<[u8; 32], String> {
        with_bridge(|env, app, cls| {
            let v = env
                .call_static_method(cls, "deviceKey", "(Landroid/content/Context;)[B", &[JValue::Object(app)])
                .and_then(|v| v.l())
                .map_err(|e| describe(env, e))?;
            let bytes = env.convert_byte_array(&JByteArray::from(v)).map_err(|e| describe(env, e))?;
            let len = bytes.len();
            <[u8; 32]>::try_from(bytes).map_err(|_| {
                let detail = env
                    .call_static_method(cls, "lastError", "()Ljava/lang/String;", &[])
                    .and_then(|v| v.l())
                    .ok()
                    .and_then(|o| env.get_string(&JString::from(o)).ok().map(String::from))
                    .unwrap_or_default();
                format!("key length {len}: {detail}")
            })
        })
    }

    /// Hand the balance snapshot to the widget (stored by the Kotlin side).
    pub fn widget_update(json: &str) {
        let _ = with_bridge(|env, app, cls| {
            let s = env.new_string(json).map_err(|e| e.to_string())?;
            env.call_static_method(
                cls,
                "widgetUpdate",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(app), JValue::Object(&s)],
            )
            .map(|_| ())
            .map_err(|e| describe(env, e))
        });
    }

    /// Fetch and clear entries queued by the widget.
    pub fn widget_take_pending() -> String {
        with_bridge(|env, app, cls| {
            let v = env
                .call_static_method(cls, "widgetTakePending", "(Landroid/content/Context;)Ljava/lang/String;", &[JValue::Object(app)])
                .and_then(|v| v.l())
                .map_err(|e| describe(env, e))?;
            let s = env.get_string(&JString::from(v)).map(String::from).map_err(|e| e.to_string())?;
            Ok(s)
        })
        .unwrap_or_default()
    }

    /// Open the system file picker. kind: 0 = account logo, 1 = background, 2 = backup file, 3 = milestone picture.
    pub fn pick_file(kind: i32) -> bool {
        with_bridge(|env, _a, cls| {
            env.call_static_method(cls, "pickFile", "(I)Z", &[JValue::Int(kind)])
                .and_then(|v| v.z())
                .map_err(|e| describe(env, e))
        })
        .unwrap_or(false)
    }

    /// Ask the user where to save a file (system "save as" dialog).
    pub fn save_file(name: &str, bytes: &[u8]) -> bool {
        with_bridge(|env, _a, cls| {
            let n = env.new_string(name).map_err(|e| e.to_string())?;
            let b = env.byte_array_from_slice(bytes).map_err(|e| e.to_string())?;
            env.call_static_method(cls, "saveFile", "(Ljava/lang/String;[B)Z", &[JValue::Object(&n), JValue::Object(&b)])
                .and_then(|v| v.z())
                .map_err(|e| describe(env, e))
        })
        .unwrap_or(false)
    }

    pub fn backup_location() -> String {
        String::new()
    }

    /// Where a saved export ends up. On Android the user picks the place in the system dialog.
    pub fn saved_location(_name: &str) -> String {
        String::new()
    }

    /// Open a web address in the browser (the caller has already checked it is a plain http/https link).
    pub fn open_url(url: &str) -> bool {
        with_bridge(|env, _a, cls| {
            let u = env.new_string(url).map_err(|e| e.to_string())?;
            env.call_static_method(cls, "openUrl", "(Ljava/lang/String;)Z", &[JValue::Object(&u)])
                .and_then(|v| v.z())
                .map_err(|e| describe(env, e))
        })
        .unwrap_or(false)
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

    pub fn init() {}

    pub fn exit_app() {}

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

    /// Names are reduced to letters, digits, '.', '-' and '_' so nothing can escape the data folder.
    fn export_path(name: &str) -> PathBuf {
        let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
        let clean = clean.trim_start_matches('.');
        dir().join(if clean.is_empty() { "VTM-export" } else { clean })
    }

    pub fn save_file(name: &str, bytes: &[u8]) -> bool {
        std::fs::write(export_path(name), bytes).is_ok()
    }

    pub fn saved_location(name: &str) -> String {
        format!("{}", export_path(name).display())
    }

    pub fn open_url(url: &str) -> bool {
        // arguments are passed one by one (never through a shell)
        #[cfg(target_os = "windows")]
        let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
        #[cfg(target_os = "macos")]
        let r = std::process::Command::new("open").arg(url).spawn();
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let r = std::process::Command::new("xdg-open").arg(url).spawn();
        r.is_ok()
    }

    pub fn backup_location() -> String {
        format!("{}", backup_file().display())
    }
}

pub use imp::*;
