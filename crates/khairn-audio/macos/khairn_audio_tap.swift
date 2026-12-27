import AVFoundation
import AudioToolbox
import CoreAudio
import Foundation

// Tagged stdout framing: [channel: u8 (0 = mic, 1 = system)] [byte_len: u32 LE] [pcm16le bytes]
private let TARGET_SAMPLE_RATE: Double = 16000.0
private let MAX_FRAME_SAMPLES: Int = 8192
private let TARGET_BATCH_SAMPLES: Int = 1024 // ~64ms at 16 kHz
private let writeQueue = DispatchQueue(label: "dev.khairn.audio-tap.stdout")
private let stdoutHandle = FileHandle.standardOutput
private var micAccum = [Int16]()
private var sysAccum = [Int16]()

private func writePacketLocked(channel: UInt8, pcm16: [Int16]) {
    if pcm16.isEmpty { return }
    var offset = 0
    while offset < pcm16.count {
        let count = min(pcm16.count - offset, MAX_FRAME_SAMPLES)
        let byteLen = UInt32(count * 2)
        var header = Data(capacity: 5)
        header.append(channel)
        var leLen = byteLen.littleEndian
        withUnsafeBytes(of: &leLen) { header.append(contentsOf: $0) }
        var payload = Data(capacity: Int(byteLen))
        for i in offset..<(offset + count) {
            var leSample = pcm16[i].littleEndian
            withUnsafeBytes(of: &leSample) { payload.append(contentsOf: $0) }
        }
        stdoutHandle.write(header)
        stdoutHandle.write(payload)
        offset += count
    }
}

private func emitFrame(channel: UInt8, pcm16: [Int16]) {
    if pcm16.isEmpty { return }
    writeQueue.sync {
        if channel == 0 {
            micAccum.append(contentsOf: pcm16)
            if micAccum.count >= TARGET_BATCH_SAMPLES {
                let batch = micAccum
                micAccum.removeAll(keepingCapacity: true)
                writePacketLocked(channel: 0, pcm16: batch)
            }
        } else {
            sysAccum.append(contentsOf: pcm16)
            if sysAccum.count >= TARGET_BATCH_SAMPLES {
                let batch = sysAccum
                sysAccum.removeAll(keepingCapacity: true)
                writePacketLocked(channel: 1, pcm16: batch)
            }
        }
    }
}

private func flushAccumulatedFrames() {
    writeQueue.sync {
        if !micAccum.isEmpty {
            let batch = micAccum
            micAccum.removeAll()
            writePacketLocked(channel: 0, pcm16: batch)
        }
        if !sysAccum.isEmpty {
            let batch = sysAccum
            sysAccum.removeAll()
            writePacketLocked(channel: 1, pcm16: batch)
        }
    }
}

private final class MonoResampler {
    private let sourceRate: Double
    private let targetRate: Double
    private let inputFormat: AVAudioFormat?
    private let outputFormat: AVAudioFormat?
    private let converter: AVAudioConverter?

    init(sourceRate: Double, targetRate: Double) {
        self.sourceRate = sourceRate
        self.targetRate = targetRate
        if abs(sourceRate - targetRate) >= 1.0,
           let inFmt = AVAudioFormat(
               commonFormat: .pcmFormatFloat32,
               sampleRate: sourceRate,
               channels: 1,
               interleaved: false
           ),
           let outFmt = AVAudioFormat(
               commonFormat: .pcmFormatInt16,
               sampleRate: targetRate,
               channels: 1,
               interleaved: true
           ),
           let conv = AVAudioConverter(from: inFmt, to: outFmt) {
            conv.sampleRateConverterQuality = .max
            self.inputFormat = inFmt
            self.outputFormat = outFmt
            self.converter = conv
        } else {
            self.inputFormat = nil
            self.outputFormat = nil
            self.converter = nil
        }
    }

