import SwiftUI

@main
struct TracelineAmbientApp: App {
    static let productName = "Traceline Score"
    @StateObject private var player = PlayerModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            PlayerView(player: player)
                .onOpenURL { player.openDocument(.success([$0])) }
                .onChange(of: scenePhase) { _, phase in
                    if phase == .background { player.soundPackage.backgrounded() }
                }
        }
    }
}

struct PlayerView: View {
    @ObservedObject var player: PlayerModel
    @State private var path: [String] = []
    @State private var showsDocumentPicker = false

    var body: some View {
        NavigationStack(path: $path) {
            page {
                librarySection("Albums", works: player.library.albums)
                librarySection("Pieces", works: player.library.pieces)
                ForEach(player.library.unavailable, id: \.self) { title in
                    Text("\(title) is unavailable.").foregroundStyle(.secondary)
                }
            }
            .navigationTitle(TracelineAmbientApp.productName)
            .toolbar {
                Button("Open…") { showsDocumentPicker = true }
                    .disabled(player.openingDocument)
                    .accessibilityIdentifier("open-score")
                NavigationLink {
                    SettingsView(player: player)
                } label: {
                    Label("Settings", systemImage: "gearshape")
                }
                .accessibilityIdentifier("settings")
            }
            .navigationDestination(for: String.self) { id in
                if let work = player.library.work(id: id) {
                    page { details(work) }
                        .navigationTitle(work.title)
                        .navigationBarTitleDisplayMode(.inline)
                }
            }
            // Legacy .tlambient files can arrive as generic data from Files.
            .fileImporter(isPresented: $showsDocumentPicker, allowedContentTypes: [.data],
                          allowsMultipleSelection: false, onCompletion: player.openDocument)
        }
    }

