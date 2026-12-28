// Shows the user's words while they are still talking. Apple's own speech recognition, on this Mac only, nothing goes to the internet.
// In: 16 kHz mono sound (16 bit). Out: after every change one line with all words so far. It ends when the sound ends.
// It says nothing at all when this Mac cannot do it (older than macOS 26, or the language is not installed); it never downloads anything.
import AVFoundation
import Speech

@available(macOS 26.0, *) func words() async throws {
    let me = Locale.current
    func best(_ have: [Locale]) -> Locale? { let mine = have.filter { $0.language.languageCode == me.language.languageCode }; return mine.first { $0.region == me.region } ?? mine.first }
    // The dictation engine shows words every 0.25 s, the other one every second (measured).
    if let l = best(await DictationTranscriber.installedLocales) {
        let t = DictationTranscriber(locale: l, contentHints: [.shortForm], transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [])
        try await listen(t) { sure in for try await r in t.results { sure(String(r.text.characters), r.isFinal) } }
    } else if SpeechTranscriber.isAvailable, let l = best(await SpeechTranscriber.installedLocales) {
        let t = SpeechTranscriber(locale: l, transcriptionOptions: [], reportingOptions: [.volatileResults, .fastResults], attributeOptions: [])
        try await listen(t) { sure in for try await r in t.results { sure(String(r.text.characters), r.isFinal) } }
    }
}

@available(macOS 26.0, *) func listen(_ t: any SpeechModule, _ results: @escaping @Sendable ((String, Bool) -> Void) async throws -> Void) async throws {
    guard let f = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [t]), f.sampleRate == 16000, f.commonFormat == .pcmFormatInt16, f.channelCount == 1 else { return }
    let a = SpeechAnalyzer(modules: [t], options: .init(priority: .userInitiated, modelRetention: .processLifetime))
    let (sound, put) = AsyncStream<AnalyzerInput>.makeStream()
    try await a.prepareToAnalyze(in: f)
    let show = Task {
        nonisolated(unsafe) var sure = "", last = ""
        try await results { s, final in
            let all = (sure + " " + s).split(whereSeparator: \.isWhitespace).joined(separator: " "); if final { sure = all }
            if all != last { last = all; print(all); fflush(stdout) }
        }
    }
    try await a.start(inputSequence: sound)
    Thread.detachNewThread {
        var b = [Int16](repeating: 0, count: 1600)
        while true { // as much as is there: 20 ms pieces, more when it has to catch up
            let n = read(0, &b, 3200); if n <= 1 { put.finish(); return }
            let c = AVAudioPCMBuffer(pcmFormat: f, frameCapacity: AVAudioFrameCount(n / 2))!; c.frameLength = c.frameCapacity; c.int16ChannelData![0].update(from: b, count: n / 2); put.yield(AnalyzerInput(buffer: c))
        }
    }
    try await a.finalizeAndFinishThroughEndOfInput(); _ = try? await show.value
}
if #available(macOS 26.0, *) { do { try await words() } catch { FileHandle.standardError.write("words: \(error)\n".data(using: .utf8)!) } }