    func convert(samples: [Float]) -> [Int16] {
        guard !samples.isEmpty, sourceRate > 0 else { return [] }
        if abs(sourceRate - targetRate) < 1.0 {
            return floatMonoToResampledPcm16(
                samples: samples,
                sourceRate: sourceRate,
                targetRate: targetRate
            )
        }
        guard let inFmt = inputFormat,
              let outFmt = outputFormat,
              let conv = converter,
              let inBuf = AVAudioPCMBuffer(
                  pcmFormat: inFmt,
                  frameCapacity: AVAudioFrameCount(samples.count)
              ) else {
            return floatMonoToResampledPcm16(
                samples: samples,
                sourceRate: sourceRate,
                targetRate: targetRate
            )
        }
        inBuf.frameLength = AVAudioFrameCount(samples.count)
        if let dst = inBuf.floatChannelData?[0] {
            for i in 0..<samples.count {
                dst[i] = samples[i]
            }
        }
        let ratio = targetRate / sourceRate
        let outCap = AVAudioFrameCount(max(16, Int(ceil(Double(samples.count) * ratio)) + 16))
        guard let outBuf = AVAudioPCMBuffer(pcmFormat: outFmt, frameCapacity: outCap) else {
            return floatMonoToResampledPcm16(
                samples: samples,
                sourceRate: sourceRate,
                targetRate: targetRate
            )
        }
        var consumed = false
        var convErr: NSError?
        let status = conv.convert(to: outBuf, error: &convErr) { _, outStatus in
            if consumed {
                outStatus.pointee = .noDataNow
                return nil
            }
            consumed = true
            outStatus.pointee = .haveData
            return inBuf
        }
        if status == .error || convErr != nil || outBuf.frameLength == 0 {
            return floatMonoToResampledPcm16(
                samples: samples,
                sourceRate: sourceRate,
                targetRate: targetRate
            )
        }
        let count = Int(outBuf.frameLength)
        guard let int16Ptr = outBuf.int16ChannelData?[0] else {
            return []
        }
        var result = [Int16]()
        result.reserveCapacity(count)
        for i in 0..<count {
            result.append(int16Ptr[i])
        }
        return result
    }
}

private func floatMonoToResampledPcm16(
    samples: [Float],
    sourceRate: Double,
    targetRate: Double
) -> [Int16] {
    guard !samples.isEmpty, sourceRate > 0 else { return [] }
    if abs(sourceRate - targetRate) < 1.0 {
        return samples.map { s in
            let clamped = max(-1.0, min(1.0, s))
            return Int16(clamped * Float(Int16.max))
        }
    }
    let ratio = sourceRate / targetRate
    let outCount = max(1, Int(Double(samples.count) / ratio))
    var out = [Int16]()
    out.reserveCapacity(outCount)
    for i in 0..<outCount {
        let pos = Double(i) * ratio
        let idx = Int(pos)
        let frac = Float(pos - Double(idx))
        let a = samples[min(idx, samples.count - 1)]
        let b = samples[min(idx + 1, samples.count - 1)]
        let val = max(-1.0, min(1.0, a + (b - a) * frac))
        out.append(Int16(val * Float(Int16.max)))
    }
    return out
}

