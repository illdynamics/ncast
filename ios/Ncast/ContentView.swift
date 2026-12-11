import SwiftUI

struct ContentView: View {
    @State private var fingerprint = "Loading…"
    @State private var host = "127.0.0.1"
    @State private var port = "47878"
    @State private var generatedToken = ""
    @State private var tokenToParse = ""
    @State private var parseResult = ""

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text("Ncast for iOS")
                        .font(.largeTitle.bold())
                    Text("Preview: shared identity and pairing only. Native iOS WebRTC media capture is not implemented yet.")
                        .foregroundStyle(.secondary)

                    GroupBox("This device") {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Fingerprint").font(.caption).foregroundStyle(.secondary)
                            Text(fingerprint)
                                .font(.system(.footnote, design: .monospaced))
                                .textSelection(.enabled)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    GroupBox("Create a pairing token") {
                        VStack(alignment: .leading, spacing: 8) {
                            TextField("Host or IP", text: $host)
                                .textFieldStyle(.roundedBorder)
                            TextField("Port", text: $port)
                                .keyboardType(.numberPad)
                                .textFieldStyle(.roundedBorder)
                            Button("Generate token") {
                                let portValue = UInt16(port.trimmingCharacters(in: .whitespaces)) ?? 0
                                generatedToken = NcastCore.generatePairingToken(host: host, port: portValue) ?? "error"
                            }
                            if !generatedToken.isEmpty {
                                Text(generatedToken)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                        }
                    }

                    GroupBox("Parse a token") {
                        VStack(alignment: .leading, spacing: 8) {
                            TextField("ncast://pair?...", text: $tokenToParse, axis: .vertical)
                                .lineLimit(3, reservesSpace: true)
                                .textFieldStyle(.roundedBorder)
                            Button("Parse token") {
                                parseResult = NcastCore.parsePairingToken(tokenToParse) ?? "error"
                            }
                            if !parseResult.isEmpty {
                                Text(parseResult)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                        }
                    }
                }
                .padding()
            }
            .navigationTitle("Ncast")
            .onAppear {
                fingerprint = NcastCore.deviceFingerprint() ?? "unavailable"
            }
        }
    }
}
