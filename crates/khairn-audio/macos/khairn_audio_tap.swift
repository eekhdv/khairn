import AVFoundation
import AudioToolbox
import CoreAudio
import Foundation

// Tagged stdout framing: [channel: u8 (0 = mic, 1 = system)] [byte_len: u32 LE] [pcm16le bytes]
private let TARGET_SAMPLE_RATE: Double = 16000.0
private let MAX_FRAME_SAMPLES: Int = 8192
private let writeQueue = DispatchQueue(label: "dev.khairn.audio-tap.stdout")
private let stdoutHandle = FileHandle.standardOutput

private func emitFrame(channel: UInt8, pcm16: [Int16]) {
    if pcm16.isEmpty { return }
    let cappedCount = min(pcm16.count, MAX_FRAME_SAMPLES)
    let byteLen = UInt32(cappedCount * 2)
    var header = Data(capacity: 5)
    header.append(channel)
    var leLen = byteLen.littleEndian
    withUnsafeBytes(of: &leLen) { header.append(contentsOf: $0) }
    var payload = Data(capacity: Int(byteLen))
    for i in 0..<cappedCount {
        var leSample = pcm16[i].littleEndian
        withUnsafeBytes(of: &leSample) { payload.append(contentsOf: $0) }
    }
    writeQueue.sync {
        stdoutHandle.write(header)
        stdoutHandle.write(payload)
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
        let pcm16 = floatMonoToResampledPcm16(
            samples: mono,
            sourceRate: buffer.format.sampleRate,
            targetRate: TARGET_SAMPLE_RATE
        )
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
    var ioProcID: AudioDeviceIOProcID?
    let procStatus = AudioDeviceCreateIOProcIDWithBlock(&ioProcID, aggID, handle.queue) { _, inInputData, _, _, _ in
        let abl = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inInputData))
        guard let firstBuf = abl.first, firstBuf.mDataByteSize > 0, let mData = firstBuf.mData else {
            return
        }
        let channels = max(1, Int(firstBuf.mNumberChannels))
        let totalFloats = Int(firstBuf.mDataByteSize) / MemoryLayout<Float>.size
        let frameCount = totalFloats / channels
        guard frameCount > 0 else { return }

        let ptr = mData.assumingMemoryBound(to: Float.self)
        var mono = [Float](repeating: 0.0, count: frameCount)
        if channels == 1 {
            for i in 0..<frameCount { mono[i] = ptr[i] }
        } else {
            let inv = 1.0 / Float(channels)
            for i in 0..<frameCount {
                var sum: Float = 0.0
                for c in 0..<channels {
                    sum += ptr[i * channels + c]
                }
                mono[i] = sum * inv
            }
        }
        let pcm16 = floatMonoToResampledPcm16(
            samples: mono,
            sourceRate: sourceRate,
            targetRate: TARGET_SAMPLE_RATE
        )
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