private func getDefaultDeviceName(selector: AudioObjectPropertySelector) -> String? {
    var deviceID = kAudioObjectUnknown
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    var addr = AudioObjectPropertyAddress(
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    let status = AudioObjectGetPropertyData(
        AudioObjectID(kAudioObjectSystemObject),
        &addr,
        0,
        nil,
        &size,
        &deviceID
    )
    guard status == noErr, deviceID != kAudioObjectUnknown else { return nil }

    var nameAddr = AudioObjectPropertyAddress(
        mSelector: kAudioObjectPropertyName,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    var unmanagedName: Unmanaged<CFString>?
    var nameSize = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    let nameStatus = AudioObjectGetPropertyData(
        deviceID,
        &nameAddr,
        0,
        nil,
        &nameSize,
        &unmanagedName
    )
    guard nameStatus == noErr, let cfName = unmanagedName?.takeRetainedValue() else {
        return nil
    }
    return cfName as String
}

private func getDefaultOutputDeviceUID() -> String? {
    var deviceID = kAudioObjectUnknown
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDefaultOutputDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    guard AudioObjectGetPropertyData(
        AudioObjectID(kAudioObjectSystemObject),
        &addr,
        0,
        nil,
        &size,
        &deviceID
    ) == noErr, deviceID != kAudioObjectUnknown else {
        return nil
    }

    var uidAddr = AudioObjectPropertyAddress(
        mSelector: kAudioDevicePropertyDeviceUID,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    var unmanagedUID: Unmanaged<CFString>?
    var uidSize = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    guard AudioObjectGetPropertyData(
        deviceID,
        &uidAddr,
        0,
        nil,
        &uidSize,
        &unmanagedUID
    ) == noErr, let cfUID = unmanagedUID?.takeRetainedValue() else {
        return nil
    }
    return cfUID as String
}

private func runProbe() {
    let osVer = ProcessInfo.processInfo.operatingSystemVersion
    let versionString = "\(osVer.majorVersion).\(osVer.minorVersion).\(osVer.patchVersion)"
    let tapSupported: Bool
    if #available(macOS 14.2, *) {
        tapSupported = true
    } else {
        tapSupported = false
    }
    let micStatus = AVCaptureDevice.authorizationStatus(for: .audio)
    let payload: [String: Any] = [
        "defaultMic": getDefaultDeviceName(selector: kAudioHardwarePropertyDefaultInputDevice) as Any,
        "systemTapSupported": tapSupported,
        "macosVersion": versionString,
        "micAuthorized": micStatus == .authorized,
    ]
    if let jsonData = try? JSONSerialization.data(withJSONObject: payload, options: [.sortedKeys]),
       let text = String(data: jsonData, encoding: .utf8) {
        print(text)
    } else {
        fputs("failed to serialize probe json\n", stderr)
        exit(1)
    }
}

private func startMicCapture(engine: AVAudioEngine) throws {
    let input = engine.inputNode
    let format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0, format.channelCount > 0 else {
        throw NSError(
            domain: "dev.khairn.audio-tap",
            code: 2,
            userInfo: [NSLocalizedDescriptionKey: "No valid microphone input format available."]
        )
    }

    let micResampler = MonoResampler(sourceRate: format.sampleRate, targetRate: TARGET_SAMPLE_RATE)
    input.installTap(onBus: 0, bufferSize: 2048, format: format) { buffer, _ in
        let frames = Int(buffer.frameLength)
        guard frames > 0, let channels = buffer.floatChannelData else { return }
        let chCount = Int(buffer.format.channelCount)
        var mono = [Float](repeating: 0.0, count: frames)
        for ch in 0..<chCount {
            let ptr = channels[ch]
            for i in 0..<frames {
                mono[i] += ptr[i]
            }
        }
        let inv = 1.0 / Float(max(1, chCount))
        for i in 0..<frames { mono[i] *= inv }
        let pcm16 = micResampler.convert(samples: mono)
        emitFrame(channel: 0, pcm16: pcm16)
    }

    engine.prepare()
    try engine.start()
}

private final class SystemTapHandle {
    var tapID: AudioObjectID = kAudioObjectUnknown
    var aggregateDeviceID: AudioObjectID = kAudioObjectUnknown
    var ioProcID: AudioDeviceIOProcID?
    let queue = DispatchQueue(label: "dev.khairn.audio-tap.system")

    func stop() {
        if #available(macOS 14.2, *) {
            if aggregateDeviceID != kAudioObjectUnknown {
                if let proc = ioProcID {
                    AudioDeviceStop(aggregateDeviceID, proc)
                    AudioDeviceDestroyIOProcID(aggregateDeviceID, proc)
                    ioProcID = nil
                }
                AudioHardwareDestroyAggregateDevice(aggregateDeviceID)
                aggregateDeviceID = kAudioObjectUnknown
            }
            if tapID != kAudioObjectUnknown {
                AudioHardwareDestroyProcessTap(tapID)
                tapID = kAudioObjectUnknown
            }
        }
    }
}

private func getDeviceSampleRate(_ deviceID: AudioObjectID) -> Double {
    var rate: Float64 = 48000.0
    var size = UInt32(MemoryLayout<Float64>.size)
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioDevicePropertyNominalSampleRate,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    _ = AudioObjectGetPropertyData(deviceID, &addr, 0, nil, &size, &rate)
    return rate > 0 ? rate : 48000.0
}

@available(macOS 14.2, *)
private func startSystemTap() throws -> SystemTapHandle {
    let handle = SystemTapHandle()
    let tapDesc = CATapDescription(stereoGlobalTapButExcludeProcesses: [])
    tapDesc.name = "Khairn System Audio Tap"
    tapDesc.isPrivate = true
    tapDesc.muteBehavior = .unmuted

    var tapID: AudioObjectID = kAudioObjectUnknown
    let tapStatus = AudioHardwareCreateProcessTap(tapDesc, &tapID)
    guard tapStatus == noErr, tapID != kAudioObjectUnknown else {
        throw NSError(
            domain: "dev.khairn.audio-tap",
            code: Int(tapStatus),
            userInfo: [NSLocalizedDescriptionKey: "AudioHardwareCreateProcessTap failed (\(tapStatus)). Check System Audio Recording permission."]
        )
    }
    handle.tapID = tapID

    var subDevices: [[String: Any]] = []
    if let outputUID = getDefaultOutputDeviceUID() {
        subDevices.append([kAudioSubDeviceUIDKey: outputUID])
    }
    let aggUID = "dev.khairn.tap.\(UUID().uuidString)"
    let tapList: [[String: Any]] = [
        [
            kAudioSubTapUIDKey: tapDesc.uuid.uuidString,
            kAudioSubTapDriftCompensationKey: true,
        ]
    ]
    let aggDesc: [String: Any] = [
        kAudioAggregateDeviceNameKey: "Khairn Aggregate Tap",
        kAudioAggregateDeviceUIDKey: aggUID,
        kAudioAggregateDeviceIsPrivateKey: true,
        kAudioAggregateDeviceIsStackedKey: false,
        kAudioAggregateDeviceTapAutoStartKey: true,
        kAudioAggregateDeviceSubDeviceListKey: subDevices,
        kAudioAggregateDeviceTapListKey: tapList,
    ]

    var aggID: AudioObjectID = kAudioObjectUnknown
    let aggStatus = AudioHardwareCreateAggregateDevice(aggDesc as CFDictionary, &aggID)
    guard aggStatus == noErr, aggID != kAudioObjectUnknown else {
        handle.stop()
        throw NSError(
            domain: "dev.khairn.audio-tap",
            code: Int(aggStatus),
            userInfo: [NSLocalizedDescriptionKey: "AudioHardwareCreateAggregateDevice failed (\(aggStatus))."]
        )
    }
    handle.aggregateDeviceID = aggID

    let sourceRate = getDeviceSampleRate(aggID)
    let sysResampler = MonoResampler(sourceRate: sourceRate, targetRate: TARGET_SAMPLE_RATE)
    var ioProcID: AudioDeviceIOProcID?
    let procStatus = AudioDeviceCreateIOProcIDWithBlock(&ioProcID, aggID, handle.queue) { _, inInputData, _, _, _ in
        let abl = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inInputData))
        guard !abl.isEmpty else { return }

        var frameCount = 0
        var totalChannels = 0
        for buf in abl {
            let ch = max(1, Int(buf.mNumberChannels))
            guard buf.mDataByteSize > 0, buf.mData != nil else { continue }
            let bufFrames = (Int(buf.mDataByteSize) / MemoryLayout<Float>.size) / ch
            if bufFrames > 0 {
                if frameCount == 0 {
                    frameCount = bufFrames
                } else {
                    frameCount = min(frameCount, bufFrames)
                }
                totalChannels += ch
            }
        }
        guard frameCount > 0, totalChannels > 0 else { return }

        var mono = [Float](repeating: 0.0, count: frameCount)
        for buf in abl {
            let ch = max(1, Int(buf.mNumberChannels))
            guard buf.mDataByteSize > 0, let mData = buf.mData else { continue }
            let bufFrames = (Int(buf.mDataByteSize) / MemoryLayout<Float>.size) / ch
            guard bufFrames >= frameCount else { continue }
            let ptr = mData.assumingMemoryBound(to: Float.self)
            if ch == 1 {
                for i in 0..<frameCount {
                    mono[i] += ptr[i]
                }
            } else {
                for i in 0..<frameCount {
                    var sum: Float = 0.0
                    let base = i * ch
                    for c in 0..<ch {
                        sum += ptr[base + c]
                    }
                    mono[i] += sum
                }
            }
        }
        let inv = 1.0 / Float(totalChannels)
        for i in 0..<frameCount { mono[i] *= inv }

        let pcm16 = sysResampler.convert(samples: mono)
        emitFrame(channel: 1, pcm16: pcm16)
    }

    guard procStatus == noErr, let proc = ioProcID else {
        handle.stop()
        throw NSError(
            domain: "dev.khairn.audio-tap",
            code: Int(procStatus),
            userInfo: [NSLocalizedDescriptionKey: "AudioDeviceCreateIOProcIDWithBlock failed (\(procStatus))."]
        )
    }
    handle.ioProcID = proc

    let startStatus = AudioDeviceStart(aggID, proc)
    guard startStatus == noErr else {
        handle.stop()
        throw NSError(
            domain: "dev.khairn.audio-tap",
            code: Int(startStatus),
            userInfo: [NSLocalizedDescriptionKey: "AudioDeviceStart failed (\(startStatus))."]
        )
    }
    return handle
}

