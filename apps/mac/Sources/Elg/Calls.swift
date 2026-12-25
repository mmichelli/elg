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
    /// their own are left out, and so is Elg with its own helper.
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
        // The system's list names the app for certain.  A call whose sound runs in a helper
        // program is not on it, so an empty list falls back to the microphone being in use.
        if let named = recorders()?.first { return named }
        guard microphoneInUse() else { return nil }
        let name: (NSRunningApplication) -> String? = { app in
            guard let id = app.bundleIdentifier else { return nil }
            return known.first { id.hasPrefix($0.0) }?.1
        }
        if let front = NSWorkspace.shared.frontmostApplication, let n = name(front) { return n }
        return NSWorkspace.shared.runningApplications.compactMap(name).first ?? "Another app"
    }

    /// The two questions Elg asks in a notification.  Each has the one button that answers it there,
    /// and what the button does is set by the window.
    static let offer = "call", over = "ended"
    static var takeNotes: (() -> Void)?
    static var stopAndSave: (() -> Void)?

    /// A notification, for when Elg is not the app in front; a new one takes the place of the last of its kind.
    /// Clicking it brings the app forward, and one that asks carries its button.
    private static func post(_ kind: String, title: String = "", body: String, asks: Bool = false) {
        guard Bundle.main.bundleIdentifier != nil else { return }
        let center = UNUserNotificationCenter.current()
        tell(center)
        center.requestAuthorization(options: [.alert]) { granted, _ in
            guard granted else { return }
            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            if asks { content.categoryIdentifier = kind }
            center.add(UNNotificationRequest(identifier: kind, content: content, trigger: nil))
        }
    }

    /// A call has started: **Take notes** on the notification opens the meeting listening.
    static func notify(_ caller: String) { post(offer, title: "\(caller) is using the microphone", body: "Take notes of this call?", asks: true) }

    static func withdraw() {
        guard Bundle.main.bundleIdentifier != nil else { return }
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: [offer, over])
    }

    /// The call seems to be over while Elg still listens: **Stop and save** on the notification ends it there.
    static func notifyEnded() { post(over, title: "Has the call ended?", body: "Elg is still listening.", asks: true) }

    /// What a person must not miss while Elg is not the app in front: that one side is not heard, or that Elg no longer hears the meeting.
    static func say(_ words: String) { post("said", body: words) }

    /// Before the first notification the Mac is told, once, which button each question has and who hears of a press.
    private static var told = false
    private static func tell(_ center: UNUserNotificationCenter) {
        guard !told else { return }
        told = true
        center.delegate = CallWatch.shared
        center.setNotificationCategories([
            UNNotificationCategory(identifier: offer, actions: [UNNotificationAction(identifier: offer, title: "Take notes", options: [.foreground])], intentIdentifiers: [], options: []),
            UNNotificationCategory(identifier: over, actions: [UNNotificationAction(identifier: over, title: "Stop and save", options: [.foreground])], intentIdentifiers: [], options: []),
        ])
    }
}

/// Watches for a call starting and ending, for as long as the app runs.
final class CallWatch: NSObject, ObservableObject, UNUserNotificationCenterDelegate {
    static let shared = CallWatch()
    /// A call app has the microphone and no meeting is open: offer to take notes.
    @Published var caller: String?
    /// The user said "not now" to this caller.
    @Published var notNow: String?
    /// In an open meeting, the call app that has let go of the microphone.
    @Published var ended: String?

    private var core: Core?
    private var timer: Timer?
    private var ticks = 0
    private var onCall: String?      // the call the open meeting is recording
    private var gone = 0
    private var asked = false        // "has the call ended?" once in a meeting is enough
    private var justRecorded: String?   // no new offer for the call whose meeting has just been saved

    func start(_ core: Core) {
        guard timer == nil else { return }
        self.core = core
        SystemCalendar.read(into: core)
        timer = Timer.scheduledTimer(withTimeInterval: 3, repeats: true) { [weak self] _ in self?.tick() }
    }

    /// The button on a notification was pressed: the question is answered where it was asked.
    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let answer = response.actionIdentifier
        DispatchQueue.main.async {
            if answer == Calls.offer { Calls.takeNotes?() }
            if answer == Calls.over { Calls.stopAndSave?() }
            completionHandler()
        }
    }

    private func tick() {
        guard let core else { return }
        ticks += 1
        if ticks % 200 == 0 { SystemCalendar.read(into: core) }   // every ten minutes
        let phase = core.state.phase
        guard core.state.offer_on_call != false else { caller = nil; ended = nil; onCall = nil; return }
        if phase == "recording" {
            if caller != nil { caller = nil; Calls.withdraw() }
            guard let listed = Calls.recorders() else { return }
            if let name = listed.first {
                if ended != nil { ended = nil; Calls.withdraw() }
                onCall = name; justRecorded = name; gone = 0
            } else if let name = onCall {
                gone += 1
                if gone == 2 && !asked {
                    // Never stop by itself: a call app can let go of the microphone for a moment.
                    asked = true; ended = name; onCall = nil
                    if !NSApp.isActive { Calls.notifyEnded() }   // with the notes in front, the bar is enough
                }
            }
            return
        }
        if ended != nil { ended = nil; Calls.withdraw() }
        onCall = nil
        guard phase == "idle" else { return }
        asked = false
        var found = Calls.caller()
        if found == nil { justRecorded = nil }
        if found != nil && found == justRecorded { found = nil }
        if found == caller { return }
        if let found { Calls.notify(found) } else { notNow = nil; Calls.withdraw() }
        caller = found
    }
}

/// On the home screen: a call that has started, or the meeting the calendar says is on.
struct OfferBanner: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var watch = CallWatch.shared
    let start: () -> Void
    /// The answer to "Take notes of this call?": the meeting opens listening.
    let listen: () -> Void

    var body: some View {
        let now = core.state.calendar?.now
        let next = core.state.calendar?.next
        let caller = watch.caller
        let asking = caller != nil && caller != watch.notNow
        let people: (CalendarEvent) -> String = { $0.people.isEmpty ? "" : " · " + $0.people.joined(separator: ", ") }
        let text: String? = asking ? (now.map { "\(caller!) is using the microphone. Take notes for \($0.title)?" } ?? "\(caller!) is using the microphone. Take notes of this call?")
            : now.map { "Now: \($0.title) · \($0.time)\(people($0))" } ?? next.map { "Next: \($0.title) · \($0.time)\(people($0))" }
        Group {
            if let text, core.state.phase == "idle" {
                HStack(spacing: 10) {
                    Text(text).frame(maxWidth: .infinity, alignment: .leading)
                    if asking { Button("Not now") { watch.notNow = caller } }
                    if asking || now != nil { Button("Take notes", action: asking ? listen : start).mainButton() }
                }
                .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                .background(Theme.accent.opacity(0.12), in: RoundedRectangle(cornerRadius: 12))
            }
        }
    }
}

/// In an open meeting: the call app has let go of the microphone, so offer to stop.
struct CallEndedBanner: View {
    @EnvironmentObject var core: Core
    @ObservedObject private var watch = CallWatch.shared
    let stop: () -> Void

    var body: some View {
        if let ended = watch.ended, core.state.phase == "recording" {
            HStack(spacing: 10) {
                Text("\(ended) has left the microphone. Has the call ended?").frame(maxWidth: .infinity, alignment: .leading)
                Button("Carry on listening") { watch.ended = nil; Calls.withdraw() }
                Button("Stop and save", action: stop).mainButton()
            }
            .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
            .floats(in: RoundedRectangle(cornerRadius: 12))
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
