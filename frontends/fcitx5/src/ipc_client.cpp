// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci fcitx5 addon: Unix domain socket client for kinamoci-server IME protocol.

#include "ipc_client.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cerrno>
#include <cstdlib>
#include <cstring>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/un.h>
#include <unistd.h>

namespace kinamoci {

namespace {

constexpr uint32_t kMaxFrameBytes = 1024 * 1024;
constexpr uint32_t kProtocolVersion = 1;
constexpr int kQuickRetries = 3;
constexpr std::array<std::chrono::seconds, 3> kRetryDelays = {
    std::chrono::seconds(5),
    std::chrono::seconds(30),
    std::chrono::seconds(60),
};

std::string joinPath(std::string base, const std::string &suffix) {
    while (base.size() > 1 && base.back() == '/') {
        base.pop_back();
    }
    if (base == "/") {
        return "/" + suffix;
    }
    return base + "/" + suffix;
}

bool hasNonEmptyEnv(const char *name) {
    const char *v = std::getenv(name);
    return v != nullptr && v[0] != '\0';
}

bool isTimeoutErrno(int err) {
    return err == EAGAIN || err == EWOULDBLOCK || err == ETIMEDOUT;
}

std::optional<Mode> parseMode(const nlohmann::json &v) {
    if (!v.is_string()) {
        return std::nullopt;
    }
    const auto s = v.get<std::string>();
    if (s == "hiragana") {
        return Mode::Hiragana;
    }
    if (s == "direct") {
        return Mode::Direct;
    }
    return std::nullopt;
}

Output parseOutput(const nlohmann::json &result) {
    Output out;
    out.consumed = result.value("consumed", false);
    if (result.contains("committed") && result["committed"].is_string()) {
        out.committed = result["committed"].get<std::string>();
    }
    if (result.contains("preedit") && result["preedit"].is_object()) {
        const auto &p = result["preedit"];
        Preedit preedit;
        preedit.text = p.value("text", std::string());
        preedit.cursor = p.value("cursor", static_cast<size_t>(0));
        preedit.converting = (p.value("state", std::string("input")) == "converting");
        out.preedit = std::move(preedit);
    }
    if (result.contains("notice") && result["notice"].is_string()) {
        out.notice = result["notice"].get<std::string>();
    }
    if (result.contains("mode")) {
        out.mode = parseMode(result["mode"]);
    }
    if (result.contains("candidates") && result["candidates"].is_object()) {
        const auto &c = result["candidates"];
        Candidates cand;
        if (c.contains("items") && c["items"].is_array()) {
            for (const auto &item : c["items"]) {
                if (item.is_string()) {
                    cand.items.push_back(item.get<std::string>());
                }
            }
        }
        cand.selected = c.value("selected", static_cast<size_t>(0));
        cand.clause_start = c.value("clause_start", static_cast<size_t>(0));
        cand.clause_len = c.value("clause_len", static_cast<size_t>(0));
        cand.is_input = (c.value("kind", std::string("conversion")) == "input");
        cand.prediction_start = c.value("prediction_start", static_cast<size_t>(0));
        cand.unselected = c.value("unselected", false);
        cand.learned = c.value("learned", false);
        cand.reading = c.value("reading", std::string());
        if (c.contains("look") && c["look"].is_object()) {
            const auto &look = c["look"];
            int ps = look.value("page_size", 9);
            if (ps >= 1 && ps <= 9) {
                cand.page_size = static_cast<uint8_t>(ps);
            }
            cand.show_reading = look.value("show_reading", true);
        }
        out.candidates = std::move(cand);
    }
    return out;
}

} // namespace

bool RetryPolicy::canTry(Clock::time_point now) const {
    if (gave_up_) {
        return false;
    }
    if (retry_at_ && now < *retry_at_) {
        return false;
    }
    return true;
}

void RetryPolicy::onConnectSuccess() {
    failures_ = 0;
    absences_ = 0;
    retry_at_.reset();
    gave_up_ = false;
}

void RetryPolicy::onRequestSuccess() {
    failures_ = 0;
    timeouts_ = 0;
    absences_ = 0;
    retry_at_.reset();
    gave_up_ = false;
}

void RetryPolicy::onFailure(IpcError err, Clock::time_point now) {
    if (err == IpcError::NotFound) {
        noteAbsence(now);
    } else if (err == IpcError::TimedOut && timeouts_ < kQuickRetries) {
        ++timeouts_;
        retry_at_.reset();
    } else {
        noteFailure(now);
    }
}

void RetryPolicy::onActivate() {
    failures_ = 0;
    timeouts_ = 0;
    absences_ = 0;
    retry_at_.reset();
    gave_up_ = false;
}

void RetryPolicy::noteFailure(Clock::time_point now) {
    ++failures_;
    const size_t idx = static_cast<size_t>(failures_ - 1);
    if (idx < kRetryDelays.size()) {
        retry_at_ = now + kRetryDelays[idx];
    } else {
        gave_up_ = true;
        retry_at_.reset();
    }
}

void RetryPolicy::noteAbsence(Clock::time_point now) {
    const size_t idx = std::min(static_cast<size_t>(absences_), kRetryDelays.size() - 1);
    ++absences_;
    retry_at_ = now + kRetryDelays[idx];
}

size_t utf8CodepointToByteOffset(const std::string &text, size_t codepoints) {
    size_t i = 0;
    size_t cp = 0;
    const size_t n = text.size();
    while (i < n && cp < codepoints) {
        unsigned char c = static_cast<unsigned char>(text[i]);
        if ((c & 0x80) == 0) {
            i += 1;
        } else if ((c & 0xE0) == 0xC0) {
            i += 2;
        } else if ((c & 0xF0) == 0xE0) {
            i += 3;
        } else if ((c & 0xF8) == 0xF0) {
            i += 4;
        } else {
            i += 1;
        }
        ++cp;
    }
    return std::min(i, n);
}

std::string resolveImeSocketPath(const char *override_path, const char *xdg_runtime,
                                 const char *tmpdir, unsigned long uid) {
    if (override_path != nullptr && override_path[0] != '\0') {
        return std::string(override_path);
    }
    if (xdg_runtime != nullptr && xdg_runtime[0] == '/') {
        return joinPath(xdg_runtime, "kinamoci/ime.sock");
    }
    const char *base = (tmpdir != nullptr && tmpdir[0] != '\0') ? tmpdir : "/tmp";
    return joinPath(base, "kinamoci-" + std::to_string(uid) + "/ime.sock");
}

std::string defaultImeSocketPath() {
    return resolveImeSocketPath(std::getenv("KINAMOCI_IME_SOCKET"), std::getenv("XDG_RUNTIME_DIR"),
                                std::getenv("TMPDIR"), static_cast<unsigned long>(::geteuid()));
}

bool validatePrivateDir(const std::string &dir, bool *not_found) {
    if (not_found != nullptr) {
        *not_found = false;
    }
    struct stat st {};
    if (::lstat(dir.c_str(), &st) != 0) {
        if (not_found != nullptr && errno == ENOENT) {
            *not_found = true;
        }
        return false;
    }
    if (S_ISLNK(st.st_mode) || !S_ISDIR(st.st_mode)) {
        return false;
    }
    if (st.st_uid != ::geteuid()) {
        return false;
    }
    if ((st.st_mode & 07777) != 0700) {
        return false;
    }
    return true;
}

std::string linuxAppId(const std::string &program) {
    auto pos = program.find_last_of('/');
    std::string base = (pos == std::string::npos) ? program : program.substr(pos + 1);
    std::transform(base.begin(), base.end(), base.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return "app:" + base;
}

IpcClient::IpcClient()
    : socket_path_(defaultImeSocketPath()),
      timeout_ms_(200),
      verify_parent_dir_(!hasNonEmptyEnv("KINAMOCI_IME_SOCKET")) {}

IpcClient::IpcClient(std::string socket_path, int timeout_ms, bool verify_parent_dir)
    : socket_path_(std::move(socket_path)),
      timeout_ms_(timeout_ms),
      verify_parent_dir_(verify_parent_dir) {}

IpcClient::~IpcClient() { disconnect(); }

void IpcClient::closeFd() {
    if (fd_ >= 0) {
        ::close(fd_);
        fd_ = -1;
    }
    session_id_ = 0;
    initial_mode_.reset();
    next_id_ = 1;
}

bool IpcClient::connect(const std::string &app_id) {
    closeFd();
    last_error_ = IpcError::None;

    if (verify_parent_dir_) {
        const auto slash = socket_path_.find_last_of('/');
        if (slash != std::string::npos && slash > 0) {
            bool not_found = false;
            if (!validatePrivateDir(socket_path_.substr(0, slash), &not_found)) {
                last_error_ = not_found ? IpcError::NotFound : IpcError::Other;
                return false;
            }
        }
    }

    struct sockaddr_un addr {};
    if (socket_path_.size() >= sizeof(addr.sun_path)) {
        last_error_ = IpcError::Other;
        return false;
    }
    int fd = ::socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (fd < 0) {
        last_error_ = IpcError::Other;
        return false;
    }

    struct timeval tv {};
    tv.tv_sec = timeout_ms_ / 1000;
    tv.tv_usec = (timeout_ms_ % 1000) * 1000;
    ::setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
    ::setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof(tv));

    addr.sun_family = AF_UNIX;
    std::memcpy(addr.sun_path, socket_path_.c_str(), socket_path_.size() + 1);
    if (::connect(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0) {
        const int err = errno;
        ::close(fd);
        if (err == ENOENT || err == ECONNREFUSED) {
            last_error_ = IpcError::NotFound;
        } else if (isTimeoutErrno(err)) {
            last_error_ = IpcError::TimedOut;
        } else {
            last_error_ = IpcError::Other;
        }
        return false;
    }
    fd_ = fd;

    nlohmann::json hello_params = {
        {"protocol", kProtocolVersion},
        {"client", "kinamoci-fcitx5"},
        {"client_version", KINAMOCI_VERSION},
    };
    if (!app_id.empty()) {
        hello_params["app"] = app_id;
    }
    auto hello = call("Hello", hello_params);
    if (!hello) {
        closeFd();
        return false;
    }

    auto created = call("CreateSession", nlohmann::json::object());
    if (!created || !created->contains("session") || !(*created)["session"].is_number_unsigned()) {
        if (last_error_ == IpcError::None) {
            last_error_ = IpcError::Other;
        }
        closeFd();
        return false;
    }
    session_id_ = (*created)["session"].get<uint64_t>();
    if (created->contains("mode")) {
        initial_mode_ = parseMode((*created)["mode"]);
    }
    last_error_ = IpcError::None;
    return true;
}

void IpcClient::disconnect() {
    if (fd_ >= 0 && session_id_ != 0) {
        (void)call("DeleteSession", {{"session", session_id_}});
    }
    closeFd();
}

std::optional<Output> IpcClient::sendKey(const nlohmann::json &key_json, const Modifiers &mods,
                                         bool no_learning) {
    if (!isConnected()) {
        last_error_ = IpcError::Other;
        return std::nullopt;
    }
    nlohmann::json params = {
        {"session", session_id_},
        {"key", key_json},
        {"modifiers",
         {
             {"ctrl", mods.ctrl},
             {"alt", mods.alt},
             {"shift", mods.shift},
             {"keypad", mods.keypad},
         }},
        {"no_learning", no_learning},
    };
    auto res = call("SendKey", params);
    if (!res) {
        return std::nullopt;
    }
    return parseOutput(*res);
}

bool IpcClient::reset() {
    if (!isConnected()) {
        last_error_ = IpcError::Other;
        return false;
    }
    return call("Reset", {{"session", session_id_}}).has_value();
}

std::optional<Output> IpcClient::commit() {
    if (!isConnected()) {
        last_error_ = IpcError::Other;
        return std::nullopt;
    }
    auto res = call("Commit", {{"session", session_id_}});
    if (!res) {
        return std::nullopt;
    }
    return parseOutput(*res);
}

bool IpcClient::writeAll(const uint8_t *data, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = ::send(fd_, data + sent, len - sent, MSG_NOSIGNAL);
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            last_error_ = isTimeoutErrno(errno) ? IpcError::TimedOut : IpcError::Other;
            return false;
        }
        if (n == 0) {
            last_error_ = IpcError::Other;
            return false;
        }
        sent += static_cast<size_t>(n);
    }
    return true;
}

