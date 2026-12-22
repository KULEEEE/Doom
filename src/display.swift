import Foundation
import ScreenCaptureKit
import VideoToolbox
import CoreImage

func emit(_ data: Data) {
    var length = UInt32(data.count).bigEndian
    FileHandle.standardOutput.write(Data(bytes: &length, count: 4))
    FileHandle.standardOutput.write(data)
}

final class Capture: NSObject, SCStreamOutput, SCStreamDelegate {
    let context = CIContext()
    var encoder: VTCompressionSession?
    var stream: SCStream?
    func start() async throws {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        guard let display = content.displays.first(where: { $0.displayID == CGMainDisplayID() }) else { exit(2) }
        let config = SCStreamConfiguration()
        let scale = min(1.0, 1440.0 / Double(max(display.width, display.height)))
        config.width = Int(Double(display.width) * scale) & ~1
        config.height = Int(Double(display.height) * scale) & ~1
        config.minimumFrameInterval = CMTime(value: 1, timescale: 20)
        config.queueDepth = 3
        config.showsCursor = true
        config.pixelFormat = kCVPixelFormatType_32BGRA
        if ProcessInfo.processInfo.environment["DOOM_JPEG"] != "1" {
            guard VTCompressionSessionCreate(allocator: nil, width: Int32(config.width), height: Int32(config.height),
                codecType: kCMVideoCodecType_H264, encoderSpecification: nil, imageBufferAttributes: nil,
                compressedDataAllocator: nil, outputCallback: { _, _, status, _, sample in
                    guard status == noErr, let sample, let block = sample.dataBuffer,
                          let format = sample.formatDescription else { return }
                    let start: [UInt8] = [0,0,0,1]
                    var frame = Data()
                    for index in 0...1 {
                        var ptr: UnsafePointer<UInt8>?
                        var size = 0
                        if CMVideoFormatDescriptionGetH264ParameterSetAtIndex(format, parameterSetIndex: index,
                            parameterSetPointerOut: &ptr, parameterSetSizeOut: &size,
                            parameterSetCountOut: nil, nalUnitHeaderLengthOut: nil) == noErr, let ptr {
                            frame.append(contentsOf: start)
                            frame.append(ptr, count: size)
                        }
                    }
                    guard let bytes = try? block.dataBytes() else { return }
                    var offset = 0
                    while offset + 4 <= bytes.count {
                        let size = bytes[offset..<offset+4].reduce(0) { ($0 << 8) | Int($1) }
                        offset += 4
                        guard offset + size <= bytes.count else { return }
                        frame.append(contentsOf: start)
                        frame.append(bytes[offset..<offset+size])
                        offset += size
                    }
                    emit(frame)
                }, refcon: nil, compressionSessionOut: &encoder) == noErr, let encoder else { exit(3) }
            VTSessionSetProperty(encoder, key: kVTCompressionPropertyKey_RealTime, value: kCFBooleanTrue)
            VTSessionSetProperty(encoder, key: kVTCompressionPropertyKey_AllowFrameReordering, value: kCFBooleanFalse)
            VTSessionSetProperty(encoder, key: kVTCompressionPropertyKey_ProfileLevel, value: kVTProfileLevel_H264_Baseline_AutoLevel)
            VTSessionSetProperty(encoder, key: kVTCompressionPropertyKey_MaxKeyFrameInterval, value: 20 as CFNumber)
            VTSessionSetProperty(encoder, key: kVTCompressionPropertyKey_AverageBitRate, value: 2500000 as CFNumber)
        }
        let filter = SCContentFilter(display: display, excludingWindows: [])
        let capture = SCStream(filter: filter, configuration: config, delegate: self)
        stream = capture
        try capture.addStreamOutput(self, type: .screen, sampleHandlerQueue: DispatchQueue(label: "doom.screen"))
        try await capture.startCapture()
    }
    func stream(_ stream: SCStream, didStopWithError error: Error) { exit(4) }
    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        if let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false)
            as? [[SCStreamFrameInfo: Any]],
           let raw = attachments.first?[.status] as? Int,
           let status = SCFrameStatus(rawValue: raw) {
            if status == .blank || status == .suspended || status == .stopped { exit(4) }
            guard status == .complete || status == .started else { return }
        }
        guard let buffer = sample.imageBuffer else { return }
        if let encoder {
            VTCompressionSessionEncodeFrame(encoder, imageBuffer: buffer,
                presentationTimeStamp: sample.presentationTimeStamp, duration: .invalid,
                frameProperties: nil, sourceFrameRefcon: nil, infoFlagsOut: nil)
        } else if let jpg = context.jpegRepresentation(of: CIImage(cvPixelBuffer: buffer),
            colorSpace: CGColorSpaceCreateDeviceRGB(), options: [:]) {
            emit(jpg)
        }
    }
}
let capture = Capture()
Task {
    do { try await capture.start() } catch { exit(1) }
}
dispatchMain()
