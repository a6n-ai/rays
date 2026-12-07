import SwiftUI

/// The proxy link as the engine reads it. The engine checks it again at start; this keeps a bad one from being saved.
enum ProxyLink {
    /// Why `text` can't be used, or nil when it can. Empty means no proxy.
    static func problem(_ text: String) -> String? {
        let text = text.trimmingCharacters(in: .whitespaces)
        if text.isEmpty { return nil }
        guard let url = URL(string: text), let scheme = url.scheme?.lowercased(), url.host()?.isEmpty == false else {
            return "That isn't a proxy link. Use a form like socks5h://127.0.0.1:1080"
        }
        guard ["http", "https", "socks5", "socks5h"].contains(scheme) else {
            return "A proxy link starts with http://, https://, socks5:// or socks5h://"
        }
        if url.user != nil || url.password != nil {
            return "A proxy that asks for a login isn't supported yet: the setting is stored in plain text"
        }
        return nil
    }
}

struct ProxyRow: View {
    @AppStorage(SettingsKey.proxy) private var saved = ""
    @State private var text = ""
    @State private var problem: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            SettingRow(title: "Proxy",
                       hint: "Sends every download through it, FTP excepted. Use socks5h:// to resolve names there too. Applies the next time Rays opens.") {
                TextField("Proxy", text: $text, prompt: Text("socks5h://127.0.0.1:1080"))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 220)
                    .onSubmit(commit)
            }
            if let problem { ErrorLine(text: problem) }
        }
        .onAppear { text = saved }
    }

    private func commit() {
        problem = ProxyLink.problem(text)
        if problem == nil { saved = text.trimmingCharacters(in: .whitespaces) }
    }
}

struct ChecksumFileRow: View {
    @Environment(EngineModel.self) private var model
    @AppStorage(SettingsKey.checkSums) private var on = true

    var body: some View {
        SettingRow(title: "Check the site's checksum file",
                   hint: "If a .sha256 or SHA256SUMS file sits next to a link, the download is verified with it. A mismatch deletes the file.") {
            Toggle("Check the site's checksum file", isOn: Binding(get: { on }, set: { model.setCheckSums($0) }))
                .toggleStyle(.switch)
                .labelsHidden()
        }
    }
}
