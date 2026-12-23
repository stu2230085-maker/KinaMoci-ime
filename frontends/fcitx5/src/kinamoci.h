// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci fcitx5 input method engine header.

#pragma once

#include <fcitx/addonfactory.h>
#include <fcitx/addonmanager.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextproperty.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/instance.h>

#include "ipc_client.h"

namespace kinamoci {

class KinamociEngine;

class KinamociState : public fcitx::InputContextProperty {
public:
    KinamociState(KinamociEngine *engine, fcitx::InputContext *ic);

    void onActivate();
    bool ensureConnected();
    void applyOutput(const Output &out);
    void clearUi();
    void resetSession();
    void commitSession();
    void selectCandidateByIndex(size_t index);

    Mode mode() const { return mode_; }
    bool hasPreedit() const { return has_preedit_; }
    bool isConverting() const { return converting_; }
    void handleKeyEvent(fcitx::KeyEvent &event);

private:
    bool isNoLearning() const;
    void commitShownPreedit();
    bool sendKeyAndApply(const nlohmann::json &key_json, const Modifiers &mods, bool no_learning);

    KinamociEngine *engine_;
    fcitx::InputContext *ic_;
    IpcClient client_;
    RetryPolicy retry_;
    Mode mode_ = Mode::Hiragana;
    bool user_toggled_ = false;
    bool has_preedit_ = false;
    bool converting_ = false;
    bool has_notice_ = false;
    std::string shown_preedit_;
    size_t current_selected_ = 0;
    bool candidates_is_input_ = false;
    bool candidates_unselected_ = false;
    size_t candidates_prediction_start_ = 0;
    size_t candidates_count_ = 0;
};

class KinamociEngine final : public fcitx::InputMethodEngineV2 {
public:
    explicit KinamociEngine(fcitx::Instance *instance);

    void activate(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override;
    void deactivate(const fcitx::InputMethodEntry &entry,
                    fcitx::InputContextEvent &event) override;
    void keyEvent(const fcitx::InputMethodEntry &entry, fcitx::KeyEvent &keyEvent) override;
    void reset(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override;

    std::string subMode(const fcitx::InputMethodEntry &entry,
                        fcitx::InputContext &inputContext) override;
    std::string subModeLabelImpl(const fcitx::InputMethodEntry &entry,
                                 fcitx::InputContext &inputContext) override;

    fcitx::Instance *instance() const { return instance_; }

private:
    fcitx::Instance *instance_;
    fcitx::FactoryFor<KinamociState> factory_;
};

class KinamociEngineFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new KinamociEngine(manager->instance());
    }
};

} // namespace kinamoci
