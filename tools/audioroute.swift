// Minimal CoreAudio default-output-device switcher (macOS, stdlib only).
// Usage: swift audioroute.swift list | get | set "<device name>"
// Used to route VICE's coreaudio playback to the silent BlackHole virtual
// device while keeping WAV recording alive, then restore the user's device.
import CoreAudio
import Foundation

func devices() -> [(id: AudioDeviceID, name: String, outputs: Int)] {
    var size: UInt32 = 0
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDevices,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size)
    let n = Int(size) / MemoryLayout<AudioDeviceID>.size
    var ids = [AudioDeviceID](repeating: 0, count: n)
    AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids)
    var out: [(AudioDeviceID, String, Int)] = []
    for id in ids {
        var nameAddr = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyDeviceNameCFString,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain)
        var name: Unmanaged<CFString>? = nil
        var nsz = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        let st = AudioObjectGetPropertyData(id, &nameAddr, 0, nil, &nsz, &name)
        let nm = (st == noErr && name != nil) ? (name!.takeRetainedValue() as String) : "?"
        // count output channels
        var chAddr = AudioObjectPropertyAddress(
            mSelector: kAudioDevicePropertyStreamConfiguration,
            mScope: kAudioDevicePropertyScopeOutput,
            mElement: kAudioObjectPropertyElementMain)
        var csz: UInt32 = 0
        var outputs = 0
        if AudioObjectGetPropertyDataSize(id, &chAddr, 0, nil, &csz) == noErr && csz > 0 {
            let buf = UnsafeMutableRawPointer.allocate(byteCount: Int(csz), alignment: 8)
            if AudioObjectGetPropertyData(id, &chAddr, 0, nil, &csz, buf) == noErr {
                let abl = buf.assumingMemoryBound(to: AudioBufferList.self)
                let buffers = UnsafeMutableAudioBufferListPointer(abl)
                for b in buffers { outputs += Int(b.mNumberChannels) }
            }
            buf.deallocate()
        }
        out.append((id, nm, outputs))
    }
    return out
}

func defaultOutput() -> AudioDeviceID {
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDefaultOutputDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    var id: AudioDeviceID = 0
    var sz = UInt32(MemoryLayout<AudioDeviceID>.size)
    AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &sz, &id)
    return id
}

let args = CommandLine.arguments
let devs = devices()
if args.count < 2 || args[1] == "list" {
    let def = defaultOutput()
    for d in devs {
        print("\(d.id)\t\(d.name)\tout=\(d.outputs)\(d.id == def ? "\t[DEFAULT]" : "")")
    }
} else if args[1] == "get" {
    let def = defaultOutput()
    print(devs.first(where: { $0.id == def })?.name ?? "unknown(\(def))")
} else if args[1] == "set" {
    guard args.count >= 3 else { fputs("need device name\n", stderr); exit(2) }
    let want = args[2]
    guard let target = devs.first(where: { $0.name == want && $0.outputs > 0 }) else {
        fputs("no output device named '\(want)'\n", stderr); exit(1)
    }
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDefaultOutputDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    var id = target.id
    let st = AudioObjectSetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil,
                                        UInt32(MemoryLayout<AudioDeviceID>.size), &id)
    if st != noErr { fputs("set failed: \(st)\n", stderr); exit(1) }
    print("default output -> \(want)")
} else {
    fputs("unknown command\n", stderr); exit(2)
}