import Foundation
import AppKit
import PDFKit
import Vision
import Speech
import AVFoundation
import ImageIO
import CoreMedia

public typealias CancelCheck = @convention(c) (UnsafeMutableRawPointer?) -> Bool
struct MediaError: Error { let message: String }

func recognize(_ image: CGImage) throws -> String {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = true
    try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
    return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
}
func thumbnail(_ page: PDFPage) -> CGImage? {
    return page.thumbnail(of: NSSize(width:1200,height:1600),for:.mediaBox).cgImage(forProposedRect:nil,context:nil,hints:nil)
}
func speechPermission(_ cancelled: () -> Bool) throws {
    var status = SFSpeechRecognizer.authorizationStatus()
    if status == .notDetermined {
        let signal = DispatchSemaphore(value:0)
        SFSpeechRecognizer.requestAuthorization { value in status=value;signal.signal() }
        while signal.wait(timeout:.now()+0.2) == .timedOut {
            if cancelled() {throw MediaError(message:"Extraction canceled.")}
        }
    }
    if status != .authorized {throw MediaError(message:"Allow Speech Recognition for College Companion in macOS Privacy & Security, or add a transcript manually. No cloud fallback is used.")}
}
func exportClip(_ asset: AVAsset, start: Double, length:Double, cancelled:()->Bool) throws -> URL {
    let output=FileManager.default.temporaryDirectory.appendingPathComponent("cc-audio-\(UUID().uuidString).m4a")
    guard let exporter=AVAssetExportSession(asset:asset,presetName:AVAssetExportPresetAppleM4A) else {throw MediaError(message:"This audio format could not be read.")}
    exporter.outputURL=output;exporter.outputFileType = .m4a
    exporter.timeRange=CMTimeRange(start:CMTime(seconds:start,preferredTimescale:600),duration:CMTime(seconds:length,preferredTimescale:600))
    let signal=DispatchSemaphore(value:0)
    exporter.exportAsynchronously { signal.signal() }
    let deadline=Date().addingTimeInterval(120)
    while signal.wait(timeout:.now()+0.2) == .timedOut {
        if cancelled() || Date()>deadline {exporter.cancelExport();try? FileManager.default.removeItem(at:output);throw MediaError(message:"Extraction canceled.")}
    }
    guard exporter.status == .completed else {try? FileManager.default.removeItem(at:output);throw MediaError(message:"The audio track could not be extracted. Add a transcript manually.")}
    return output
}
func transcribe(_ asset: AVAsset, locale:String, cancelled:()->Bool) throws -> [[String:Any]] {
    try speechPermission(cancelled)
    guard let recognizer=SFSpeechRecognizer(locale:Locale(identifier:locale)),recognizer.supportsOnDeviceRecognition else {
        throw MediaError(message:"On-device speech recognition is unavailable for this language on this Mac. Choose another language or add a transcript manually. No audio was sent to a server.")
    }
    recognizer.queue=OperationQueue()
    let duration=asset.duration.seconds
    guard duration.isFinite && duration > 0 && duration <= 10800 else {throw MediaError(message:"Use an audio or video recording shorter than three hours.")}
    var chunks=[[String:Any]]()
    var start=0.0
    while start < duration {
        if cancelled(){throw MediaError(message:"Extraction canceled.")}
        let length=min(50.0,duration-start)
        let url=try exportClip(asset,start:start,length:length,cancelled:cancelled)
        defer {try? FileManager.default.removeItem(at:url)}
        let request=SFSpeechURLRecognitionRequest(url:url)
        request.requiresOnDeviceRecognition=true
        request.shouldReportPartialResults=true
        request.taskHint = .dictation
        let signal=DispatchSemaphore(value:0)
        var transcript:SFTranscription?
        var taskError:Error?
        let task=recognizer.recognitionTask(with:request) { result,error in
            if let result=result {transcript=result.bestTranscription;if result.isFinal{signal.signal()}}
            if let error=error {taskError=error;signal.signal()}
        }
        let deadline=Date().addingTimeInterval(100)
        while signal.wait(timeout:.now()+0.2) == .timedOut {
            if cancelled()||Date()>deadline {task.cancel();throw MediaError(message:cancelled() ? "Extraction canceled." : "On-device transcription timed out. Try a shorter recording or add a transcript.")}
        }
        task.finish()
        if let transcript=transcript,!transcript.formattedString.isEmpty {
            chunks.append(["text":transcript.formattedString,"startSeconds":start,"endSeconds":min(duration,start+length)])
        } else if taskError != nil {
            throw MediaError(message:"macOS could not transcribe this recording on-device. Check language support or add a transcript manually. No cloud fallback is used.")
        }
        start += length
    }
    return chunks
}

