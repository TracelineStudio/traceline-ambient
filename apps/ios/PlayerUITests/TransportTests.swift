import XCTest

final class TransportTests: XCTestCase {
    private var app: XCUIApplication!
    private var elapsed: XCUIElement { app.descendants(matching: .any)["elapsed-time"].firstMatch }

    private var seconds: Int {
        let fields = (elapsed.value as? String ?? "").split(separator: ":").compactMap { Int($0) }
        return fields.count == 2 ? fields[0] * 60 + fields[1] : -1
    }

    private struct Mixer {
        let rate: Int
        let channels: Int
        let audible: Int
        let drain: Int
    }

    private var mixer: Mixer? {
        let element = app.descendants(matching: .any)["mixer-output"].firstMatch
        guard element.exists, let raw = element.value as? String else { return nil }
        let fields = raw.split(separator: ",").compactMap { Int($0) }
        guard fields.count == 4 else { return nil }
        return Mixer(rate: fields[0], channels: fields[1], audible: fields[2], drain: fields[3])
    }

    func testBundledPlaybackTransport() throws {
        // A bundled row tap starts or resumes playback without changing the controls.
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()
        assertScreen(score: "Attic", state: "Stopped", seconds: 0)
        assertStable(seconds: 0, audible: 0)
        XCTAssertEqual(try XCTUnwrap(mixer).rate, 0)
        keep("Attic ready on launch")

        let foundryRow = app.buttons["score-foundry"]
        foundryRow.tap()
        assertScreen(score: "Foundry", state: "Playing")
        keep("Foundry playing after one tap")
        let foundry = try requireSignal(after: 0)
        waitUntil("Foundry advances after the row tap") { self.seconds >= 3 }
        XCTAssertEqual(metadata, "Foundry|—|—|—")
        assertArtwork("Solo Play")

        app.buttons["pause"].tap()
        assertScreen(score: "Foundry", state: "Paused")
        let paused = seconds
        XCTAssertGreaterThanOrEqual(paused, 3)
        let pausedMixer = try requireDrain(after: foundry.drain, action: "Pause")
        assertStable(seconds: paused, audible: pausedMixer.audible)
        assertArtwork("Solo Pause", rate: 0.0)
        let pausedPosition = try XCTUnwrap(Double(debugReading("now-playing-elapsed")))
        XCTAssertGreaterThanOrEqual(pausedPosition, Double(paused))
        XCTAssertLessThan(pausedPosition, Double(paused + 1))
        keep("Foundry paused with elapsed time")
        foundryRow.tap()
        assertScreen(score: "Foundry", state: "Playing")
        XCTAssertGreaterThanOrEqual(seconds, paused)
        let resumedPosition = try XCTUnwrap(Double(debugReading("now-playing-elapsed")))
        XCTAssertGreaterThanOrEqual(resumedPosition, pausedPosition)
        XCTAssertLessThan(resumedPosition, pausedPosition + 1)
        print("Now Playing elapsed: paused at \(pausedPosition)s, resumed at \(resumedPosition)s")
        waitUntil("Tapping paused Foundry continues from its held position") { self.seconds > paused }
        let resumed = try requireSignal(after: pausedMixer.audible)
        assertArtwork("Solo Resume")

        let beforeRetap = seconds
        foundryRow.tap()
        assertScreen(score: "Foundry", state: "Playing")
        XCTAssertGreaterThanOrEqual(seconds, beforeRetap)
        waitUntil("Tapping playing Foundry leaves its clock advancing") { self.seconds > beforeRetap }
        let continuing = try requireSignal(after: resumed.audible)
        XCTAssertEqual(continuing.drain, resumed.drain)

        app.buttons["stop"].tap()
        assertScreen(score: "Foundry", state: "Stopped", seconds: 0)
        let stopped = try requireDrain(after: continuing.drain, action: "Stop")
        assertStable(seconds: 0, audible: stopped.audible)
        let stoppedMetadata = debugReading("now-playing-artwork")
        XCTAssertEqual(stoppedMetadata, "None")
        print("Now Playing artwork — Solo Stop: \(stoppedMetadata)")
        keep("Foundry stopped at zero")

        foundryRow.tap()
        assertScreen(score: "Foundry", state: "Playing", seconds: 0)
        let restarted = try requireSignal(after: stopped.audible)
        waitUntil("Foundry builds up elapsed time before the switch") { self.seconds >= 5 }

        // XCTest can hit the status bar when it resolves a row clipped by the navigation bar.
        app.scrollViews.firstMatch.swipeDown(velocity: .fast)
        let atticRow = app.buttons["score-attic"]
        XCTAssertTrue(atticRow.isHittable)
        XCTAssertGreaterThan(atticRow.frame.minY, app.navigationBars.firstMatch.frame.maxY)
        atticRow.tap()
        XCTAssertEqual(app.staticTexts["selected-score"].label, "Piece: Attic")
        let switched = try requireDrain(after: restarted.drain, action: "Switching from Foundry to Attic")
        waitUntil("Attic starts after the fade") { self.app.staticTexts["playback-state"].label == "Playing" }
        assertScreen(score: "Attic", state: "Playing")
        // Accessibility queries can miss 0:00 while the new score is already rendering.
        XCTAssertTrue((0...2).contains(seconds), "Attic starts near zero, not at Foundry's elapsed time")
        keep("Attic playing after Foundry fades out")
        waitUntil("Attic advances after the row tap") { self.seconds > 0 }
        let attic = try requireSignal(after: switched.audible)
        XCTAssertEqual(attic.rate, restarted.rate)
        XCTAssertEqual(attic.channels, restarted.channels)

        app.buttons["stop"].tap()
        assertScreen(score: "Attic", state: "Stopped", seconds: 0)
        let atticStopped = try requireDrain(after: attic.drain, action: "Stopping Attic")
        assertStable(seconds: 0, audible: atticStopped.audible)
        app.buttons["play"].tap()
        assertScreen(score: "Attic", state: "Playing")
        _ = try requireSignal(after: atticStopped.audible)
        app.buttons["stop"].tap()
        assertScreen(score: "Attic", state: "Stopped", seconds: 0)
        app.terminate()
    }

