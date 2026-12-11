//! C FFI bridge for the Ncast iOS application.
//!
//! Like the Android preview, the iOS target deliberately links only the
//! portable identity/pairing core. It does **not** link GStreamer; the iOS
//! preview can create an identity, display its fingerprint and exchange
//! `ncast://pair?...` tokens, matching the Android preview until a native iOS
//! media backend is implemented.
//!
//! Every returned `char *` is owned by the caller and must be released with
//! [`ncast_ios_free_string`].
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use ncast_security::{Identity, PairingSecret, PairingToken};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;

fn read_c_string(ptr: *const c_char, label: &str) -> Result<String, String> {
    if ptr.is_null() {
        return Err(format!("{label} is null"));
    }
    // Safety: the caller promises a valid, NUL-terminated C string.
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(|s| s.to_owned())
        .map_err(|_| format!("{label} is not valid UTF-8"))
}

fn into_c_string(value: String) -> *mut c_char {
    match CString::new(value) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn identity_for(data_dir: &str) -> Result<Identity, String> {
    let dir = PathBuf::from(data_dir);
    if !dir.is_absolute() {
        return Err("identity directory must be absolute".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Identity::load_or_create(&dir.join("identity.key")).map_err(|e| e.to_string())
}

fn json_ok(value: serde_json::Value) -> *mut c_char {
    into_c_string(value.to_string())
}

fn json_error(error: impl std::fmt::Display) -> *mut c_char {
    json_ok(serde_json::json!({ "error": error.to_string() }))
}

/// Return the lowercase hex SHA-256 fingerprint of this device identity.
#[no_mangle]
pub extern "C" fn ncast_ios_device_fingerprint(data_dir: *const c_char) -> *mut c_char {
    let data_dir = match read_c_string(data_dir, "data_dir") {
        Ok(value) => value,
        Err(error) => return json_error(error),
    };
    match identity_for(&data_dir) {
        Ok(identity) => into_c_string(hex::encode(identity.fingerprint())),
        Err(error) => json_error(error),
    }
}

/// Create a fresh single-use pairing token for the receiver at `host:port`.
#[no_mangle]
pub extern "C" fn ncast_ios_generate_pairing_token(
    data_dir: *const c_char,
    host: *const c_char,
    port: u16,
) -> *mut c_char {
    let data_dir = match read_c_string(data_dir, "data_dir") {
        Ok(value) => value,
        Err(error) => return json_error(error),
    };
    let host = match read_c_string(host, "host") {
        Ok(value) => value,
        Err(error) => return json_error(error),
    };
    if port == 0 {
        return json_error("invalid port");
    }
    let identity = match identity_for(&data_dir) {
        Ok(identity) => identity,
        Err(error) => return json_error(error),
    };
    let secret = PairingSecret::generate();
    let token = PairingToken::new(identity.fingerprint(), *secret.secret_bytes(), host, port);
    into_c_string(token.encode())
}

/// Parse an `ncast://pair?...` token. The secret is never returned to Swift.
#[no_mangle]
pub extern "C" fn ncast_ios_parse_pairing_token(token: *const c_char) -> *mut c_char {
    let token = match read_c_string(token, "token") {
        Ok(value) => value,
        Err(error) => return json_error(error),
    };
    match PairingToken::parse(&token) {
        Ok(parsed) => json_ok(serde_json::json!({
            "fingerprint": hex::encode(parsed.fingerprint),
            "host": parsed.host,
            "port": parsed.port,
        })),
        Err(error) => json_error(error),
    }
}

/// Release a string returned by this library. Passing null is a no-op.
#[no_mangle]
pub extern "C" fn ncast_ios_free_string(value: *mut c_char) {
    if value.is_null() {
        return;
    }
    // Safety: the pointer came from CString::into_raw above and is released
    // exactly once by the caller.
    unsafe {
        drop(CString::from_raw(value));
    }
}
