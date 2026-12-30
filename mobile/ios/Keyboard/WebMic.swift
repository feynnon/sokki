// The microphone inside the keyboard.
//
// iOS lets no keyboard open the microphone itself. WebKit can: a tiny web
// view in the keyboard calls getUserMedia, WebKit's own media process records
// under Sokki's microphone permission, and the page hands the audio back. So
// nobody has to switch to the app to speak. Public APIs only, but Apple has
// not said that it approves (KNOWN_ISSUES). The other way, sending people to
// the app and back, is what VivaDicta does; mobile/ios/README.md compares.
//
// The page and the ways it can get stuck are taken from Parakeet Keyboard
// (https://github.com/tgrozier25/parakeet-keyboard, MIT, © 2026 Timothy
// Grozier), which has the technique from Hex (https://github.com/anomalyco/hex,
// MIT, © 2026 Christopher Langton). Licence texts: THIRD_PARTY.md.
// SPDX-License-Identifier: GPL-3.0-only

import AVFAudio
import WebKit

@MainActor
final class WebMic: NSObject, WKUIDelegate, WKNavigationDelegate, WKScriptMessageHandler {
    /// 16 kHz mono, in order.
    var onAudio: (([Int16]) -> Void)?
    /// It can't record; the reason, for the log.
    var onFailure: ((String) -> Void)?

    private weak var host: UIView?
    private var web: WKWebView?
    private var loaded = false
    private var healthy = false
    private var rebuilds = 0

    /// Every recording has a number; messages of an earlier one are dropped.
    private var session = 0
    private var wanted = false
    private var heard = false
    private var attempt = 0
    private var beat: Timer?
    private var watchdog: Task<Void, Never>?
    /// The speech model is being prepared, which keeps the phone busy: the
    /// page gets more time before a fresh one starts all over.
    var patient = false
    private var stopped: CheckedContinuation<Void, Never>?

    private var rate = 48_000.0
    private var converter: AVAudioConverter?

    /// The keyboard is on screen: have the page ready, so the first tap
    /// doesn't wait. A page left in an earlier view hangs in getUserMedia.
    func prepare(in view: UIView) {
        guard !wanted else { return }
        host = view
        if web?.superview !== view { build() }
    }

    func start(in view: UIView) {
        session += 1
        wanted = true
        heard = false
        attempt = 1
        host = view
        if web?.superview !== view { build() }
        begin()
    }

    /// Returns once the page has handed over the last audio (2 s at most).
    func stop() async {
        guard wanted else { return }
        wanted = false
        watchdog?.cancel()
        beat?.invalidate()
        guard loaded, heard else {
            run("micStop()")
            return
        }
        run("micStop()")
        let mine = session
        Task {
            try? await Task.sleep(for: .seconds(2))
            if session == mine { finishStop() }
        }
        await withCheckedContinuation { stopped = $0 }
    }

    private func finishStop() {
        stopped?.resume()
        stopped = nil
    }

    private func run(_ js: String) { web?.evaluateJavaScript(js) }

