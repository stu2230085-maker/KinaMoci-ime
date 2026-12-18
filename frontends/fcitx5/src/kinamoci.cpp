// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci fcitx5 input method engine implementation.

#include "kinamoci.h"

#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <utility>

#include <fcitx-utils/key.h>
#include <fcitx-utils/keysym.h>
#include <fcitx-utils/utf8.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputpanel.h>
#include <fcitx/text.h>

namespace kinamoci {

namespace {

class KinamociCandidateWord final : public fcitx::CandidateWord {
public:
    KinamociCandidateWord(KinamociState *state, std::string text, size_t index)
        : fcitx::CandidateWord(fcitx::Text(std::move(text))), state_(state), index_(index) {}

    void select(fcitx::InputContext * /*inputContext*/) const override {
        if (state_ != nullptr) {
            state_->selectCandidateByIndex(index_);
        }
    }

private:
    KinamociState *state_;
    size_t index_;
};

bool isKeypadSym(fcitx::KeySym sym) {
    return sym >= FcitxKey_KP_Space && sym <= FcitxKey_KP_9;
}

struct TranslatedKey {
    nlohmann::json key_json;
    Modifiers mods;
    bool is_toggle = false;
    bool is_shift_space = false;
};

std::optional<TranslatedKey> translateKey(const fcitx::Key &raw_key) {
    if (raw_key.isModifier()) {
        return std::nullopt;
    }
    const auto states = raw_key.states();
    // Pass Super / Meta shortcuts straight to the desktop/window manager.
    if (states.test(fcitx::KeyState::Super) || states.test(fcitx::KeyState::Meta)) {
        return std::nullopt;
    }

    TranslatedKey out;
    out.mods.ctrl = states.test(fcitx::KeyState::Ctrl);
    out.mods.alt = states.test(fcitx::KeyState::Alt);
    out.mods.shift = states.test(fcitx::KeyState::Shift);

    const fcitx::KeySym sym = raw_key.sym();
    out.mods.keypad = isKeypadSym(sym);

    switch (sym) {
    case FcitxKey_Zenkaku_Hankaku:
    case FcitxKey_Kanji:
    case FcitxKey_Eisu_toggle:
        out.key_json = {{"kind", "toggle_mode"}};
        out.is_toggle = true;
        return out;
    case FcitxKey_space:
    case FcitxKey_KP_Space:
        out.key_json = {{"kind", "space"}};
        out.is_shift_space = out.mods.shift && !out.mods.ctrl && !out.mods.alt;
        return out;
    case FcitxKey_Return:
    case FcitxKey_KP_Enter:
        out.key_json = {{"kind", "enter"}};
        return out;
    case FcitxKey_BackSpace:
        out.key_json = {{"kind", "backspace"}};
        return out;
    case FcitxKey_Delete:
    case FcitxKey_KP_Delete:
        out.key_json = {{"kind", "delete"}};
        return out;
    case FcitxKey_Escape:
        out.key_json = {{"kind", "escape"}};
        return out;
    case FcitxKey_Tab:
    case FcitxKey_KP_Tab:
        out.key_json = {{"kind", "tab"}};
        return out;
    case FcitxKey_ISO_Left_Tab:
        out.key_json = {{"kind", "tab"}};
        out.mods.shift = true;
        return out;
    case FcitxKey_Left:
    case FcitxKey_KP_Left:
        out.key_json = {{"kind", "left"}};
        return out;
    case FcitxKey_Right:
    case FcitxKey_KP_Right:
        out.key_json = {{"kind", "right"}};
        return out;
    case FcitxKey_Up:
    case FcitxKey_KP_Up:
        out.key_json = {{"kind", "up"}};
        return out;
    case FcitxKey_Down:
    case FcitxKey_KP_Down:
        out.key_json = {{"kind", "down"}};
        return out;
    case FcitxKey_Home:
    case FcitxKey_KP_Home:
        out.key_json = {{"kind", "home"}};
        return out;
    case FcitxKey_End:
    case FcitxKey_KP_End:
        out.key_json = {{"kind", "end"}};
        return out;
    case FcitxKey_Page_Up:
    case FcitxKey_KP_Page_Up:
        out.key_json = {{"kind", "page_up"}};
        return out;
    case FcitxKey_Page_Down:
    case FcitxKey_KP_Page_Down:
        out.key_json = {{"kind", "page_down"}};
        return out;
    case FcitxKey_F7:
        out.key_json = {{"kind", "f7"}};
        return out;
    default:
        break;
    }

    const uint32_t unicode = fcitx::Key::keySymToUnicode(sym);
    if (unicode >= 0x20 && unicode != 0x7F) {
        std::string ch = fcitx::utf8::UCS4ToUTF8(unicode);
        if (!ch.empty()) {
            out.key_json = {{"kind", "char"}, {"char", ch}};
            return out;
        }
    }

    out.key_json = {{"kind", "other"}};
    return out;
}

fcitx::Text buildPreeditText(const Preedit &preedit, const std::optional<Candidates> &candidates) {
    fcitx::Text text;
    if (preedit.converting && candidates && candidates->clause_len > 0) {
        const size_t start = utf8CodepointToByteOffset(preedit.text, candidates->clause_start);
        const size_t end =
            utf8CodepointToByteOffset(preedit.text, candidates->clause_start + candidates->clause_len);
        if (start > 0) {
            text.append(preedit.text.substr(0, start), fcitx::TextFormatFlag::Underline);
        }
        if (end > start) {
            text.append(preedit.text.substr(start, end - start),
                        fcitx::TextFormatFlags{fcitx::TextFormatFlag::HighLight,
                                               fcitx::TextFormatFlag::Underline});
        }
        if (end < preedit.text.size()) {
            text.append(preedit.text.substr(end), fcitx::TextFormatFlag::Underline);
        }
    } else {
        text.append(preedit.text, fcitx::TextFormatFlag::Underline);
    }
    const size_t cursor_bytes = utf8CodepointToByteOffset(preedit.text, preedit.cursor);
    text.setCursor(static_cast<int>(cursor_bytes));
    return text;
}

} // namespace

KinamociState::KinamociState(KinamociEngine *engine, fcitx::InputContext *ic)
    : engine_(engine), ic_(ic) {}

bool KinamociState::ensureConnected() {
    if (client_.isConnected()) {
        return true;
    }
    const std::string program = ic_->program();
    const std::string app_id = program.empty() ? std::string() : linuxAppId(program);
    if (!client_.connect(app_id)) {
        return false;
    }
    const Mode server_mode = client_.initialMode().value_or(Mode::Hiragana);
    if (user_toggled_) {
        // Restore the user's chosen mode if the server restarted with a different initial mode.
        if (server_mode != mode_) {
            auto out = client_.sendKey({{"kind", "toggle_mode"}}, Modifiers{});
            if (out && out->mode) {
                mode_ = *out->mode;
            }
        }
    } else {
        mode_ = server_mode;
    }
    return true;
}

void KinamociState::clearUi() {
    has_preedit_ = false;
    converting_ = false;
    current_selected_ = 0;
    auto &panel = ic_->inputPanel();
    panel.reset();
    ic_->updatePreedit();
    ic_->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
}

void KinamociState::applyOutput(const Output &out) {
    if (out.mode) {
        mode_ = *out.mode;
    }

    if (out.committed && !out.committed->empty()) {
        ic_->commitString(*out.committed);
    }

    auto &panel = ic_->inputPanel();
    panel.reset();

    if (out.preedit && !out.preedit->text.empty()) {
        has_preedit_ = true;
        converting_ = out.preedit->converting;
        fcitx::Text text = buildPreeditText(*out.preedit, out.candidates);
        if (ic_->capabilityFlags().test(fcitx::CapabilityFlag::Preedit)) {
            panel.setClientPreedit(text);
        } else {
            panel.setPreedit(text);
        }
    } else {
        has_preedit_ = false;
        converting_ = false;
    }

    if (out.candidates && !out.candidates->items.empty()) {
        const auto &c = *out.candidates;
        current_selected_ = c.selected;
        auto list = std::make_unique<fcitx::CommonCandidateList>();
        const int page_size = std::clamp(static_cast<int>(c.page_size), 1, 9);
        list->setPageSize(page_size);
        list->setLayoutHint(fcitx::CandidateLayoutHint::Vertical);

        for (size_t i = 0; i < c.items.size(); ++i) {
            list->append<KinamociCandidateWord>(this, c.items[i], i);
        }

        if (!c.unselected && c.selected < c.items.size()) {
            list->setGlobalCursorIndex(static_cast<int>(c.selected));
        }

        fcitx::KeyList select_keys;
        if (!c.is_input) {
            for (int i = 0; i < page_size; ++i) {
                select_keys.emplace_back(static_cast<fcitx::KeySym>(FcitxKey_1 + i));
            }
            list->setSelectionKey(select_keys);
        }

        // Auxiliary info below candidate list (reading / notice / learned hint).
        std::string aux;
        if (c.show_reading && !c.reading.empty()) {
            aux = c.reading;
        }
        if (c.learned) {
            if (!aux.empty()) {
                aux += "  ";
            }
            aux += "Ctrl+Delete: 学習を消す";
        }
        if (out.notice) {
            if (!aux.empty()) {
                aux += "  ";
            }
            if (*out.notice == "registered") {
                aux += "ユーザー辞書に登録しました";
            } else if (*out.notice == "cannot_register_reading") {
                aux += "読みがひらがなでないため登録できません";
            } else if (*out.notice == "cannot_register") {
                aux += "登録できませんでした";
            } else if (*out.notice == "engine_not_ready") {
                aux += "辞書を読み込み中...";
            }
        }
        if (!aux.empty()) {
            panel.setAuxDown(fcitx::Text(aux));
        }
        panel.setCandidateList(std::move(list));
    }

    ic_->updatePreedit();
    ic_->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    ic_->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
}

void KinamociState::resetSession() {
    if (client_.isConnected()) {
        client_.reset();
    }
    clearUi();
}

void KinamociState::commitSession() {
    if (client_.isConnected() && has_preedit_) {
        if (auto out = client_.commit()) {
            applyOutput(*out);
            return;
        }
    }
    clearUi();
}

void KinamociState::selectCandidateByIndex(size_t index) {
    if (!ensureConnected()) {
        clearUi();
        return;
    }
    const bool no_learning = ic_->capabilityFlags().test(fcitx::CapabilityFlag::Password);
    // Advance or rewind to the clicked candidate, then commit if in conversion.
    if (converting_) {
        if (index > current_selected_) {
            const size_t steps = index - current_selected_;
            for (size_t i = 0; i < steps; ++i) {
                auto out = client_.sendKey({{"kind", "down"}}, Modifiers{}, no_learning);
                if (!out) {
                    clearUi();
                    return;
                }
                applyOutput(*out);
            }
        } else if (index < current_selected_) {
            const size_t steps = current_selected_ - index;
            for (size_t i = 0; i < steps; ++i) {
                auto out = client_.sendKey({{"kind", "up"}}, Modifiers{}, no_learning);
                if (!out) {
                    clearUi();
                    return;
                }
                applyOutput(*out);
            }
        }
    }
}

void KinamociState::handleKeyEvent(fcitx::KeyEvent &event) {
    if (event.isRelease()) {
        return;
    }

    auto translated = translateKey(event.key());
    if (!translated) {
        return;
    }

    // Fast path in direct mode: avoid IPC round-trips unless toggling mode or Shift+Space.
    if (mode_ == Mode::Direct && !has_preedit_ && !translated->is_toggle &&
        !translated->is_shift_space) {
        return;
    }

    if (!ensureConnected()) {
        // Server is unreachable: drop any stale preedit and pass keys through safely.
        if (has_preedit_) {
            clearUi();
        }
        return;
    }

    if (translated->is_toggle) {
        user_toggled_ = true;
    }

    const bool no_learning = ic_->capabilityFlags().test(fcitx::CapabilityFlag::Password);
    auto out = client_.sendKey(translated->key_json, translated->mods, no_learning);
    if (!out) {
        if (has_preedit_) {
            clearUi();
        }
        return;
    }

    applyOutput(*out);
    if (out->consumed) {
        event.filterAndAccept();
    }
}

KinamociEngine::KinamociEngine(fcitx::Instance *instance)
    : instance_(instance),
      factory_([this](fcitx::InputContext &ic) { return new KinamociState(this, &ic); }) {
    instance_->inputContextManager().registerProperty("kinamociState", &factory_);
}

void KinamociEngine::activate(const fcitx::InputMethodEntry & /*entry*/,
                              fcitx::InputContextEvent &event) {
    auto *ic = event.inputContext();
    auto *state = ic->propertyFor(&factory_);
    (void)state->ensureConnected();
    ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
}

void KinamociEngine::deactivate(const fcitx::InputMethodEntry & /*entry*/,
                                fcitx::InputContextEvent &event) {
    auto *ic = event.inputContext();
    auto *state = ic->propertyFor(&factory_);
    state->commitSession();
}

void KinamociEngine::keyEvent(const fcitx::InputMethodEntry & /*entry*/,
                              fcitx::KeyEvent &keyEvent) {
    auto *ic = keyEvent.inputContext();
    auto *state = ic->propertyFor(&factory_);
    state->handleKeyEvent(keyEvent);
}

void KinamociEngine::reset(const fcitx::InputMethodEntry & /*entry*/,
                           fcitx::InputContextEvent &event) {
    auto *ic = event.inputContext();
    auto *state = ic->propertyFor(&factory_);
    state->resetSession();
}

std::string KinamociEngine::subMode(const fcitx::InputMethodEntry & /*entry*/,
                                    fcitx::InputContext &inputContext) {
    auto *state = inputContext.propertyFor(&factory_);
    return state->mode() == Mode::Hiragana ? "ひらがな" : "直接入力";
}

std::string KinamociEngine::subModeLabelImpl(const fcitx::InputMethodEntry & /*entry*/,
                                             fcitx::InputContext &inputContext) {
    auto *state = inputContext.propertyFor(&factory_);
    return state->mode() == Mode::Hiragana ? "あ" : "A";
}

} // namespace kinamoci

FCITX_ADDON_FACTORY(kinamoci::KinamociEngineFactory);
