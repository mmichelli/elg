// Effortless start: notice that a call has begun, and show what the
// calendar says is on.  A call is noticed by the microphone being in use by
// another program; nothing is listened to for this.
import AppKit
import CoreAudio
import SwiftUI
import UserNotifications

enum Calls {
    /// Call apps, by the start of their bundle identifier, with the name to show.
    private static let known: [(String, String)] = [
        ("us.zoom", "Zoom"), ("com.microsoft.teams", "Teams"), ("com.tinyspeck.slackmacgap", "Slack"), ("com.apple.FaceTime", "FaceTime"),
        ("com.cisco.webex", "Webex"), ("Cisco-Systems.Spark", "Webex"), ("com.hnc.Discord", "Discord"), ("com.google.Chrome", "Chrome"),
        ("company.thebrowser.Browser", "Arc"), ("com.apple.Safari", "Safari"), ("org.mozilla.firefox", "Firefox"), ("com.microsoft.edgemac", "Edge"),
    ]

    /// True when some program has the default microphone open.
    static func microphoneInUse() -> Bool {
        var device = AudioDeviceID(0)
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDefaultInputDevice,
                                                 mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size, &device) == noErr else { return false }
        var running = UInt32(0)
        size = UInt32(MemoryLayout<UInt32>.size)
        address.mSelector = kAudioDevicePropertyDeviceIsRunningSomewhere
        guard AudioObjectGetPropertyData(device, &address, 0, nil, &size, &running) == noErr else { return false }
        return running != 0
    }

    /// The app that is probably on the call: the frontmost call app, else any that is running.
    static func caller() -> String? {
        guard microphoneInUse() else { return nil }
        let name: (NSRunningApplication) -> String? = { app in
            guard let id = app.bundleIdentifier else { return nil }
            return known.first { id.hasPrefix($0.0) }?.1
        }
        if let front = NSWorkspace.shared.frontmostApplication, let n = name(front) { return n }
        return NSWorkspace.shared.runningApplications.compactMap(name).first ?? "Another app"
    }

    /// A notification, for when Note Taker is not the app in front.  Clicking it brings the app forward.
    static func notify(_ caller: String) {
        guard Bundle.main.bundleIdentifier != nil else { return }
        let center = UNUserNotificationCenter.current()
        center.requestAuthorization(options: [.alert]) { granted, _ in
            guard granted else { return }
            let content = UNMutableNotificationContent()
            content.title = "\(caller) is using the microphone"
            content.body = "Take notes of this call?"
            center.add(UNNotificationRequest(identifier: "call", content: content, trigger: nil))
        }
    }

    static func withdraw() {
        guard Bundle.main.bundleIdentifier != nil else { return }
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: ["call"])
    }
}

/// On the home screen: a call that has started, or the meeting the calendar says is on.
struct OfferBanner: View {
    @EnvironmentObject var core: Core
    let start: () -> Void
    @State private var caller: String?
    @State private var notNow: String?
    @State private var clock = Timer.publish(every: 3, on: .main, in: .common).autoconnect()

    var body: some View {
        let now = core.state.calendar?.now
        let next = core.state.calendar?.next
        let asking = caller != nil && caller != notNow
        let people: (CalendarEvent) -> String = { $0.people.isEmpty ? "" : " · " + $0.people.joined(separator: ", ") }
        let text: String? = asking ? (now.map { "\(caller!) is using the microphone. Start notes for \($0.title)?" } ?? "\(caller!) is using the microphone. Take notes of this call?")
            : now.map { "Now: \($0.title) · \($0.time)\(people($0))" } ?? next.map { "Next: \($0.title) · \($0.time)\(people($0))" }
        Group {
            if let text, core.state.phase == "idle" {
                HStack(spacing: 10) {
                    Text(text).frame(maxWidth: .infinity, alignment: .leading)
                    if asking { Button("Not now") { notNow = caller } }
                    if asking || now != nil { Button("Start notes", action: start).buttonStyle(.borderedProminent) }
                }
                .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
            }
        }
        .onReceive(clock) { _ in
            guard core.state.phase == "idle", core.state.offer_on_call != false else { caller = nil; return }
            let found = Calls.caller()
            if found == caller { return }
            if let found { Calls.notify(found) } else { notNow = nil; Calls.withdraw() }
            caller = found
        }
    }
}
