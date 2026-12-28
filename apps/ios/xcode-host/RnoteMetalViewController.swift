import UIKit
import QuartzCore

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        let win = UIWindow(frame: UIScreen.main.bounds)
        win.rootViewController = RnoteMetalViewController()
        win.makeKeyAndVisible()
        self.window = win
        return true
    }
}

/// Minimal UIKit + CAMetalLayer host forwarding 240Hz coalesced Apple Pencil samples
/// and two-finger pan/zoom gestures to `librnote_egui_ios.a`.
final class RnoteMetalViewController: UIViewController {
    private var isPencilActive = false

    override func loadView() {
        let metalView = MetalCanvasView()
        metalView.isMultipleTouchEnabled = true
        self.view = metalView
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        rnote_egui_ios_init(Unmanaged.passUnretained(view).toOpaque())

        let pan = UIPanGestureRecognizer(target: self, action: #selector(handleTwoFingerPan(_:)))
        pan.minimumNumberOfTouches = 2
        pan.maximumNumberOfTouches = 2
        view.addGestureRecognizer(pan)

        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(handlePinch(_:)))
        view.addGestureRecognizer(pinch)
    }

    @objc private func handleTwoFingerPan(_ recognizer: UIPanGestureRecognizer) {
        guard !isPencilActive else { return }
        let delta = recognizer.translation(in: view)
        let loc = recognizer.location(in: view)
        rnote_egui_ios_push_touch_pan_zoom(
            Float(delta.x),
            Float(delta.y),
            1.0,
            Float(loc.x),
            Float(loc.y)
        )
        recognizer.setTranslation(.zero, in: view)
    }

    @objc private func handlePinch(_ recognizer: UIPinchGestureRecognizer) {
        guard !isPencilActive else { return }
        let loc = recognizer.location(in: view)
        rnote_egui_ios_push_touch_pan_zoom(
            0.0,
            0.0,
            Float(recognizer.scale),
            Float(loc.x),
            Float(loc.y)
        )
        recognizer.scale = 1.0
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardPencilTouches(touches, event: event, phase: 0)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardPencilTouches(touches, event: event, phase: 1)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardPencilTouches(touches, event: event, phase: 2)
        isPencilActive = false
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardPencilTouches(touches, event: event, phase: 3)
        isPencilActive = false
    }

    private func forwardPencilTouches(_ touches: Set<UITouch>, event: UIEvent?, phase: UInt8) {
        for touch in touches where touch.type == .pencil {
            isPencilActive = (phase == 0 || phase == 1)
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
}

final class MetalCanvasView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
}
