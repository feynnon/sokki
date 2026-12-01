// The Mac calendar through EventKit, for meeting-mail. See calendar.h.

import EventKit
import Foundation

private func out(_ s: String) -> UnsafeMutablePointer<CChar> {
    return strdup(s)!
}

private func statusName() -> String {
    let status = EKEventStore.authorizationStatus(for: .event)
    if #available(macOS 14.0, *) {
        switch status {
        case .fullAccess: return "allowed"
        case .writeOnly: return "write_only"
        default: break
        }
    }
    switch status {
    case .notDetermined: return "not_determined"
    case .restricted: return "restricted"
    case .denied: return "denied"
    default:
        // `.authorized` before macOS 14.
        return "allowed"
    }
}

@_cdecl("sokki_calendar_status")
public func sokki_calendar_status() -> UnsafeMutablePointer<CChar> {
    return out(statusName())
}

@_cdecl("sokki_calendar_request")
public func sokki_calendar_request() -> Bool {
    if statusName() == "allowed" { return true }
    let done = DispatchSemaphore(value: 0)
    var granted = false
    // Asked on the shared store: a second store would hold a second
    // connection to calaccessd (see `shared`).
    let store = sharedStore()
    if #available(macOS 14.0, *) {
        store.requestFullAccessToEvents { ok, _ in
            granted = ok
            done.signal()
        }
    } else {
        store.requestAccess(to: .event) { ok, _ in
            granted = ok
            done.signal()
        }
    }
    done.wait()
    if granted { resetShared() }
    return granted
}

// One EKEventStore for the whole app. Each store opens its own connection
// to calaccessd, and macOS refuses more than a few per process ("Client
// tried to open too many connections to calaccessd"); after that every
// fetch returns nothing and only the system log says why. Sokki made a new
// store on each call, on threads without an autorelease pool, so on
// 2026-11-29 the startup pass over older meetings plus the reminder's
// 5-second tick used them all up two seconds after launch: no reminder,
// no guests, until the app quit. Apple: "an app should create one event
// store and reuse it" (EKEventStore documentation).
private let sharedLock = NSLock()
private var shared: EKEventStore?
// Whether `shared` was made with access: a store made before access was
// granted sees nothing, so the first one made after it replaces it.
private var sharedAllowed = false

private func sharedStore() -> EKEventStore {
    sharedLock.lock()
    defer { sharedLock.unlock() }
    let allowed = statusName() == "allowed"
    if let s = shared, sharedAllowed || !allowed { return s }
    let s = EKEventStore()
    shared = s
    sharedAllowed = allowed
    return s
}

private func resetShared() {
    sharedLock.lock()
    shared = nil
    sharedAllowed = false
    sharedLock.unlock()
}

private func statusText(_ s: EKParticipantStatus) -> String {
    switch s {
    case .pending: return "pending"
    case .accepted: return "accepted"
    case .declined: return "declined"
    case .tentative: return "tentative"
    case .delegated: return "delegated"
    case .completed: return "completed"
    case .inProcess: return "in_process"
    default: return "unknown"
    }
}

private func kindText(_ t: EKParticipantType) -> String {
    switch t {
    case .person: return "person"
    case .room: return "room"
    case .resource: return "resource"
    case .group: return "group"
    default: return "unknown"
    }
}

private func participant(_ p: EKParticipant) -> [String: Any] {
    var d: [String: Any] = [
        "email": p.url.absoluteString,
        "is_me": p.isCurrentUser,
        "status": statusText(p.participantStatus),
        "kind": kindText(p.participantType),
    ]
    if let name = p.name { d["name"] = name }
    return d
}

// A calendar's owner and the user's own address in its account. EventKit
// has no public API for either; `EKCalendar` answers these keys on macOS
// (checked with `instancesRespond(to:)`, macOS 26). A Google calendar
// someone else shared into the account names them in `sharedOwnerAddress`
// ("mailto:..."); the account's own calendars name the user there or in
// `ownerIdentityEmail`. Asked only when the selector exists, so a macOS
// without it gives no owner, and then every calendar counts.
private func text(_ cal: EKCalendar, _ key: String) -> String? {
    guard cal.responds(to: Selector(key)) else { return nil }
    guard let v = cal.value(forKey: key) else { return nil }
    let s: String
    if let u = v as? URL { s = u.absoluteString } else if let t = v as? String { s = t } else { return nil }
    let trimmed = s.trimmingCharacters(in: .whitespaces)
    return trimmed.isEmpty ? nil : trimmed
}

private func calendarInfo(_ cal: EKCalendar) -> [String: Any] {
    var d: [String: Any] = ["calendar": cal.title]
    if let owner = text(cal, "sharedOwnerAddress") ?? text(cal, "ownerIdentityEmail") {
        d["calendar_owner"] = owner
    }
    if let me = text(cal, "selfIdentityEmail") { d["calendar_self"] = me }
    return d
}

@_cdecl("sokki_calendar_events")
public func sokki_calendar_events(_ from: Double, _ to: Double) -> UnsafeMutablePointer<CChar> {
    guard statusName() == "allowed" else { return out("[]") }
    // The callers are Rust threads without an autorelease pool: without
    // this one, every fetched event (and what it holds) would stay until
    // the thread ends, which for the reminder's watcher is never.
    return autoreleasepool { () -> UnsafeMutablePointer<CChar> in
        let store = sharedStore()
        // With access, a working store always has calendars. None means
        // EventKit can't reach calaccessd: say so instead of "no events".
        if store.calendars(for: .event).isEmpty {
            return out("{\"error\":\"EventKit returned no calendars (calaccessd unreachable?)\"}")
        }
        let predicate = store.predicateForEvents(
            withStart: Date(timeIntervalSince1970: from),
            end: Date(timeIntervalSince1970: to),
            calendars: nil)
        var list: [[String: Any]] = []
        for e in store.events(matching: predicate) {
            var d: [String: Any] = [
                "title": e.title ?? "",
                "start": e.startDate.timeIntervalSince1970,
                "end": e.endDate.timeIntervalSince1970,
                "all_day": e.isAllDay,
                "attendees": (e.attendees ?? []).map(participant),
            ]
            if let url = e.url { d["url"] = url.absoluteString }
            if let location = e.location { d["location"] = location }
            if let notes = e.notes { d["notes"] = notes }
            if let organizer = e.organizer { d["organizer"] = participant(organizer) }
            if let source = e.calendar?.source?.title { d["account"] = source }
            if let cal = e.calendar {
                for (k, v) in calendarInfo(cal) { d[k] = v }
            }
            // One id for every occurrence of a repeating event (the index's
            // meeting series).
            if e.hasRecurrenceRules, let id = e.calendarItemExternalIdentifier { d["series_id"] = id }
            list.append(d)
        }
        guard JSONSerialization.isValidJSONObject(list),
              let data = try? JSONSerialization.data(withJSONObject: list),
              let text = String(data: data, encoding: .utf8)
        else { return out("{\"error\":\"events could not be written as JSON\"}") }
        return out(text)
    }
}

@_cdecl("sokki_calendar_free")
public func sokki_calendar_free(_ s: UnsafeMutablePointer<CChar>?) {
    free(s)
}
