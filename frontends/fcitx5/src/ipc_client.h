// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci fcitx5 addon: Unix domain socket client for kinamoci-server IME protocol.

#pragma once

#include <chrono>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace kinamoci {

enum class Mode {
    Hiragana,
    Direct,
};

enum class IpcError {
    None,
    NotFound,
    TimedOut,
    Other,
};

struct Modifiers {
    bool ctrl = false;
    bool alt = false;
    bool shift = false;
    bool keypad = false;
};

struct Preedit {
    std::string text;
    size_t cursor = 0;
    bool converting = false;
};

struct Candidates {
    std::vector<std::string> items;
    size_t selected = 0;
    size_t clause_start = 0;
    size_t clause_len = 0;
    bool is_input = false;
    size_t prediction_start = 0;
    bool unselected = false;
    bool learned = false;
    std::string reading;
    uint8_t page_size = 9;
    bool show_reading = true;
};

struct Output {
    bool consumed = false;
    std::optional<std::string> committed;
    std::optional<Preedit> preedit;
    std::optional<std::string> notice;
    std::optional<Mode> mode;
    std::optional<Candidates> candidates;
};

class RetryPolicy {
public:
    using Clock = std::chrono::steady_clock;

    bool canTry(Clock::time_point now) const;
    bool gaveUp() const { return gave_up_; }
    void onConnectSuccess();
    void onRequestSuccess();
    void onFailure(IpcError err, Clock::time_point now);
    void onActivate();

private:
    void noteFailure(Clock::time_point now);
    void noteAbsence(Clock::time_point now);

    int failures_ = 0;
    int timeouts_ = 0;
    int absences_ = 0;
    std::optional<Clock::time_point> retry_at_;
    bool gave_up_ = false;
};

size_t utf8CodepointToByteOffset(const std::string &text, size_t codepoints);

std::string resolveImeSocketPath(const char *override_path, const char *xdg_runtime,
                                 const char *tmpdir, unsigned long uid);

std::string defaultImeSocketPath();

bool validatePrivateDir(const std::string &dir, bool *not_found = nullptr);

std::string linuxAppId(const std::string &program);

class IpcClient {
public:
    IpcClient();
    explicit IpcClient(std::string socket_path, int timeout_ms = 200,
                       bool verify_parent_dir = false);
    ~IpcClient();

    IpcClient(const IpcClient &) = delete;
    IpcClient &operator=(const IpcClient &) = delete;

    bool isConnected() const { return fd_ >= 0 && session_id_ != 0; }
    uint64_t sessionId() const { return session_id_; }
    std::optional<Mode> initialMode() const { return initial_mode_; }
    IpcError lastError() const { return last_error_; }

    bool connect(const std::string &app_id);
    void disconnect();

    std::optional<Output> sendKey(const nlohmann::json &key_json, const Modifiers &mods,
                                  bool no_learning = false);
    bool reset();
    std::optional<Output> commit();

private:
    bool writeAll(const uint8_t *data, size_t len);
    bool readExact(uint8_t *data, size_t len);
    std::optional<nlohmann::json> call(const std::string &method, const nlohmann::json &params);
    void closeFd();

    std::string socket_path_;
    int timeout_ms_;
    bool verify_parent_dir_ = false;
    int fd_ = -1;
    uint64_t next_id_ = 1;
    uint64_t session_id_ = 0;
    std::optional<Mode> initial_mode_;
    IpcError last_error_ = IpcError::None;
};

} // namespace kinamoci
