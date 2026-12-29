import AVFoundation
import UIKit
import UserNotifications

// The one page of an Umobi app on iPhones and iPads. Rust draws all of it; this passes on touches and text, and does what only
// the system can do.

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
  var window: UIWindow?

  func application(_ app: UIApplication, didFinishLaunchingWithOptions o: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
    // The folder that all Umobi apps share, once they are in one app group; until then one of its own.
    let files = FileManager.default
    let own = files.urls(for: .documentDirectory, in: .userDomainMask)[0]
    let shared = files.containerURL(forSecurityApplicationGroupIdentifier: "group.org.umobi")
    let folder = (shared ?? own).appendingPathComponent("Umobi", isDirectory: true)
    try? files.createDirectory(at: folder, withIntermediateDirectories: true)
    umobi_start(folder.path, shared == nil ? "" : own.path) { what, with, length in
      let word = String(cString: what!)
      let bytes = length == 0 ? Data() : Data(bytes: with!, count: length)
      DispatchQueue.main.async { Page.now?.does(word, bytes) }
    }
    window = UIWindow(frame: UIScreen.main.bounds)
    window!.rootViewController = Page()
    window!.makeKeyAndVisible()
    return true
  }

  func application(_ app: UIApplication, open url: URL, options: [UIApplication.OpenURLOptionsKey: Any] = [:]) -> Bool { link(url) }
  func application(_ app: UIApplication, continue activity: NSUserActivity, restorationHandler: @escaping ([UIUserActivityRestoring]?) -> Void) -> Bool {
    activity.webpageURL.map(link) ?? false
  }
  /// https://calendar.umobi.org/open/explore: an app and an area of it.
  private func link(_ url: URL) -> Bool {
    guard let app = url.host?.split(separator: ".").first else { return false }
    let parts = url.pathComponents.filter { $0 != "/" }
    umobi_told("open", "\(app)/\(parts.count > 1 ? parts[1] : "")")
    return true
  }
}

final class Page: UIViewController {
  static weak var now: Page?
  let canvas = Canvas()
  var player: AVAudioPlayer?
  var light = false
  var copied = -1  // the clipboard's count, as far as Rust knows
  override var preferredStatusBarStyle: UIStatusBarStyle { light ? .darkContent : .lightContent }

