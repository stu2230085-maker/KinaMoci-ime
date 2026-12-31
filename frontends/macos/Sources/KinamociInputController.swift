// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci macOS InputMethodKit controller.

import AppKit
import Carbon
import InputMethodKit

private struct TranslatedKey {
    var keyJson: [String: Any]
    var modifiers: KinamociModifiers
    var isToggle: Bool = false
    var isShiftSpace: Bool = false
}

@objc(KinamociInputController)
final class KinamociInputController: IMKInputController {
    private let ipc = KinamociIpcClient()
    private var mode: KinamociMode = .hiragana
    private var userToggled: Bool = false
    private var hasPreedit: Bool = false
    private var converting: Bool = false
    private var currentSelected: Int = 0
    private var currentAppId: String?

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask.keyDown.rawValue)
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        if let client = sender as? IMKTextInput, let bundleId = client.bundleIdentifier(), !bundleId.isEmpty {
            let nextApp = "bundle:\(bundleId.lowercased())"
            if nextApp != currentAppId {
                currentAppId = nextApp
                ipc.disconnect()
            }
        }
        _ = ensureConnected()
        CandidatePanelController.shared.onSelectCandidate = { [weak self] index in
            self?.selectCandidate(at: index)
        }
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        CandidatePanelController.shared.hide()
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        let client = (sender as? IMKTextInput) ?? self.client()
        if ipc.isConnected && hasPreedit {
            if let out = ipc.commit() {
                applyOutput(out, to: client)
                return
            }
        }
        clearUi(client: client)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown else {
            return false
        }
        let client = (sender as? IMKTextInput) ?? self.client()

        // Pass Command shortcuts (⌘C, ⌘V, ⌘Q, etc.) straight through to the app.
        let flags = event.modifierFlags
        if flags.contains(.command) {
            return false
        }

        // Handle JIS Kana (104) and Eisu (102) keys natively.
        if event.keyCode == 104 { // JIS Kana -> Hiragana mode
            return switchMode(to: .hiragana, client: client)
        }
        if event.keyCode == 102 { // JIS Eisu -> Direct mode
            return switchMode(to: .direct, client: client)
        }

        guard let translated = translateKey(event) else {
            return false
        }

        // Fast path in direct mode: avoid IPC round-trips unless toggling mode or Shift+Space.
        if mode == .direct && !hasPreedit && !translated.isToggle && !translated.isShiftSpace {
            return false
        }

        if !ensureConnected() {
            if hasPreedit {
                clearUi(client: client)
            }
            return false
        }

        if translated.isToggle {
            userToggled = true
        }

        let noLearning = IsSecureEventInputEnabled()
        guard let out = ipc.sendKey(translated.keyJson, modifiers: translated.modifiers, noLearning: noLearning) else {
            if hasPreedit {
                clearUi(client: client)
            }
            return false
        }

        applyOutput(out, to: client)
        return out.consumed
    }

    override func menu() -> NSMenu! {
        let menu = NSMenu(title: "KinaMoci")

        let hiraganaItem = NSMenuItem(
            title: "ひらがな入力",
            action: #selector(menuSwitchHiragana(_:)),
            keyEquivalent: ""
        )
        hiraganaItem.target = self
        hiraganaItem.state = (mode == .hiragana) ? .on : .off
        menu.addItem(hiraganaItem)

        let directItem = NSMenuItem(
            title: "直接入力 (英数)",
            action: #selector(menuSwitchDirect(_:)),
            keyEquivalent: ""
        )
        directItem.target = self
        directItem.state = (mode == .direct) ? .on : .off
        menu.addItem(directItem)

        menu.addItem(.separator())

        let openConfigItem = NSMenuItem(
            title: "設定フォルダを開く",
            action: #selector(menuOpenConfigDir(_:)),
            keyEquivalent: ""
        )
        openConfigItem.target = self
        menu.addItem(openConfigItem)

        let restartItem = NSMenuItem(
            title: "変換サーバーを再起動",
            action: #selector(menuRestartServer(_:)),
            keyEquivalent: ""
        )
        restartItem.target = self
        menu.addItem(restartItem)

        menu.addItem(.separator())

        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.5.2"
        let aboutItem = NSMenuItem(title: "KinaMoci-IME v\(version)", action: nil, keyEquivalent: "")
        aboutItem.isEnabled = false
        menu.addItem(aboutItem)

        return menu
    }

    @objc private func menuSwitchHiragana(_ sender: Any?) {
        _ = switchMode(to: .hiragana, client: self.client())
    }

    @objc private func menuSwitchDirect(_ sender: Any?) {
        _ = switchMode(to: .direct, client: self.client())
    }

    @objc private func menuOpenConfigDir(_ sender: Any?) {
        let supportDir = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/KinaMoci")
        try? FileManager.default.createDirectory(at: supportDir, withIntermediateDirectories: true)
        NSWorkspace.shared.open(supportDir)
    }

    @objc private func menuRestartServer(_ sender: Any?) {
        clearUi(client: self.client())
        ipc.disconnect()
        ServerLauncher.shared.restartServer()
        _ = ensureConnected()
    }

    private func switchMode(to target: KinamociMode, client: IMKTextInput?) -> Bool {
        if !ensureConnected() {
            mode = target
            userToggled = true
            return true
        }
        userToggled = true
        if target == .direct && hasPreedit {
            if let out = ipc.commit() {
                applyOutput(out, to: client)
            }
        }
        if mode != target {
            if let out = ipc.sendKey(["kind": "toggle_mode"], modifiers: KinamociModifiers()) {
                applyOutput(out, to: client)
            } else {
                mode = target
            }
        }
        return true
    }

    private func ensureConnected() -> Bool {
        if ipc.isConnected {
            return true
        }
        if !ipc.connect(appId: currentAppId) {
            ServerLauncher.shared.ensureServerStarted(waitForSocket: true)
            if !ipc.connect(appId: currentAppId) {
                return false
            }
        }
        let serverMode = ipc.initialMode ?? .hiragana
        if userToggled {
            if serverMode != mode {
                if let out = ipc.sendKey(["kind": "toggle_mode"], modifiers: KinamociModifiers()),
                   let newMode = out.mode
                {
                    mode = newMode
                }
            }
        } else {
            mode = serverMode
        }
        return true
    }

    private func clearUi(client: IMKTextInput?) {
        hasPreedit = false
        converting = false
        currentSelected = 0
        client?.setMarkedText(
            NSAttributedString(string: ""),
            selectionRange: NSRange(location: 0, length: 0),
            replacementRange: NSRange(location: NSNotFound, length: 0)
        )
        CandidatePanelController.shared.hide()
    }

    private func applyOutput(_ out: KinamociOutput, to client: IMKTextInput?) {
        if let newMode = out.mode {
            mode = newMode
        }

        if let committed = out.committed, !committed.isEmpty {
            client?.insertText(committed, replacementRange: NSRange(location: NSNotFound, length: 0))
        }

        if let preedit = out.preedit, !preedit.text.isEmpty {
            hasPreedit = true
            converting = preedit.converting
            let attrStr = buildMarkedText(preedit: preedit, candidates: out.candidates)
            let cursorUtf16 = codepointOffsetToUTF16(preedit.text, codepoints: preedit.cursor)
            client?.setMarkedText(
                attrStr,
                selectionRange: NSRange(location: cursorUtf16, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: 0)
            )
        } else {
            if hasPreedit {
                client?.setMarkedText(
                    NSAttributedString(string: ""),
                    selectionRange: NSRange(location: 0, length: 0),
                    replacementRange: NSRange(location: NSNotFound, length: 0)
                )
            }
            hasPreedit = false
            converting = false
        }

        if let candidates = out.candidates, !candidates.items.isEmpty {
            currentSelected = candidates.selected
            let caretRect = queryCaretRect(client: client, preedit: out.preedit, candidates: candidates)
            CandidatePanelController.shared.show(candidates: candidates, notice: out.notice, caretRect: caretRect)
        } else {
            CandidatePanelController.shared.hide()
        }
    }

    private func buildMarkedText(preedit: KinamociPreedit, candidates: KinamociCandidates?) -> NSAttributedString {
        let fullRange = NSRange(location: 0, length: (preedit.text as NSString).length)
        let attr = NSMutableAttributedString(string: preedit.text)
        attr.addAttribute(.underlineStyle, value: NSUnderlineStyle.single.rawValue, range: fullRange)

        if preedit.converting, let c = candidates, c.clauseLen > 0 {
            let start = codepointOffsetToUTF16(preedit.text, codepoints: c.clauseStart)
            let end = codepointOffsetToUTF16(preedit.text, codepoints: c.clauseStart + c.clauseLen)
            if end > start && end <= fullRange.length {
                let clauseRange = NSRange(location: start, length: end - start)
                attr.addAttribute(.underlineStyle, value: NSUnderlineStyle.thick.rawValue, range: clauseRange)
            }
        }
        return attr
    }

    private func queryCaretRect(
        client: IMKTextInput?,
        preedit: KinamociPreedit?,
        candidates: KinamociCandidates
    ) -> NSRect {
        var rect = NSRect.zero
        if let client = client {
            var charIdx = 0
            if let p = preedit, !p.text.isEmpty {
                charIdx = codepointOffsetToUTF16(p.text, codepoints: candidates.clauseStart)
            }
            _ = client.attributes(forCharacterIndex: charIdx, lineHeightRectangle: &rect)
            if rect.width == 0 && rect.height == 0 {
                _ = client.attributes(forCharacterIndex: 0, lineHeightRectangle: &rect)
            }
        }
        if rect.origin == .zero && rect.size == .zero {
            let mouse = NSEvent.mouseLocation
            return NSRect(x: mouse.x, y: mouse.y, width: 1, height: 18)
        }
        return rect
    }

    private func selectCandidate(at index: Int) {
        guard ensureConnected(), converting else { return }
        let noLearning = IsSecureEventInputEnabled()
        let client = self.client()
        if index > currentSelected {
            for _ in 0..<(index - currentSelected) {
                guard let out = ipc.sendKey(["kind": "down"], modifiers: KinamociModifiers(), noLearning: noLearning) else {
                    clearUi(client: client)
                    return
                }
                applyOutput(out, to: client)
            }
        } else if index < currentSelected {
            for _ in 0..<(currentSelected - index) {
                guard let out = ipc.sendKey(["kind": "up"], modifiers: KinamociModifiers(), noLearning: noLearning) else {
                    clearUi(client: client)
                    return
                }
                applyOutput(out, to: client)
            }
        }
    }

    private func translateKey(_ event: NSEvent) -> TranslatedKey? {
        let flags = event.modifierFlags
        let mods = KinamociModifiers(
            ctrl: flags.contains(.control),
            alt: flags.contains(.option),
            shift: flags.contains(.shift),
            keypad: flags.contains(.numericPad)
        )

        // When Control or Option is held and we have no preedit, pass through standard macOS shortcuts
        // (except Ctrl+F7 / Ctrl+Delete when composing, or Shift+Space).
        if !hasPreedit && (mods.ctrl || mods.alt) {
            return nil
        }

        switch event.keyCode {
        case 49: // Space
            return TranslatedKey(
                keyJson: ["kind": "space"],
                modifiers: mods,
                isToggle: false,
                isShiftSpace: mods.shift && !mods.ctrl && !mods.alt
            )
        case 36, 76: // Return, Keypad Enter
            return TranslatedKey(keyJson: ["kind": "enter"], modifiers: mods)
        case 51: // Backspace (Delete)
            return TranslatedKey(keyJson: ["kind": "backspace"], modifiers: mods)
        case 117: // Forward Delete
            return TranslatedKey(keyJson: ["kind": "delete"], modifiers: mods)
        case 53: // Escape
            return TranslatedKey(keyJson: ["kind": "escape"], modifiers: mods)
        case 48: // Tab
            return TranslatedKey(keyJson: ["kind": "tab"], modifiers: mods)
        case 123: // Left
            return TranslatedKey(keyJson: ["kind": "left"], modifiers: mods)
        case 124: // Right
            return TranslatedKey(keyJson: ["kind": "right"], modifiers: mods)
        case 126: // Up
            return TranslatedKey(keyJson: ["kind": "up"], modifiers: mods)
        case 125: // Down
            return TranslatedKey(keyJson: ["kind": "down"], modifiers: mods)
        case 115: // Home
            return TranslatedKey(keyJson: ["kind": "home"], modifiers: mods)
        case 119: // End
            return TranslatedKey(keyJson: ["kind": "end"], modifiers: mods)
        case 116: // Page Up
            return TranslatedKey(keyJson: ["kind": "page_up"], modifiers: mods)
        case 121: // Page Down
            return TranslatedKey(keyJson: ["kind": "page_down"], modifiers: mods)
        case 98: // F7
            return TranslatedKey(keyJson: ["kind": "f7"], modifiers: mods)
        default:
            break
        }

        // Printable characters (use charactersIgnoringModifiers when Ctrl is held so Ctrl+letter doesn't produce control codes).
        let chars = mods.ctrl ? event.charactersIgnoringModifiers : event.characters
        if let chars = chars, chars.unicodeScalars.count == 1, let scalar = chars.unicodeScalars.first {
            if scalar.value >= 0x20 && scalar.value != 0x7F {
                // Ignore private-use function key scalars (0xF700..0xF8FF)
                if scalar.value < 0xF700 || scalar.value > 0xF8FF {
                    return TranslatedKey(
                        keyJson: ["kind": "char", "char": String(scalar)],
                        modifiers: mods
                    )
                }
            }
        }

        if hasPreedit {
            return TranslatedKey(keyJson: ["kind": "other"], modifiers: mods)
        }
        return nil
    }
}