    private func begin() {
        guard loaded else { return } // starts when the page is there
        run("micStart(\(session))")
        // The page closes the microphone when these stop: a keyboard iOS put
        // away in the middle must not go on listening.
        beat?.invalidate()
        beat = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.run("beat()") }
        }
        arm()
    }

    /// No sound in 2.5 s, or 7 s while the model loads (the page hangs, or another app holds the audio):
    /// once more with a fresh page, then give up.
    private func arm() {
        watchdog?.cancel()
        watchdog = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(2500))
            if self?.patient == true { try? await Task.sleep(for: .milliseconds(4500)) }
            guard let self, !Task.isCancelled, wanted, !heard else { return }
            again("no audio in \(patient ? 7 : 2.5) s")
        }
    }

    private func again(_ why: String) {
        guard wanted else { return }
        guard attempt == 1, !heard else { return fail(why) }
        attempt = 2
        Shared.log.info("keyboard mic: \(why, privacy: .public); trying a fresh page")
        build()
        arm() // the page may never load
    }

    private func fail(_ why: String) {
        wanted = false
        watchdog?.cancel()
        beat?.invalidate()
        run("micStop()")
        onFailure?(why)
    }

    private func build() {
        tearDown()
        guard let host else { return }
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []
        config.websiteDataStore = .nonPersistent()
        config.userContentController.add(WeakHandler(self), name: "mic")
        let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 2, height: 2), configuration: config)
        web.uiDelegate = self
        web.navigationDelegate = self
        web.isUserInteractionEnabled = false
        web.accessibilityElementsHidden = true
        web.alpha = 0.02 // hidden, or 0, and WebKit won't record
        host.addSubview(web)
        self.web = web
        // getUserMedia wants an https page; this one is never fetched.
        web.loadHTMLString(Self.page, baseURL: URL(string: "https://keyboard.sokki.invalid/"))
    }

    func tearDown() {
        loaded = false
        healthy = false
        beat?.invalidate()
        guard let web else { return }
        web.stopLoading()
        web.configuration.userContentController.removeScriptMessageHandler(forName: "mic")
        web.removeFromSuperview()
        self.web = nil
    }

    func webView(_ webView: WKWebView, didFinish _: WKNavigation!) {
        guard webView === web else { return }
        loaded = true
        // Starts WebKit's media process without opening the microphone: the
        // first getUserMedia then takes 0.5 s instead of 1.9 s.
        run("warm(); devices()")
        if wanted { begin() }
        // A page that doesn't answer this is the one that hangs later.
        Task { [weak self, weak webView] in
            try? await Task.sleep(for: .seconds(1))
            guard let self, webView === web, !healthy, !wanted, rebuilds < 3 else { return }
            rebuilds += 1
            build()
        }
    }

    func webView(
        _: WKWebView, requestMediaCapturePermissionFor _: WKSecurityOrigin,
        initiatedByFrame _: WKFrameInfo, type: WKMediaCaptureType,
        decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void
    ) {
        // The real permission is the app's.
        decisionHandler(type == .microphone ? .grant : .deny)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        guard webView === web else { return }
        tearDown() // the next keyboard or tap builds a new page
        if stopped != nil { finishStop() }
        if wanted { again("the page ended") }
    }

    func userContentController(_: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.webView === web, let m = message.body as? [String: Any], let type = m["type"] as? String else { return }
        if let from = m["session"] as? Int, from != session { return }
        switch type {
        case "devices":
            healthy = true
            rebuilds = 0
        case "started":
            let r = m["rate"] as? Double ?? 0
            guard r > 0 else { return again("opened at 0 Hz") }
            rate = r
            converter = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: r, channels: 1, interleaved: false)
                .flatMap { AVAudioConverter(from: $0, to: Self.format) }
            Shared.log.info("keyboard mic: open at \(Int(r)) Hz after \(Int(m["ms"] as? Double ?? 0)) ms")
        case "pcm":
            guard let text = m["data"] as? String, let data = Data(base64Encoded: text) else { return }
            let samples = data.withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
            // Exact zeros are a dead microphone, not a quiet room.
            if !heard, samples.contains(where: { $0 != 0 }) {
                heard = true
                watchdog?.cancel()
            }
            if heard { deliver(samples) }
        case "interrupted": if wanted { again("interrupted") }
        case "stopped": finishStop()
        case "error": if wanted { again(m["message"] as? String ?? "error") }
        default: break
        }
    }

    private static let format = AVAudioFormat(
        commonFormat: .pcmFormatInt16, sampleRate: 16_000, channels: 1, interleaved: true)!

    private func deliver(_ samples: [Float]) {
        guard let converter, let buffer = AVAudioPCMBuffer(
            pcmFormat: converter.inputFormat, frameCapacity: AVAudioFrameCount(samples.count)),
            let out = AVAudioPCMBuffer(
                pcmFormat: Self.format,
                frameCapacity: AVAudioFrameCount(Double(samples.count) * 16_000 / rate) + 32) else { return }
        buffer.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { buffer.floatChannelData![0].update(from: $0.baseAddress!, count: samples.count) }
        var given = false
        converter.convert(to: out, error: nil) { _, status in
            status.pointee = given ? .noDataNow : .haveData
            defer { given = true }
            return given ? nil : buffer
        }
        if out.frameLength > 0 {
            onAudio?(Array(UnsafeBufferPointer(start: out.int16ChannelData![0], count: Int(out.frameLength))))
        }
    }

    private static let page = """
    <!doctype html><meta charset="utf-8"><script>
    let ctx = null, stream = null, src = null, node = null, on = false, session = 0, last = 0;
    const post = (m) => webkit.messageHandlers.mic.postMessage(m);
    const release = (s) => s.getTracks().forEach((t) => t.stop());
    // A suspended context opens no microphone (no orange dot).
    function warm() {
      if (ctx) return;
      try { ctx = new AudioContext(); if (ctx.state === "running") ctx.suspend(); } catch (e) { ctx = null; }
    }
    function cool() { const c = ctx; ctx = null; if (c) c.close().catch(() => {}); }
    // A context from before the headphones came or went can open at 0 Hz.
    navigator.mediaDevices.addEventListener("devicechange", () => { if (!on && ctx) { cool(); warm(); } });
    function devices() {
      navigator.mediaDevices.enumerateDevices().then(() => post({ type: "devices" }), () => {});
    }
    function beat() { last = Date.now(); }
    setInterval(() => { if (on && Date.now() - last > 3000) micStop(); }, 500);
    async function micStart(s) {
      if (on) return;
      on = true; session = s; beat();
      const t0 = performance.now();
      try {
        if (ctx && !(ctx.sampleRate > 0)) cool();
        warm();
        const gum = navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1,
          echoCancellation: false, noiseSuppression: false, autoGainControl: true } });
        let m;
        try { [m] = await Promise.all([gum, ctx.resume()]); }
        catch (e) { gum.then(release, () => {}); throw e; } // never leave a late one open
        if (!on || session !== s) { release(m); return; }
        stream = m;
        const track = m.getAudioTracks()[0];
        if (track) track.onended = () => {
          if (on && session === s) { post({ type: "interrupted", session: s }); micStop(); }
        };
        src = ctx.createMediaStreamSource(m);
        node = ctx.createScriptProcessor(4096, 1, 1);
        node.onaudioprocess = (e) => {
          if (!on || session !== s) return;
          const b = new Uint8Array(new Float32Array(e.inputBuffer.getChannelData(0)).buffer);
          let str = "";
          for (let i = 0; i < b.length; i += 0x8000) str += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
          post({ type: "pcm", session: s, data: btoa(str) });
        };
        src.connect(node); node.connect(ctx.destination);
        post({ type: "started", session: s, rate: ctx.sampleRate, ms: performance.now() - t0 });
      } catch (e) {
        if (!on || session !== s) return;
        on = false;
        post({ type: "error", session: s, message: String((e && e.name) || e) });
      }
    }
    async function micStop() {
      const was = on && !!stream, s = session, c = ctx, st = stream, sr = src, n = node;
      // Off the globals first: a start during close() gets a fresh context.
      on = false; ctx = stream = src = node = null;
      try { if (n) n.disconnect(); if (sr) sr.disconnect(); } catch (e) {}
      if (st) release(st);
      if (was) post({ type: "stopped", session: s });
      if (c) { try { await c.close(); } catch (e) {} }
      warm();
    }
    </script>
    """
}

/// WebKit keeps its handlers alive; this one lets go.
private final class WeakHandler: NSObject, WKScriptMessageHandler {
    weak var target: WKScriptMessageHandler?
    init(_ target: WKScriptMessageHandler) { self.target = target }
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        target?.userContentController(c, didReceive: m)
    }
}
