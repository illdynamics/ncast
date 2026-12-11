import Foundation

/// Small Swift wrapper around the shared Rust identity/pairing FFI.
enum NcastCore {
    static var dataDirectory: String {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSTemporaryDirectory())
        let dir = base.appendingPathComponent("Ncast", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.path
    }

    static func deviceFingerprint() -> String? {
        guard let ptr = ncast_ios_device_fingerprint(dataDirectory) else { return nil }
        defer { ncast_ios_free_string(ptr) }
        return String(cString: ptr)
    }

    static func generatePairingToken(host: String, port: UInt16) -> String? {
        guard let ptr = ncast_ios_generate_pairing_token(dataDirectory, host, port) else { return nil }
        defer { ncast_ios_free_string(ptr) }
        return String(cString: ptr)
    }

    static func parsePairingToken(_ token: String) -> String? {
        guard let ptr = ncast_ios_parse_pairing_token(token) else { return nil }
        defer { ncast_ios_free_string(ptr) }
        return String(cString: ptr)
    }
}