    func testSampleCreditsOpenFromSettings() {
        // Sample credits belong under Settings, not on the player toolbar.
        continueAfterFailure = false
        app = XCUIApplication()
        app.launch()
        let playerBar = app.navigationBars["Traceline Score"]
        let settingsBar = app.navigationBars["Settings"]
        let creditsBar = app.navigationBars["Sample credits"]
        XCTAssertFalse(app.buttons["credits"].exists)
        keep("Player with Settings button")
        playerBar.buttons["settings"].tap()
        XCTAssertTrue(settingsBar.exists)
        keep("Sample credits in Settings")
        app.buttons["credits"].tap()
        XCTAssertTrue(creditsBar.exists)
        let credits = app.staticTexts["sample-attributions"]
        waitUntil("Sample credits include the built-in sound sources") {
            credits.exists && ["Jeffrey Learman", "Versilian Studios", "Alexander Holm"].allSatisfy {
                credits.label.contains($0)
            }
        }
        keep("Built-in sample credits")
        creditsBar.buttons.firstMatch.tap()
        XCTAssertTrue(settingsBar.exists)
        XCTAssertTrue(app.buttons["credits"].isHittable)
        settingsBar.buttons.firstMatch.tap()
        XCTAssertTrue(playerBar.buttons["settings"].isHittable)
    }

    func testSoloMultipartScoreReadsBundledSharedNotation() throws {
        // A solo Blazing Rides score needs the shared notation beside it.
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()

        let title = "Blazing Rides I: the oath"
        app.buttons["work-blazing-rides"].tap()
        assertScreen(score: "Blazing Rides", state: "Stopped", seconds: 0)
        app.buttons["score-blazing-rides-1"].tap()
        assertScreen(score: title, state: "Playing")
        waitUntil("The solo score advances after one tap") { self.seconds > 0 }
        _ = try requireSignal(after: 0)
        keep("Solo Blazing Rides part playing")
    }