  override func viewDidLoad() {
    super.viewDidLoad()
    Page.now = self
    view.backgroundColor = UIColor(red: 0.078, green: 0.09, blue: 0.122, alpha: 1)
    view.addSubview(canvas)
    canvas.translatesAutoresizingMaskIntoConstraints = false
    // Clear of the hole of the camera, the bars of the system and its keyboard.
    NSLayoutConstraint.activate([
      canvas.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
      canvas.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor),
      canvas.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor),
      canvas.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
    ])
    let c = NotificationCenter.default
    c.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in umobi_told("pause", "on"); umobi_gone() }
    c.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
      self?.canvas.surface()
      umobi_told("pause", "off")
      // Only that there is something new: the system asks its user before an app may read it.
      let n = UIPasteboard.general.changeCount
      if let self, n != self.copied { self.copied = n; umobi_told("copied", "") }
    }
  }

  override func traitCollectionDidChange(_ before: UITraitCollection?) {
    super.traitCollectionDidChange(before)
    umobi_told("light", traitCollection.userInterfaceStyle == .light ? "on" : "off")
  }

  func does(_ what: String, _ bytes: Data) {
    let s = what == "sound" ? "" : String(decoding: bytes, as: UTF8.self)
    switch what {
    case "open":
      let url = s.range(of: "^[a-zA-Z][a-zA-Z0-9+.-]+:", options: .regularExpression) != nil ? URL(string: s) : nil
      if let url { UIApplication.shared.open(url) } else { show(URL(fileURLWithPath: s)) }
    case "copy":
      UIPasteboard.general.string = s
      copied = UIPasteboard.general.changeCount
    case "clip": umobi_told("clip", UIPasteboard.general.hasStrings ? UIPasteboard.general.string ?? "" : "")
    case "fails":
      let a = UIAlertController(title: nil, message: s, preferredStyle: .alert)
      a.addAction(UIAlertAction(title: "OK", style: .default))
      present(a, animated: true)
    case "notify": say(s)
    case "sound":
      player = try? AVAudioPlayer(data: bytes)
      player?.play()
    case "buzz": UIImpactFeedbackGenerator(style: .medium).impactOccurred()
    case "keyboard": _ = s == "on" ? canvas.becomeFirstResponder() : canvas.resignFirstResponder()
    case "around":
      let l = s.split(separator: "\n")
      let n = Int(l[0].dropFirst(), radix: 16) ?? 0
      view.backgroundColor = UIColor(red: CGFloat(n >> 16 & 255) / 255, green: CGFloat(n >> 8 & 255) / 255, blue: CGFloat(n & 255) / 255, alpha: 1)
      light = l.count > 1 && l[1] == "true"
      setNeedsStatusBarAppearanceUpdate()
    default: NSLog("UMOBI %@ %@", what, s)
    }
  }

  /// A file goes to whichever app takes it.
  private func show(_ file: URL) {
    let v = UIActivityViewController(activityItems: [file], applicationActivities: nil)
    v.popoverPresentationController?.sourceView = view
    present(v, animated: true)
  }

  private func say(_ s: String) {
    let l = s.split(separator: "\n", maxSplits: 1).map(String.init)
    let center = UNUserNotificationCenter.current()
    center.requestAuthorization(options: [.alert, .sound]) { ok, _ in
      guard ok else { return }
      let c = UNMutableNotificationContent()
      c.title = l.first ?? ""
      c.body = l.count > 1 ? l[1] : ""
      center.add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
    }
  }
}

/// The view that Rust draws on. It takes the text of the system's keyboard, for those who prefer it to Umokey.
final class Canvas: UIView, UIKeyInput {
  override class var layerClass: AnyClass { CAMetalLayer.self }
  private var fingers: [UITouch: Int32] = [:]
  private var shown = CGSize.zero

  override init(frame: CGRect) {
    super.init(frame: frame)
    isMultipleTouchEnabled = true
    contentScaleFactor = UIScreen.main.nativeScale
  }
  required init?(coder: NSCoder) { fatalError("there is no storyboard") }

  func surface() {
    let k = contentScaleFactor
    let size = CGSize(width: (bounds.width * k).rounded(), height: (bounds.height * k).rounded())
    guard size.width > 0, size.height > 0 else { return }
    (layer as! CAMetalLayer).drawableSize = size
    umobi_surface(Unmanaged.passUnretained(layer).toOpaque(), UInt32(size.width), UInt32(size.height), Float(k))
    shown = bounds.size
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    if bounds.size != shown { surface() }
  }

  private func pass(_ touches: Set<UITouch>, _ phase: Int32) {
    for t in touches {
      if phase == 0 { fingers[t] = (0...).first { n in !fingers.values.contains(n) } }
      guard let n = fingers[t] else { continue }
      let p = t.preciseLocation(in: self)
      umobi_touch(phase, n, Float(p.x * contentScaleFactor), Float(p.y * contentScaleFactor), t.timestamp)
      if phase == 1 || phase == 3 { fingers[t] = nil }
    }
  }
  override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent?) { pass(t, 0) }
  override func touchesMoved(_ t: Set<UITouch>, with e: UIEvent?) { pass(t, 2) }
  override func touchesEnded(_ t: Set<UITouch>, with e: UIEvent?) { pass(t, 1) }
  override func touchesCancelled(_ t: Set<UITouch>, with e: UIEvent?) { pass(t, 3) }

  override var canBecomeFirstResponder: Bool { true }
  var hasText: Bool { true }
  func insertText(_ s: String) { if s == "\n" { umobi_told("enter", "") } else { umobi_told("text", s) } }
  func deleteBackward() { umobi_told("backspace", "") }
}