private var mode = "probe"
let args = CommandLine.arguments
if let idx = args.firstIndex(of: "--mode"), idx + 1 < args.count {
    mode = args[idx + 1]
}

if mode == "probe" {
    runProbe()
    exit(0)
}

if mode != "mic-only" && mode != "dual" {
    fputs("Usage: khairn-audio-tap --mode <probe|mic-only|dual>\n", stderr)
    exit(2)
}

let engine = AVAudioEngine()
private var tapHandle: SystemTapHandle?

let cleanup = {
    engine.inputNode.removeTap(onBus: 0)
    engine.stop()
    tapHandle?.stop()
    flushAccumulatedFrames()
}

signal(SIGINT, SIG_IGN)
signal(SIGTERM, SIG_IGN)
let sigInt = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)
sigInt.setEventHandler {
    cleanup()
    exit(0)
}
sigInt.resume()

let sigTerm = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
sigTerm.setEventHandler {
    cleanup()
    exit(0)
}
sigTerm.resume()

do {
    try startMicCapture(engine: engine)
    if mode == "dual" {
        if #available(macOS 14.2, *) {
            tapHandle = try startSystemTap()
        } else {
            throw NSError(
                domain: "dev.khairn.audio-tap",
                code: 3,
                userInfo: [NSLocalizedDescriptionKey: "System audio capture requires macOS 14.2 or later."]
            )
        }
    }
} catch {
    cleanup()
    fputs("\(error.localizedDescription)\n", stderr)
    exit(1)
}

RunLoop.main.run()
