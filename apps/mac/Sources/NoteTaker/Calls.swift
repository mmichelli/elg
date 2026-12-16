// Effortless start: notice that a call has begun, and show what the
// calendar says is on.  A call is noticed by the microphone being in use by
// another program; nothing is listened to for this.
import AppKit
import CoreAudio
import EventKit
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

    /// The other apps that have a microphone open, as the system lists them.
    /// `nil` when the system cannot say.  Helper programs without an app of
    /// their own are left out, and so is Note Taker with its own helper.
    static func recorders() -> [String]? {
        let system = AudioObjectID(kAudioObjectSystemObject)
        var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyProcessObjectList,
                                                 mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var size = UInt32(0)
        guard AudioObjectGetPropertyDataSize(system, &address, 0, nil, &size) == noErr else { return nil }
        var objects = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
        guard AudioObjectGetPropertyData(system, &address, 0, nil, &size, &objects) == noErr else { return nil }
        var found: [String] = []
        for object in objects.prefix(Int(size) / MemoryLayout<AudioObjectID>.size) {
            var running = UInt32(0)
            var length = UInt32(MemoryLayout<UInt32>.size)
            address.mSelector = kAudioProcessPropertyIsRunningInput
            guard AudioObjectGetPropertyData(object, &address, 0, nil, &length, &running) == noErr, running != 0 else { continue }
            var pid = pid_t(0)
            length = UInt32(MemoryLayout<pid_t>.size)
            address.mSelector = kAudioProcessPropertyPID
            guard AudioObjectGetPropertyData(object, &address, 0, nil, &length, &pid) == noErr, pid != getpid(),
                  let app = NSRunningApplication(processIdentifier: pid), let id = app.bundleIdentifier,
                  id != Bundle.main.bundleIdentifier else { continue }
            let name = known.first { id.hasPrefix($0.0) }?.1 ?? app.localizedName ?? "Another app"
            if !found.contains(name) { found.append(name) }
        }
        return found
    }

    /// The app that is probably on the call: one the system lists as recording,
    /// else the frontmost call app, else any that is running.
    static func caller() -> String? {
        if let listed = recorders() { return listed.first }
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
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: ["call", "ended"])
    }

    /// The call seems to be over while the notes are still recording.
    static func notifyEnded() {
        guard Bundle.main.bundleIdentifier != nil else { return }
        let center = UNUserNotificationCenter.current()
        center.requestAuthorization(options: [.alert]) { granted, _ in
            guard granted else { return }
            let content = UNMutableNotificationContent()
            content.title = "Has the call ended?"
            content.body = "The notes are still recording."
            center.add(UNNotificationRequest(identifier: "ended", content: content, trigger: nil))
        }
    }
}

/// On the home screen: a call that has started, or the meeting the calendar says is on.
struct OfferBanner: View {
    @EnvironmentObject var core: Core
    let start: () -> Void
    @State private var caller: String?
    @State private var notNow: String?
    @State private var ticks = 0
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
        .onAppear { SystemCalendar.read(into: core) }
        .onReceive(clock) { _ in
            ticks += 1
            if ticks % 200 == 0 { SystemCalendar.read(into: core) }   // every ten minutes
            guard core.state.phase == "idle", core.state.offer_on_call != false else { caller = nil; return }
            let found = Calls.caller()
            if found == caller { return }
            if let found { Calls.notify(found) } else { notNow = nil; Calls.withdraw() }
            caller = found
        }
    }
}

/// In an open meeting: the call app has let go of the microphone, so offer to stop.
/// It never stops by itself: a call app can let go for a moment.
struct CallEndedBanner: View {
    @EnvironmentObject var core: Core
    let stop: () -> Void
    @State private var onCall: String?
    @State private var gone = 0
    @State private var ended: String?
    @State private var asked = false   // once in a meeting is enough
    @State private var clock = Timer.publish(every: 3, on: .main, in: .common).autoconnect()

    var body: some View {
        Group {
            if let ended, core.state.phase == "recording" {
                HStack(spacing: 10) {
                    Text("\(ended) has left the microphone. Has the call ended?").frame(maxWidth: .infinity, alignment: .leading)
                    Button("Keep recording") { self.ended = nil; Calls.withdraw() }
                    Button("Stop and save", action: stop).buttonStyle(.borderedProminent)
                }
                .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
            }
        }
        .onReceive(clock) { _ in
            guard core.state.phase == "recording", core.state.offer_on_call != false, let listed = Calls.recorders() else {
                if ended != nil { Calls.withdraw() }
                onCall = nil; ended = nil
                if core.state.phase != "recording" { asked = false }
                return
            }
            if let name = listed.first {
                if ended != nil { Calls.withdraw() }
                onCall = name; gone = 0; ended = nil
            } else if let name = onCall {
                gone += 1
                if gone == 2 && !asked {
                    asked = true; ended = name; onCall = nil
                    // With the notes in front, the bar in the window is enough.
                    if !NSApp.isActive { Calls.notifyEnded() }
                }
            }
        }
    }
}

/// Today's meetings from the Mac's own calendar (the accounts set up in Calendar),
/// when the user has turned that on.  They are read here and handed to the core;
/// nothing is written to the calendar.
enum SystemCalendar {
    static let store = EKEventStore()

    static func read(into core: Core) {
        guard UserDefaults.standard.bool(forKey: "systemCalendar"), Bundle.main.bundleIdentifier != nil else {
            core.send("calendar_events", ["events": [[String: Any]]()])
            return
        }
        store.requestFullAccessToEvents { granted, _ in
            guard granted else { return }
            let day = Calendar.current.startOfDay(for: Date())
            let found = store.events(matching: store.predicateForEvents(withStart: day, end: day.addingTimeInterval(86_400), calendars: nil))
            var list: [[String: Any]] = []
            for e in found where !e.isAllDay && e.status != .canceled {
                let people = (e.attendees ?? [])
                    .filter { !$0.isCurrentUser && $0.participantType == .person && $0.participantStatus != .declined }
                    .compactMap { $0.name }.filter { !$0.contains("@") }
                list.append(["title": e.title ?? "", "start": Int(e.startDate.timeIntervalSince1970),
                             "end": Int(e.endDate.timeIntervalSince1970), "people": people])
            }
            DispatchQueue.main.async { core.send("calendar_events", ["events": list]) }
        }
    }
}