bool IpcClient::readExact(uint8_t *data, size_t len) {
    size_t got = 0;
    while (got < len) {
        ssize_t n = ::recv(fd_, data + got, len - got, 0);
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            last_error_ = isTimeoutErrno(errno) ? IpcError::TimedOut : IpcError::Other;
            return false;
        }
        if (n == 0) {
            last_error_ = IpcError::Other;
            return false;
        }
        got += static_cast<size_t>(n);
    }
    return true;
}

std::optional<nlohmann::json> IpcClient::call(const std::string &method,
                                              const nlohmann::json &params) {
    last_error_ = IpcError::None;
    if (fd_ < 0) {
        last_error_ = IpcError::Other;
        return std::nullopt;
    }
    uint64_t id = next_id_++;
    nlohmann::json req = {
        {"id", id},
        {"method", method},
        {"params", params},
    };
    std::string body = req.dump();
    if (body.size() > kMaxFrameBytes) {
        last_error_ = IpcError::Other;
        return std::nullopt;
    }
    uint32_t len = static_cast<uint32_t>(body.size());
    uint8_t header[4] = {
        static_cast<uint8_t>(len & 0xFF),
        static_cast<uint8_t>((len >> 8) & 0xFF),
        static_cast<uint8_t>((len >> 16) & 0xFF),
        static_cast<uint8_t>((len >> 24) & 0xFF),
    };
    if (!writeAll(header, sizeof(header)) ||
        !writeAll(reinterpret_cast<const uint8_t *>(body.data()), body.size())) {
        closeFd();
        return std::nullopt;
    }

    uint8_t resp_header[4] = {};
    if (!readExact(resp_header, sizeof(resp_header))) {
        closeFd();
        return std::nullopt;
    }
    uint32_t resp_len = static_cast<uint32_t>(resp_header[0]) |
                        (static_cast<uint32_t>(resp_header[1]) << 8) |
                        (static_cast<uint32_t>(resp_header[2]) << 16) |
                        (static_cast<uint32_t>(resp_header[3]) << 24);
    if (resp_len == 0 || resp_len > kMaxFrameBytes) {
        last_error_ = IpcError::Other;
        closeFd();
        return std::nullopt;
    }
    std::string resp_body(resp_len, '\0');
    if (!readExact(reinterpret_cast<uint8_t *>(resp_body.data()), resp_len)) {
        closeFd();
        return std::nullopt;
    }

    auto parsed = nlohmann::json::parse(resp_body, nullptr, false);
    if (parsed.is_discarded() || !parsed.is_object()) {
        last_error_ = IpcError::Other;
        closeFd();
        return std::nullopt;
    }
    if (parsed.contains("error") && !parsed["error"].is_null()) {
        last_error_ = IpcError::Other;
        closeFd();
        return std::nullopt;
    }
    if (parsed.value("id", static_cast<uint64_t>(0)) != id || !parsed.contains("result")) {
        last_error_ = IpcError::Other;
        closeFd();
        return std::nullopt;
    }
    return parsed["result"];
}

} // namespace kinamoci
