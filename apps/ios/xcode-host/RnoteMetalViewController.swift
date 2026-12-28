import UIKit
import QuartzCore
import UniformTypeIdentifiers

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        let win = UIWindow(frame: UIScreen.main.bounds)
        let rootVC = RnoteMetalViewController()
        win.rootViewController = rootVC
        win.makeKeyAndVisible()
        self.window = win
        if let url = launchOptions?[.url] as? URL {
            rootVC.openExternalFileURL(url)
        }
        return true
    }

    func application(
        _ app: UIApplication,
        open url: URL,
        options: [UIApplication.OpenURLOptionsKey: Any] = [:]
    ) -> Bool {
        if let rootVC = window?.rootViewController as? RnoteMetalViewController {
            rootVC.openExternalFileURL(url)
            return true
        }
        return false
    }
}

/// UIKit + CAMetalLayer host driving `egui-wgpu` at up to 120Hz via `CADisplayLink`,
/// 240Hz coalesced Apple Pencil input, multi-touch navigation, and iPadOS Files integration.
final class RnoteMetalViewController: UIViewController, UIDocumentPickerDelegate {
    private enum PickerKind {
        case openDocument
        case importPdf
        case selectWorkspace
        case exportRnote
    }

    private var displayLink: CADisplayLink?
    private var initializedRust = false
    private var activeFingerTouches = Set<UITouch>()
    private var currentPickerKind: PickerKind?
    private var pendingExternalURL: URL?

    override func loadView() {
        let metalView = MetalCanvasView()
        metalView.isMultipleTouchEnabled = true
        self.view = metalView
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        initializeMetalAndRustIfNeeded()
        startDisplayLink()
        if let pending = pendingExternalURL {
            pendingExternalURL = nil
            openExternalFileURL(pending)
        }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        initializeMetalAndRustIfNeeded()
        guard initializedRust else { return }
        let scale = Float(view.window?.screen.scale ?? UIScreen.main.scale)
        let bounds = view.bounds
        if let metalLayer = view.layer as? CAMetalLayer {
            metalLayer.contentsScale = CGFloat(scale)
        }
        rnote_egui_ios_resize(Float(bounds.width), Float(bounds.height), scale)
    }

    deinit {
        displayLink?.invalidate()
    }

    private func initializeMetalAndRustIfNeeded() {
        guard !initializedRust else { return }
        guard let metalLayer = view.layer as? CAMetalLayer else { return }
        let scale = Float(view.window?.screen.scale ?? UIScreen.main.scale)
        let bounds = view.bounds
        let widthPt = max(Float(bounds.width), 320.0)
        let heightPt = max(Float(bounds.height), 320.0)

        metalLayer.contentsScale = CGFloat(scale)
        metalLayer.pixelFormat = .bgra8Unorm
        metalLayer.isOpaque = true

        let docsPath = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first?.path
        let layerPtr = Unmanaged.passUnretained(metalLayer).toOpaque()
        if let docsPath {
            docsPath.withCString { docsPtr in
                initializedRust = rnote_egui_ios_init(layerPtr, widthPt, heightPt, scale, docsPtr)
            }
        } else {
            initializedRust = rnote_egui_ios_init(layerPtr, widthPt, heightPt, scale, nil)
        }
    }

