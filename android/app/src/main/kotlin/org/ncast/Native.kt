package org.ncast

/**
 * JNI entry points exported by the shared Ncast Rust core
 * (crates/ncast-android). The Kotlin layer owns only presentation and the
 * Android lifecycle; identity, fingerprinting and pairing are the same code
 * used by every other Ncast platform.
 */
object Native {
    init {
        System.loadLibrary("ncast_android")
    }

    external fun deviceFingerprint(dataDir: String): String
    external fun generatePairingToken(dataDir: String, host: String, port: Int): String
    external fun parsePairingToken(token: String): String
}