    func testLibraryGroupsWorksAndPlaysBundledScores() throws {
        // The catalog owns release type: Four hours ships as a solo piece, not an album.
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()
        XCTAssertTrue(app.staticTexts["Albums"].exists)
        XCTAssertTrue(app.staticTexts["Pieces"].exists)
        XCTAssertTrue(app.buttons["score-nebula-run"].exists)
        XCTAssertFalse(app.buttons["score-nebula-album"].exists)
        XCTAssertFalse(app.buttons["score-nebula-1"].exists)
        keep("Grouped library on launch")

        for (id, title, count) in [("nebula", "Nebula", 8), ("solstice", "Solstice", 3), ("blazing-rides", "Blazing Rides", 4)] {
            let section = id == "blazing-rides" ? "pieces" : "albums"
            let row = app.descendants(matching: .any)["library-\(section)"].buttons["work-\(id)"]
            XCTAssertEqual(row.label, "\(title), \(count) parts")
            row.tap()
            let album = id != "blazing-rides"
            assertScreen(score: title, state: "Stopped", seconds: 0, album: album)
            let parts = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "score-\(id)-"))
            XCTAssertEqual(parts.allElementsBoundByIndex.map(\.identifier), (1...count).map { "score-\(id)-\($0)" })
            for i in 1...count { XCTAssertTrue(parts["score-\(id)-\(i)"].label.hasPrefix("Part \(i): ")) }
            keep("\(title) ordered detail")
            if id == "nebula" {
                assertStable(seconds: 0, audible: 0)
                app.buttons["play"].tap()
                waitUntil("Nebula is playing with album and part metadata") {
                    self.metadata == "Nebula|Nebula|0|8" && (self.mixer?.audible ?? 0) > 0
                }
                XCTAssertEqual(app.staticTexts["current-part"].label, "Part 1 of 8: Nebula")
                keep("Nebula playing as an album")
                backToLibrary()
                assertScreen(score: title, state: "Playing", album: true)
                app.buttons["work-nebula"].tap()
                assertScreen(score: title, state: "Playing", album: true)
                waitUntil("Reopening the current album keeps its clock advancing") { self.seconds >= 6 }
                let beforeSwitch = try XCTUnwrap(mixer)
                parts["score-nebula-1"].tap()
                XCTAssertEqual(app.staticTexts["selected-score"].label, "Piece: Nebula")
                let switched = try requireDrain(after: beforeSwitch.drain, action: "Album to solo")
                waitUntil("One tap plays the first Nebula alone without album or queue metadata") {
                    self.metadata == "Nebula|—|—|—"
                        && self.app.staticTexts["playback-state"].label == "Playing"
                }
                XCTAssertTrue((0...2).contains(seconds), "The solo starts near zero, not at the album's elapsed time")
                assertScreen(score: "Nebula", state: "Playing")
                waitUntil("The first Nebula's solo clock advances") { self.seconds >= 1 }
                XCTAssertFalse(app.staticTexts["current-part"].exists)
                _ = try requireSignal(after: switched.audible)
                keep("First Nebula score plays after one tap")
                app.buttons["stop"].tap()
            }
            backToLibrary()
        }

        let fourHours = app.descendants(matching: .any)["library-pieces"].buttons["score-four-hours"]
        XCTAssertTrue(fourHours.exists)
        let scroll = app.scrollViews.firstMatch
        if !fourHours.isHittable { scroll.swipeUp(velocity: .slow) }
        XCTAssertTrue(fourHours.isHittable)
        keep("Four hours in Pieces")
        let beforeTap = try XCTUnwrap(mixer).audible
        fourHours.tap()
        waitUntil("Four hours starts and its clock advances after one tap") {
            self.app.staticTexts["playback-state"].label == "Playing" && self.seconds > 0
        }
        _ = try requireSignal(after: beforeTap)
        scroll.swipeDown(velocity: .fast)
        assertScreen(score: "Four hours", state: "Playing")
        XCTAssertFalse(app.staticTexts["current-part"].exists)
        keep("Four hours playing after one tap")
        app.buttons["stop"].tap()
        assertScreen(score: "Four hours", state: "Stopped", seconds: 0)
    }

    func testInfinitaryPianoPiecesKeepPlayingPastTheirLoopBoundaries() throws {
        // The iPhone catalog ships both piano loops as separate Pieces that play until stopped.
        executionTimeAllowance = 180
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()

        let pieces = app.descendants(matching: .any)["library-pieces"]
        let scroll = app.scrollViews.firstMatch
        let navigationBar = app.navigationBars.firstMatch
        // The score clock displays whole seconds; wait past 8 or 16 bars at 54 BPM.
        for (variant, bars) in [("fixed", 8), ("generative", 16)] {
            let title = "Infinitary piano: \(variant) loop"
            let row = pieces.buttons["score-infinitary-piano-\(variant)-loop"]
            XCTAssertEqual(row.label, title)
            for _ in 0..<3 {
                if row.isHittable && row.frame.minY >= navigationBar.frame.maxY { break }
                scroll.swipeUp(velocity: .slow)
            }
            XCTAssertTrue(row.isHittable)
            XCTAssertGreaterThanOrEqual(row.frame.minY, navigationBar.frame.maxY)
            if variant == "fixed" {
                let generative = pieces.buttons["score-infinitary-piano-generative-loop"]
                if generative.frame.maxY > scroll.frame.maxY {
                    let start = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.8))
                    let end = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.6))
                    start.press(forDuration: 0, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0)
                }
                keep("Both piano loops in Pieces")
            }
            let beforeTap = try XCTUnwrap(mixer)
            row.tap()
            _ = try requireSignal(after: beforeTap.audible)
            scroll.swipeDown(velocity: .fast)
            assertScreen(score: title, state: "Playing")
            XCTAssertFalse(app.staticTexts["current-part"].exists)

            let boundary = Double(bars * 4 * 60) / 54
            let pastBoundary = Int(boundary.rounded(.up))
            waitUntil("\(title) reaches \(pastBoundary)s without stopping", timeout: boundary + 12) {
                self.seconds >= pastBoundary || self.app.staticTexts["playback-state"].label != "Playing"
            }
            XCTAssertGreaterThanOrEqual(seconds, pastBoundary)
            let atBoundary = try XCTUnwrap(mixer)
            let continuing = try requireSignal(after: atBoundary.audible)
            XCTAssertEqual(continuing.drain, beforeTap.drain)
            assertScreen(score: title, state: "Playing")
            keep("\(variant) loop playing past its first cycle")

            app.buttons["stop"].tap()
            assertScreen(score: title, state: "Stopped", seconds: 0)
        }
    }

    func testAuthoredWorkPresentsItsHandoffAndFiniteEnding() throws {
        // TRA-56: run the shortest complete bundled work without compressing
        // its authored time. The mixer must present quiet output before reset.
        executionTimeAllowance = 600
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()
        app.buttons["work-blazing-rides"].tap()
        assertScreen(score: "Blazing Rides", state: "Stopped", seconds: 0)
        app.buttons["play"].tap()
        waitUntil("The oath is the first part but not an album") {
            self.metadata == "Blazing Rides I: the oath|—|0|4"
        }
        let opening = try requireSignal(after: 0)
        assertArtwork("First part")
        let part = app.staticTexts["current-part"]
        waitUntil("The riders arrive in the real crossfade", timeout: 150) {
            part.label == "Part 2 of 4: Blazing Rides II: the riders"
        }
        XCTAssertEqual(metadata, "Blazing Rides II: the riders|—|1|4")
        assertArtwork("Authored handoff")
        let metadataElapsed = try XCTUnwrap(Double(debugReading("now-playing-elapsed")))
        XCTAssertGreaterThanOrEqual(metadataElapsed, 0)
        XCTAssertLessThan(metadataElapsed, 3)
        XCTAssertGreaterThan(seconds, 90)
        keep("The riders arrive during the authored handoff")
        app.buttons["pause"].tap()
        assertScreen(score: "Blazing Rides", state: "Paused")
        let paused = seconds
        let fading = try requireDrain(after: opening.drain, action: "Pause during crossfade")
        assertStable(seconds: paused, audible: fading.audible)
        app.buttons["play"].tap()
        _ = try requireSignal(after: fading.audible)
        waitUntil("The ascent is the final part", timeout: 260) {
            part.label == "Part 4 of 4: Blazing Rides IV: the ascent"
        }
        let finale = try XCTUnwrap(mixer)
        waitUntil("The authored ending drains and resets", timeout: 240) {
            self.app.staticTexts["playback-state"].label == "Stopped"
        }
        let drainAtStop = try XCTUnwrap(Int(debugReading("stopped-at-drain")))
        XCTAssertEqual(drainAtStop, finale.drain + 1, "Mixer quiet must precede Stopped")
        let ended = try requireDrain(after: finale.drain, action: "Natural ending")
        assertScreen(score: "Blazing Rides", state: "Stopped", seconds: 0)
        let endedMetadata = metadata
        XCTAssertEqual(endedMetadata, "None")
        print("Now Playing metadata — Natural end: \(endedMetadata)")
        assertStable(seconds: 0, audible: ended.audible)
        keep("Whole work ends stopped at zero")
        app.buttons["play"].tap()
        waitUntil("Play after the ending restarts the oath") {
            self.metadata == "Blazing Rides I: the oath|—|0|4"
        }
        XCTAssertEqual(part.label, "Part 1 of 4: Blazing Rides I: the oath")
        _ = try requireSignal(after: ended.audible)
        app.buttons["stop"].tap()
        assertScreen(score: "Blazing Rides", state: "Stopped", seconds: 0)
    }

    func testStopDuringAuthoredCrossfadeResetsWholeWork() throws {
        // TRA-56: Stop during overlap discards both engines and restarts the work.
        executionTimeAllowance = 240
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()
        app.buttons["work-blazing-rides"].tap()
        app.buttons["play"].tap()
        let opening = try requireSignal(after: 0)
        waitUntil("The riders begin the authored overlap", timeout: 150) {
            self.app.staticTexts["current-part"].label == "Part 2 of 4: Blazing Rides II: the riders"
        }
        app.buttons["stop"].tap()
        assertScreen(score: "Blazing Rides", state: "Stopped", seconds: 0)
        let fields = debugReading("stop-position").split(separator: "|")
        XCTAssertEqual(fields.count, 2)
        XCTAssertEqual(fields[0], "1")
        let stopPartSeconds = try XCTUnwrap(Double(fields[1]))
        XCTAssertGreaterThanOrEqual(stopPartSeconds, 0)
        XCTAssertLessThan(stopPartSeconds, 12, "Stop was inside the authored overlap")
        let stopped = try requireDrain(after: opening.drain, action: "Stop during crossfade")
        assertStable(seconds: 0, audible: stopped.audible)
        app.buttons["play"].tap()
        waitUntil("The oath restarts instead of resuming the riders") {
            self.metadata == "Blazing Rides I: the oath|—|0|4"
        }
        _ = try requireSignal(after: stopped.audible)
    }

    private func debugReading(_ id: String) -> String {
        app.descendants(matching: .any)[id].firstMatch.value as? String ?? ""
    }

    private var metadata: String { debugReading("now-playing") }

    private func assertArtwork(_ state: String, rate: Double = 1.0,
                               file: StaticString = #filePath, line: UInt = #line) {
        // TRA-160: adding a small artwork preview must leave artist and rate intact.
        let artwork = debugReading("now-playing-artwork")
        XCTAssertEqual(artwork, "1024.0×1024.0 → 24.0×24.0 | Traceline Score | \(rate)", file: file, line: line)
        print("Now Playing artwork — \(state): \(artwork)")
    }

    private func backToLibrary() {
        app.navigationBars.buttons.firstMatch.tap()
    }

    private func assertScreen(score: String, state: String, seconds expected: Int? = nil,
                              album: Bool = false, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(app.staticTexts["selected-score"].label, "\(album ? "Album" : "Piece"): \(score)", file: file, line: line)
        XCTAssertEqual(app.staticTexts["playback-state"].label, state, file: file, line: line)
        if let expected { XCTAssertEqual(seconds, expected, file: file, line: line) }
        print("Transport: \(score), \(state), \(seconds)s")
    }

    private func waitUntil(_ description: String, timeout: TimeInterval = 8, _ predicate: @escaping () -> Bool) {
        let check = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in predicate() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [check], timeout: timeout), .completed, description)
    }

    private func assertStable(seconds expected: Int, audible: Int) {
        let change = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            self.seconds != expected || self.mixer?.audible != audible
        }, object: nil)
        change.isInverted = true
        XCTAssertEqual(XCTWaiter.wait(for: [change], timeout: 1.3), .completed)
    }

    private func requireDrain(after drain: Int, action: String) throws -> Mixer {
        waitUntil("\(action) presents quiet PCM after the source fade") { self.mixer?.drain == drain + 1 }
        let output = try XCTUnwrap(mixer)
        print("Mixer: \(action) presented quiet PCM after source fade \(output.drain)")
        return output
    }

    private func requireSignal(after count: Int) throws -> Mixer {
        waitUntil("Mixer output contains nonzero Float32 PCM") { (self.mixer?.audible ?? 0) > count }
        let output = try XCTUnwrap(mixer)
        XCTAssertGreaterThan(output.rate, 0)
        XCTAssertGreaterThan(output.channels, 0)
        print("Mixer: Float32, \(output.rate) Hz, \(output.channels) channels, \(output.audible) blocks above -120 dBFS")
        return output
    }

    private func keep(_ name: String) {
        let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screenshot.name = name
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }
}
