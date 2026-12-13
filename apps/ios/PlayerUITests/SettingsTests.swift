import XCTest

final class SettingsTests: XCTestCase {
    func testSettingsGroupsAudioBeforeAbout() {
        // The iPhone Settings layout puts the optional instruments first, without a new tab.
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let gear = app.buttons["settings"]
        XCTAssertEqual(gear.label, "Settings")
        gear.tap()

        let package = app.buttons["sound-package"]
        let credits = app.buttons["credits"]
        let audio = app.staticTexts.matching(NSPredicate(format: "label ==[c] %@", "Audio")).firstMatch
        let about = app.staticTexts.matching(NSPredicate(format: "label ==[c] %@", "About")).firstMatch
        let rows = [audio, package, about, credits]
        for row in rows {
            XCTAssertTrue(row.waitForExistence(timeout: 5), "Missing Settings entry: \(row)")
        }
        XCTAssertEqual(package.label, "Sound package, Optional recorded instruments")
        XCTAssertEqual(credits.label, "Sample credits")
        XCTAssertTrue(package.isHittable)
        XCTAssertTrue(credits.isHittable)
        for (first, next) in zip(rows, rows.dropFirst()) {
            XCTAssertLessThan(first.frame.midY, next.frame.midY)
        }
        print("Settings accessibility labels in screen order: \(rows.map(\.label))")
        let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screenshot.name = "Grouped Settings"
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }

    func testClosingSettingsKeepsChapelRun() throws {
        // The Settings layout must leave both a playing and a paused run alone.
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        app.buttons["score-chapel"].tap()
        let state = app.staticTexts["playback-state"]
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        let elapsed = app.descendants(matching: .any)["elapsed-time"].firstMatch
        let advances = NSPredicate(format: "value != %@", "0:00")
        expectation(for: advances, evaluatedWith: elapsed)
        waitForExpectations(timeout: 10)
        let selection = app.staticTexts["selected-score"]
        XCTAssertEqual(selection.label, "Piece: Chapel")

        let gear = app.buttons["settings"]
        let settings = app.navigationBars["Settings"]
        gear.tap()
        app.buttons["sound-package"].tap()
        XCTAssertTrue(app.navigationBars["Sound package"].waitForExistence(timeout: 5))
        app.buttons["Done"].tap()
        settings.buttons.firstMatch.tap()
        XCTAssertEqual(selection.label, "Piece: Chapel")
        XCTAssertEqual(state.label, "Playing")
        print("Returned from Sound package: \(selection.label), \(state.label), \(elapsed.value ?? "unknown")")

        app.buttons["pause"].tap()
        XCTAssertTrue(app.staticTexts["Paused"].waitForExistence(timeout: 5))
        let heldAt = try XCTUnwrap(elapsed.value as? String)
        XCTAssertNotEqual(heldAt, "0:00")
        gear.tap()
        app.buttons["credits"].tap()
        let credits = app.navigationBars["Sample credits"]
        XCTAssertTrue(credits.waitForExistence(timeout: 5))
        credits.buttons.firstMatch.tap()
        settings.buttons.firstMatch.tap()
        XCTAssertEqual(selection.label, "Piece: Chapel")
        XCTAssertEqual(state.label, "Paused")
        XCTAssertEqual(elapsed.value as? String, heldAt)
        print("Returned from Sample credits: \(selection.label), \(state.label), \(heldAt) held")
    }
}