    private func page<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                playback
                content()
            }
            .frame(maxWidth: 480)
            .padding(20)
            .frame(maxWidth: .infinity)
        }
        .background(Color(uiColor: .systemGroupedBackground))
        #if DEBUG
        .overlay(alignment: .bottomTrailing) {
            if player.probe != nil {
                VStack {
                    debugReading("Mixer output", id: "mixer-output", value: player.outputReport)
                    debugReading("Now Playing metadata", id: "now-playing", value: player.metadataReport)
                    debugReading("Now Playing artwork", id: "now-playing-artwork", value: player.metadataArtworkReport)
                    debugReading("Now Playing elapsed", id: "now-playing-elapsed", value: "\(player.metadataElapsed)")
                    debugReading("Mixer drain at Stop", id: "stopped-at-drain", value: "\(player.stoppedAtDrain)")
                    debugReading("Part clock at Stop", id: "stop-position", value: player.stopPosition)
                }
            }
        }
        #endif
    }

    #if DEBUG
    private func debugReading(_ name: String, id: String, value: String) -> some View {
        Color.clear.frame(width: 1, height: 1)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(name)
            .accessibilityValue(value)
            .accessibilityIdentifier(id)
    }
    #endif

    private var playback: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(player.work.release == .album ? "SELECTED ALBUM" : "SELECTED PIECE")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            Text(player.work.title)
                .font(.largeTitle.bold())
                .accessibilityLabel("\(player.work.release == .album ? "Album" : "Piece"): \(player.work.title)")
                .accessibilityIdentifier("selected-score")
            if let part = player.currentPart {
                Text("Part \(player.partIndex + 1) of \(player.work.parts.count): \(part.title)")
                    .accessibilityIdentifier("current-part")
            }
            HStack {
                Text(player.preparing ? "Preparing…" : player.state.rawValue)
                    .foregroundStyle(player.state == .playing ? Color.accentColor : .secondary)
                    .accessibilityIdentifier("playback-state")
                Spacer()
                Text(Duration.seconds(Int(player.elapsed)).formatted(.time(pattern: .minuteSecond)))
                    .monospacedDigit()
                    .accessibilityLabel("Elapsed time")
                    .accessibilityValue(Duration.seconds(Int(player.elapsed)).formatted(.time(pattern: .minuteSecond)))
                    .accessibilityIdentifier("elapsed-time")
            }
            Divider()
            ViewThatFits(in: .horizontal) {
                HStack { controls }
                VStack(alignment: .leading) { controls }
            }
            if player.openingDocument {
                ProgressView("Opening score…").font(.footnote)
            }
            if let documentError = player.documentError {
                Text(documentError).font(.footnote).foregroundStyle(.secondary)
                    .accessibilityIdentifier("document-error")
            }
            if let error = player.error {
                Text(error).font(.footnote).foregroundStyle(.secondary)
            }
        }
        .padding(20)
        .background(Color(uiColor: .secondarySystemGroupedBackground), in: .rect(cornerRadius: 20))
    }

    @ViewBuilder private var controls: some View {
        Button("Play", systemImage: "play.fill", action: player.play)
            .buttonStyle(.borderedProminent)
            .disabled(player.state == .playing || player.preparing)
            .accessibilityIdentifier("play")
        Button("Pause", systemImage: "pause.fill", action: player.pause)
            .buttonStyle(.bordered)
            .disabled(player.state != .playing)
            .accessibilityIdentifier("pause")
        Button("Stop", systemImage: "stop.fill", action: player.stop)
            .buttonStyle(.bordered)
            .disabled(!player.canStop)
            .accessibilityIdentifier("stop")
    }

    private func librarySection(_ title: String, works: [Work]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.headline).accessibilityAddTraits(.isHeader)
            ForEach(works) { work in
                let multipart = !work.parts.isEmpty
                row(work.title, detail: multipart ? "\(work.parts.count) parts" : nil,
                    selected: work == player.work, opensDetail: multipart,
                    id: multipart ? "work-\(work.id)" : "score-\(work.id)") {
                    if multipart {
                        player.select(work)
                        path.append(work.id)
                    } else {
                        playSolo(work)
                    }
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("library-\(title.lowercased())")
    }

    private func details(_ work: Work) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if work != player.work {
                Button("Select \(work.title)") { player.select(work) }
                    .buttonStyle(.bordered)
            }
            Text("Parts").font(.headline).accessibilityAddTraits(.isHeader)
            ForEach(Array(work.parts.enumerated()), id: \.offset) { index, part in
                let solo = Work(part)
                row("\(index + 1). \(part.title)", selected: solo == player.work,
                    id: "score-\(part.id)", spoken: "Part \(index + 1): \(part.title)") {
                    playSolo(solo)
                }
            }
        }
    }

    private func playSolo(_ work: Work) {
        player.select(work)
        player.play()
    }

    private func row(_ title: String, detail: String? = nil, selected: Bool,
                     opensDetail: Bool = false, id: String, spoken: String? = nil,
                     action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(title)
                    if let detail { Text(detail).font(.subheadline).foregroundStyle(.secondary) }
                }
                Spacer()
                if selected { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
                if opensDetail { Image(systemName: "chevron.right").foregroundStyle(.secondary) }
            }
            .padding(16)
            .background(Color(uiColor: .secondarySystemGroupedBackground), in: .rect(cornerRadius: 12))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(spoken ?? [title, detail].compactMap { $0 }.joined(separator: ", "))
        .accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier(id)
    }
}

private struct SettingsView: View {
    @ObservedObject var player: PlayerModel
    @State private var showsPackage = false

    var body: some View {
        List {
            Section("Audio") {
                Button {
                    showsPackage = true
                } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Sound package")
                        Text("Optional recorded instruments")
                            .font(.subheadline)
                            .foregroundStyle(Color.primary)
                    }
                }
                .accessibilityIdentifier("sound-package")
            }
            Section("About") {
                NavigationLink("Sample credits") { CreditsView() }
                    .accessibilityIdentifier("credits")
            }
        }
        .navigationTitle("Settings")
        .sheet(isPresented: $showsPackage) {
            SoundPackageView(player: player, package: player.soundPackage)
        }
    }
}

private struct CreditsView: View {
    @State private var credits = "Credits are unavailable."

    var body: some View {
        ScrollView {
            Text(credits)
                .textSelection(.enabled)
                .frame(maxWidth: 560, alignment: .leading)
                .padding(20)
                .accessibilityIdentifier("sample-attributions")
        }
        .navigationTitle("Sample credits")
        .task {
            if let url = Bundle.main.url(forResource: "SampleCredits", withExtension: "txt"),
               let text = try? String(contentsOf: url, encoding: .utf8) { credits = text }
        }
    }
}
