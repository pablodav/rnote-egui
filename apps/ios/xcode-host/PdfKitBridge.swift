import PDFKit
import CoreGraphics

/// Swift PDFKit wrapper providing RGBA8 page bitmaps to `IosPdfProvider`.
final class PdfKitBridge {
    private let document: PDFDocument

    init?(url: URL) {
        guard let doc = PDFDocument(url: url) else { return nil }
        self.document = doc
    }

    func renderPage(index: Int, width: Int, height: Int, into buffer: UnsafeMutablePointer<UInt8>) -> Bool {
        guard let page = document.page(at: index) else { return false }
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue
        guard let ctx = CGContext(
            data: buffer,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: width * 4,
            space: colorSpace,
            bitmapInfo: bitmapInfo
        ) else {
            return false
        }

        ctx.setFillColor(red: 1, green: 1, blue: 1, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))

        let bounds = page.bounds(for: .mediaBox)
        ctx.scaleBy(x: CGFloat(width) / bounds.width, y: CGFloat(height) / bounds.height)
        page.draw(with: .mediaBox, to: ctx)
        return true
    }
}