@_cdecl("cc_media_extract")
public func ccMediaExtract(_ path:UnsafePointer<CChar>,_ mode:UnsafePointer<CChar>,_ language:UnsafePointer<CChar>,_ pageIndex:Int32,_ withAudio:Bool,_ cancel:CancelCheck?,_ context:UnsafeMutableRawPointer?) -> UnsafeMutablePointer<CChar>? {
    let cancelled = {cancel?(context) ?? false}
    var result=[String:Any]()
    do {
        let url=URL(fileURLWithPath:String(cString:path))
        let mode=String(cString:mode)
        if mode == "cloud" {
            result=["cloud":(try? url.resourceValues(forKeys:[.isUbiquitousItemKey]).isUbiquitousItem) ?? false]
        } else if mode == "pdf" || mode == "preview" {
            guard let document=PDFDocument(url:url),document.pageCount<=1000 else {throw MediaError(message:"Use a readable PDF with no more than 1,000 pages.")}
            if mode == "preview" {
                guard pageIndex>=0,let page=document.page(at:Int(pageIndex)),let image=thumbnail(page) else {throw MediaError(message:"This PDF page is unavailable.")}
                let bitmap=NSBitmapImageRep(cgImage:image)
                guard let data=bitmap.representation(using:.png,properties:[:]) else {throw MediaError(message:"The PDF preview could not be created.")}
                result=["previewPng":data.base64EncodedString(),"pageCount":document.pageCount]
            } else {
                var chunks=[[String:Any]]()
                var totalBytes=0
                for index in 0..<document.pageCount {
                    if cancelled(){throw MediaError(message:"Extraction canceled.")}
                    let chunk: [String:Any]? = try autoreleasepool {
                        guard let page=document.page(at:index) else {return nil}
                        var text=page.string?.trimmingCharacters(in:.whitespacesAndNewlines) ?? ""
                        if text.isEmpty,let image=thumbnail(page){text=try recognize(image)}
                        if text.isEmpty{return nil}
                        return ["text":String(text.prefix(100000)),"page":index+1]
                    }
                    if let chunk=chunk{totalBytes += (chunk["text"] as? String ?? "").utf8.count;if totalBytes>16*1024*1024 {throw MediaError(message:"This PDF contains too much text. Split it into chapter PDFs and import them separately.")};chunks.append(chunk)}
                }
                result=["chunks":chunks,"pageCount":document.pageCount]
            }
        } else if mode == "image" {
            guard let source=CGImageSourceCreateWithURL(url as CFURL,nil),
                let image=CGImageSourceCreateThumbnailAtIndex(source,0,[kCGImageSourceCreateThumbnailFromImageAlways:true,kCGImageSourceThumbnailMaxPixelSize:1800] as CFDictionary) else {throw MediaError(message:"This image format could not be read.")}
            result=["chunks":[["text":try recognize(image),"page":1]]]
        } else if mode == "audio" || mode == "video" {
            let asset=AVURLAsset(url:url)
            var chunks=[[String:Any]]()
            var warnings=[String]()
            if withAudio {
                do {chunks += try transcribe(asset,locale:String(cString:language),cancelled:cancelled)}catch let error as MediaError {if cancelled(){throw error};warnings.append(error.message)}
            }
            if mode == "video" {
                let duration=asset.duration.seconds
                guard duration.isFinite && duration>0 && duration<=10800 else {throw MediaError(message:"Use a video shorter than three hours.")}
                let generator=AVAssetImageGenerator(asset:asset)
                generator.appliesPreferredTrackTransform=true
                generator.maximumSize=CGSize(width:1600,height:1200)
                let interval=max(30.0,duration/120.0)
                var second=0.0
                while second<duration {
                    if cancelled(){throw MediaError(message:"Extraction canceled.")}
                    let text:String=try autoreleasepool {
                        guard let image=try? generator.copyCGImage(at:CMTime(seconds:second,preferredTimescale:600),actualTime:nil) else {return ""}
                        return try recognize(image)
                    }
                    if !text.isEmpty {chunks.append(["text":String(text.prefix(30000)),"startSeconds":second,"endSeconds":min(duration,second+interval)])}
                    second+=interval
                }
            }
            result=["chunks":chunks,"warnings":warnings,"duration":asset.duration.seconds]
        } else {throw MediaError(message:"Unsupported native extraction format.")}
    } catch let error as MediaError {result=["error":error.message]}
      catch {result=["error":"macOS could not extract this material. Add readable text or a transcript manually."]}
    guard let data=try? JSONSerialization.data(withJSONObject:result),let value=String(data:data,encoding:.utf8) else {return nil}
    return strdup(value)
}
@_cdecl("cc_media_free")
public func ccMediaFree(_ pointer:UnsafeMutablePointer<CChar>?) {free(pointer)}
