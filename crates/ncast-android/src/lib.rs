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

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("NCAST_HOME") {
        PathBuf::from(dir)
    } else {
        PathBuf::from("ncast-data")
    }
}

fn identity() -> Identity {
    Identity::load_or_create(&data_dir().join("identity.key")).unwrap_or_else(|e| {
        eprintln!("ncast-android: identity load failed ({e}); using in-memory identity");
        Identity::generate()
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_ncast_Native_deviceFingerprint(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let fp = hex::encode(identity().fingerprint());
    match env.new_string(fp) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_ncast_Native_generatePairingToken(
    mut env: JNIEnv,
    _class: JClass,
    host: JString,
    port: jint,
) -> jstring {
    let host: String = match env.get_string(&host) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let id = identity();
    let secret = PairingSecret::generate();
    let token = PairingToken::new(
        id.fingerprint(),
        *secret.secret_bytes(),
        host,
        port.max(1) as u16,
    );
    match env.new_string(token.encode()) {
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
            let json = format!(
                "{{\"fingerprint\":\"{}\",\"host\":\"{}\",\"port\":{}}}",
                hex::encode(parsed.fingerprint),
                parsed.host,
                parsed.port
            );
            match env.new_string(json) {
                Ok(s) => s.into_raw(),
                Err(_) => std::ptr::null_mut(),
            }
        }
        Err(e) => match env.new_string(format!("{{\"error\":\"{e}\"}}")) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
    }
}
