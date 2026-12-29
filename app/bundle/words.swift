// Shows the user's words while they are still talking. Apple's own speech recognition, on this Mac only, nothing goes to the internet.
// In: 16 kHz mono sound (16 bit). Out: optional `@engine:<locale>:<mode>` status line, then after every change one line with all words so far.
// Prefers SpeechTranscriber with region-matched locale (e.g. en_IN from @rg=inzzzz) for better long-word & accent accuracy.
import AVFoundation
import Speech

@available(macOS 26.0, *)
func preferredLocale(from installed: [Locale]) -> Locale? {
    if let raw = ProcessInfo.processInfo.environment["ADASKIVE_SPEECH_LOCALE"]?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty {
        let want = raw.replacingOccurrences(of: "-", with: "_").lowercased()
        if let exact = installed.first(where: { $0.identifier.replacingOccurrences(of: "-", with: "_").lowercased() == want }) {
            return exact
        }
    }
    let me = Locale.current
    let lang = me.language.languageCode?.identifier.lowercased() ?? "en"
    // Extract explicit regional override (e.g. en_US@rg=inzzzz -> "IN") when present.
    let rgOverride: String? = {
        let id = me.identifier.lowercased()
        guard let range = id.range(of: "rg=") else { return nil }
        let tail = id[range.upperBound...].prefix(2)
        return tail.count == 2 && tail.allSatisfy(\.isLetter) ? String(tail).uppercased() : nil
    }()
    let regions: [String] = [rgOverride, me.region?.identifier.uppercased(), me.language.region?.identifier.uppercased()].compactMap { $0 }
    let sameLang = installed.filter { $0.language.languageCode?.identifier.lowercased() == lang }
    for reg in regions {
        if let hit = sameLang.first(where: { $0.region?.identifier.uppercased() == reg }) {
            return hit
        }
    }
    if let exact = sameLang.first(where: { $0.identifier.replacingOccurrences(of: "-", with: "_").lowercased() == me.identifier.split(separator: "@").first.map { String($0).replacingOccurrences(of: "-", with: "_").lowercased() } }) {
        return exact
    }
    return sameLang.first ?? installed.first
}

@available(macOS 26.0, *)
func joinTranscript(_ sure: String, _ part: String) -> String {
    let a = sure.trimmingCharacters(in: .whitespacesAndNewlines)
    let b = part.trimmingCharacters(in: .whitespacesAndNewlines)
    if a.isEmpty { return b }
    if b.isEmpty { return a }
    let noSpaceBefore: Set<Character> = [".", ",", "?", "!", ":", ";", ")", "]", "}", "'", "’"]
    if let first = b.first, noSpaceBefore.contains(first) { return a + b }
    if a.hasSuffix("-") || a.hasSuffix("(") { return a + b }
    return a + " " + b
}

@available(macOS 26.0, *)
func words() async throws {
    // SpeechTranscriber handles longer sentences, technical/long words, and regional locales (en_IN, en_GB, etc.)
    // much better than DictationTranscriber with .shortForm.
    if SpeechTranscriber.isAvailable, let l = preferredLocale(from: await SpeechTranscriber.installedLocales) {
        print("@engine:\(l.identifier):speech"); fflush(stdout)
        let t = SpeechTranscriber(locale: l, transcriptionOptions: [], reportingOptions: [.volatileResults, .fastResults], attributeOptions: [])
        try await listen(t) { sure in for try await r in t.results { sure(String(r.text.characters), r.isFinal) } }
    } else if let l = preferredLocale(from: await DictationTranscriber.installedLocales) {
        print("@engine:\(l.identifier):dictation"); fflush(stdout)
        let t = DictationTranscriber(locale: l, contentHints: [], transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [])
        try await listen(t) { sure in for try await r in t.results { sure(String(r.text.characters), r.isFinal) } }
    } else {
        print("@engine:none"); fflush(stdout)
    }
}

@available(macOS 26.0, *)
func listen(_ t: any SpeechModule, _ results: @escaping @Sendable ((String, Bool) -> Void) async throws -> Void) async throws {
    guard let f = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [t]), f.sampleRate == 16000, f.commonFormat == .pcmFormatInt16, f.channelCount == 1 else { return }
    let a = SpeechAnalyzer(modules: [t], options: .init(priority: .userInitiated, modelRetention: .processLifetime))
    let (sound, put) = AsyncStream<AnalyzerInput>.makeStream()
    try await a.prepareToAnalyze(in: f)
    let show = Task {
        nonisolated(unsafe) var sure = "", last = ""
        try await results { s, final in
            let all = joinTranscript(sure, s)
            if final { sure = all }
            if all != last { last = all; print(all); fflush(stdout) }
        }
    }
    try await a.start(inputSequence: sound)
    Thread.detachNewThread {
        // Carry over a 1-byte remainder if pipe read() returns an odd count so 16-bit PCM samples never misalign.
        var raw = [UInt8](repeating: 0, count: 3201)
        var carry: UInt8? = nil
        while true {
            let start = carry == nil ? 0 : 1
            if let c = carry { raw[0] = c; carry = nil }
            let got = raw.withUnsafeMutableBytes { buf in
                read(0, buf.baseAddress!.advanced(by: start), 3200)
            }
            if got <= 0 { put.finish(); return }
            let total = start + got
            if total == 1 { carry = raw[0]; continue }
            if total % 2 == 1 { carry = raw[total - 1] }
            let even = total & ~1
            let frames = even / 2
            let c = AVAudioPCMBuffer(pcmFormat: f, frameCapacity: AVAudioFrameCount(frames))!
            c.frameLength = c.frameCapacity
            _ = raw.withUnsafeBytes { buf in
                memcpy(c.int16ChannelData![0], buf.baseAddress!, even)
            }
            put.yield(AnalyzerInput(buffer: c))
        }
    }
    try await a.finalizeAndFinishThroughEndOfInput(); _ = try? await show.value
}
if #available(macOS 26.0, *) { do { try await words() } catch { FileHandle.standardError.write("words: \(error)\n".data(using: .utf8)!) } }
