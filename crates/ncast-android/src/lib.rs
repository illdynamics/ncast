//! JNI bridge for the Ncast Android application.
//!
//! The Android app reuses the same `ncast-security` identity, fingerprint and
//! pairing primitives as every other Ncast platform. It does not implement an
//! independent protocol. The Kotlin layer is presentation and platform
//! lifecycle only.
use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use ncast_security::{Identity, PairingSecret, PairingToken};
use std::path::PathBuf;

fn identity(env: &mut JNIEnv, data_dir: JString) -> Result<Identity, String> {
    let dir: String = env.get_string(&data_dir).map_err(|e| e.to_string())?.into();
    let dir = PathBuf::from(dir);
    if !dir.is_absolute() {
        return Err("identity directory must be absolute".into());
    }
    Identity::load_or_create(&dir.join("identity.key")).map_err(|e| e.to_string())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_ncast_Native_deviceFingerprint(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
) -> jstring {
    let id = match identity(&mut env, data_dir) {
        Ok(id) => id,
        Err(_) => {
            let _ = env.throw_new(
                "java/lang/IllegalStateException",
                "Ncast identity unavailable",
            );
            return std::ptr::null_mut();
        }
    };
    let fp = hex::encode(id.fingerprint());
    match env.new_string(fp) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_ncast_Native_generatePairingToken(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    host: JString,
    port: jint,
) -> jstring {
    let host: String = match env.get_string(&host) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let port = match u16::try_from(port) {
        Ok(port) if port != 0 => port,
        _ => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", "Invalid port");
            return std::ptr::null_mut();
        }
    };
    let id = match identity(&mut env, data_dir) {
        Ok(id) => id,
        Err(_) => {
            let _ = env.throw_new(
                "java/lang/IllegalStateException",
                "Ncast identity unavailable",
            );
            return std::ptr::null_mut();
        }
    };
    let secret = PairingSecret::generate();
    let token = PairingToken::new(id.fingerprint(), *secret.secret_bytes(), host, port);
    let encoded = token.encode();
    if PairingToken::parse(&encoded).is_err() {
        let _ = env.throw_new("java/lang/IllegalArgumentException", "Invalid pairing host");
        return std::ptr::null_mut();
    }
    match env.new_string(encoded) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_ncast_Native_parsePairingToken(
    mut env: JNIEnv,
    _class: JClass,
    token: JString,
) -> jstring {
    let token_str: String = match env.get_string(&token) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    match PairingToken::parse(&token_str) {
        Ok(parsed) => {
            let json = serde_json::json!({
                "fingerprint": hex::encode(parsed.fingerprint),
                "host": parsed.host,
                "port": parsed.port,
            })
            .to_string();
            match env.new_string(json) {
                Ok(s) => s.into_raw(),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => match env.new_string(serde_json::json!({"error": e.to_string()}).to_string()) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
    }
}