    private func startDisplayLink() {
        guard displayLink == nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(onDisplayLink(_:)))
        if #available(iOS 15.0, *) {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        }
        link.add(to: .main, forMode: .common)
        displayLink = link
    }

    @objc private func onDisplayLink(_ link: CADisplayLink) {
        guard initializedRust else { return }
        let fileAction = rnote_egui_ios_render_frame(link.timestamp)
        if fileAction != 0 {
            handleFileAction(fileAction)
        }
    }

    func openExternalFileURL(_ url: URL) {
        guard initializedRust else {
            pendingExternalURL = url
            return
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer {
            if scoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        guard let data = try? Data(contentsOf: url) else { return }
        let filename = url.lastPathComponent
        let docsCopyURL = copyIntoAppDocumentsIfNeeded(filename: filename, data: data)
        let savedPath = docsCopyURL?.path ?? url.path

        data.withUnsafeBytes { rawBuf in
            guard let basePtr = rawBuf.bindMemory(to: UInt8.self).baseAddress else { return }
            filename.withCString { namePtr in
                savedPath.withCString { pathPtr in
                    _ = rnote_egui_ios_open_file_bytes(namePtr, basePtr, rawBuf.count, pathPtr)
                }
            }
        }
    }

    private func copyIntoAppDocumentsIfNeeded(filename: String, data: Data) -> URL? {
        guard let docsDir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first else {
            return nil
        }
        let dest = docsDir.appendingPathComponent(filename)
        if ((try? data.write(to: dest, options: .atomic)) != nil) {
            return dest
        }
        return nil
    }

    private func handleFileAction(_ action: UInt32) {
        switch action {
        case 1:
            presentOpenDocumentPicker(pdfOnly: false)
        case 2:
            presentExportRnotePicker()
        case 3:
            presentOpenDocumentPicker(pdfOnly: true)
        case 4:
            presentWorkspaceFolderPicker()
        default:
            break
        }
    }

    private func presentOpenDocumentPicker(pdfOnly: Bool) {
        let rnoteType = UTType(filenameExtension: "rnote") ?? UTType.data
        let inkbookType = UTType(filenameExtension: "inkbook") ?? UTType.data
        let types: [UTType] = pdfOnly ? [UTType.pdf] : [rnoteType, inkbookType, UTType.pdf]
        currentPickerKind = pdfOnly ? .importPdf : .openDocument
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        picker.delegate = self
        picker.allowsMultipleSelection = false
        present(picker, animated: true)
    }

    private func presentWorkspaceFolderPicker() {
        currentPickerKind = .selectWorkspace
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [UTType.folder])
        picker.delegate = self
        picker.allowsMultipleSelection = false
        present(picker, animated: true)
    }

    private func presentExportRnotePicker() {
        var outPtr: UnsafeMutablePointer<UInt8>?
        var outLen: Int = 0
        guard rnote_egui_ios_export_active_rnote(&outPtr, &outLen), let ptr = outPtr, outLen > 0 else {
            return
        }
        defer {
            rnote_egui_ios_free_buffer(ptr, outLen)
        }
        let data = Data(bytes: ptr, count: outLen)

        var nameBuf = [UInt8](repeating: 0, count: 256)
        let written = rnote_egui_ios_active_filename(&nameBuf, nameBuf.count)
        let filename: String
        if written > 0, let decoded = String(bytes: nameBuf.prefix(written), encoding: .utf8) {
            filename = decoded
        } else {
            filename = "Note.rnote"
        }

        let tempURL = FileManager.default.temporaryDirectory.appendingPathComponent(filename)
        guard (try? data.write(to: tempURL, options: .atomic)) != nil else { return }
        _ = copyIntoAppDocumentsIfNeeded(filename: filename, data: data)

        currentPickerKind = .exportRnote
        let picker = UIDocumentPickerViewController(forExporting: [tempURL], asCopy: true)
        picker.delegate = self
        present(picker, animated: true)
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first, let kind = currentPickerKind else { return }
        currentPickerKind = nil

        switch kind {
        case .openDocument, .importPdf:
            openExternalFileURL(url)
        case .selectWorkspace:
            let scoped = url.startAccessingSecurityScopedResource()
            defer {
                if scoped {
                    url.stopAccessingSecurityScopedResource()
                }
            }
            url.path.withCString { dirPtr in
                rnote_egui_ios_set_workspace_dir(dirPtr)
            }
        case .exportRnote:
            break
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        currentPickerKind = nil
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        handleTouches(touches, event: event, phase: 0)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        handleTouches(touches, event: event, phase: 1)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        handleTouches(touches, event: event, phase: 2)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        handleTouches(touches, event: event, phase: 3)
    }

    private func handleTouches(_ touches: Set<UITouch>, event: UIEvent?, phase: UInt8) {
        var fingerTouches: [UITouch] = []
        for touch in touches {
            if touch.type == .pencil {
                forwardPencilTouch(touch, event: event, phase: phase)
            } else {
                if phase == 0 || phase == 1 {
                    activeFingerTouches.insert(touch)
                }
                fingerTouches.append(touch)
            }
        }

        let fingerCount = UInt32(max(activeFingerTouches.count, fingerTouches.isEmpty ? 0 : 1))
        for touch in fingerTouches {
            let loc = touch.location(in: view)
            let maxForce = max(touch.maximumPossibleForce, 0.001)
            let force = touch.maximumPossibleForce > 0 ? Float(touch.force / maxForce) : 0.0
            let rawPtr = Unmanaged.passUnretained(touch).toOpaque()
            let touchId = UInt64(bitPattern: Int64(Int(bitPattern: rawPtr)))
            rnote_egui_ios_push_touch(touchId, phase, Float(loc.x), Float(loc.y), force, fingerCount)
            if phase == 2 || phase == 3 {
                activeFingerTouches.remove(touch)
            }
        }
    }

    private func forwardPencilTouch(_ touch: UITouch, event: UIEvent?, phase: UInt8) {
        let samples = event?.coalescedTouches(for: touch) ?? [touch]
        for sample in samples {
            let loc = sample.location(in: view)
            let maxForce = max(sample.maximumPossibleForce, 0.001)
            let pressure = Float(sample.force / maxForce)
            let tiltX = Float(cos(sample.altitudeAngle) * cos(sample.azimuthAngle(in: view)))
            let tiltY = Float(cos(sample.altitudeAngle) * sin(sample.azimuthAngle(in: view)))
            rnote_egui_ios_push_stylus_sample(
                phase,
                Float(loc.x),
                Float(loc.y),
                pressure,
                tiltX,
                tiltY,
                sample.timestamp
            )
        }
    }
}

final class MetalCanvasView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    override var canBecomeFirstResponder: Bool { true }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var handled = false
        for press in presses {
            guard let key = press.key else { continue }
            switch key.keyCode {
            case .keyboardDeleteOrBackspace:
                rnote_egui_ios_push_key(0, true)
                handled = true
            case .keyboardReturnOrEnter:
                rnote_egui_ios_push_key(1, true)
                handled = true
            case .keyboardEscape:
                rnote_egui_ios_push_key(2, true)
                handled = true
            case .keyboardTab:
                rnote_egui_ios_push_key(3, true)
                handled = true
            default:
                let chars = key.characters
                if !chars.isEmpty && !chars.unicodeScalars.allSatisfy({ $0.value < 0x20 }) {
                    chars.withCString { ptr in
                        rnote_egui_ios_push_text(ptr)
                    }
                    handled = true
                }
            }
        }
        if !handled {
            super.pressesBegan(presses, with: event)
        }
    }
}
