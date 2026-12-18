// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci fcitx5 addon: Unix domain socket client for kinamoci-server IME protocol.

#pragma once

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

struct Modifiers {
    bool ctrl = false;
    bool alt = false;
    bool shift = false;
    bool keypad = false;
};

struct Preedit {
    std::string text;
    size_t cursor = 0;       // Unicode codepoint index
    bool converting = false; // false = input, true = converting
};

struct Candidates {
    std::vector<std::string> items;
    size_t selected = 0;
    size_t clause_start = 0; // Unicode codepoint offset
    size_t clause_len = 0;   // Unicode codepoint length
    bool is_input = false;   // false = conversion, true = input/prediction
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

/// Convert a Unicode codepoint offset in a UTF-8 string to a byte offset.
size_t utf8CodepointToByteOffset(const std::string &text, size_t codepoints);

/// Resolve the default IME Unix domain socket path for the current user.
std::string defaultImeSocketPath();

/// Build Linux app identifier ("app:<basename_lowercase>") from a program name.
std::string linuxAppId(const std::string &program);

/// Client for kinamoci-server's IME Unix domain socket.
class IpcClient {
public:
    explicit IpcClient(std::string socket_path = defaultImeSocketPath(), int timeout_ms = 200);
    ~IpcClient();

    IpcClient(const IpcClient &) = delete;
    IpcClient &operator=(const IpcClient &) = delete;

    bool isConnected() const { return fd_ >= 0 && session_id_ != 0; }
    uint64_t sessionId() const { return session_id_; }
    std::optional<Mode> initialMode() const { return initial_mode_; }

    /// Connect, send Hello + CreateSession. Returns true on success.
    bool connect(const std::string &app_id);

    /// Close the connection cleanly (attempts DeleteSession if connected).
    void disconnect();

    /// Send a key event to the active session.
    std::optional<Output> sendKey(const nlohmann::json &key_json, const Modifiers &mods,
                                  bool no_learning = false);

    /// Reset the active session without committing.
    bool reset();

    /// Commit the current preedit in the active session.
    std::optional<Output> commit();

private:
    bool writeAll(const uint8_t *data, size_t len);
    bool readExact(uint8_t *data, size_t len);
    std::optional<nlohmann::json> call(const std::string &method, const nlohmann::json &params);
    void closeFd();

    std::string socket_path_;
    int timeout_ms_;
    int fd_ = -1;
    uint64_t next_id_ = 1;
    uint64_t session_id_ = 0;
    std::optional<Mode> initial_mode_;
};

} // namespace kinamoci
