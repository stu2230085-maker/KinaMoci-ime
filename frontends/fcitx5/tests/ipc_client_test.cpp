// SPDX-License-Identifier: MIT OR Apache-2.0
// Unit and integration tests for the fcitx5 C++ IPC client.

#include "ipc_client.h"

#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <iostream>
#include <string>
#include <sys/stat.h>
#include <unistd.h>

namespace fs = std::filesystem;

namespace {

void check(bool cond, const char *expr, int line) {
    if (!cond) {
        std::cerr << "FAIL at line " << line << ": " << expr << "\n";
        std::exit(1);
    }
}

#define CHECK(expr) check((expr), #expr, __LINE__)

} // namespace

int main() {
    {
        std::string s = "今日はa";
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 0) == 0);
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 1) == 3);
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 2) == 6);
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 3) == 9);
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 4) == 10);
        CHECK(kinamoci::utf8CodepointToByteOffset(s, 99) == 10);
    }

    {
        CHECK(kinamoci::linuxAppId("/usr/bin/Alacritty") == "app:alacritty");
        CHECK(kinamoci::linuxAppId("org.gnome.Terminal") == "app:org.gnome.terminal");
        CHECK(kinamoci::linuxAppId("code") == "app:code");
    }

    {
        CHECK(kinamoci::resolveImeSocketPath("/custom/ime.sock", "/run/user/1000", "/var/tmp",
                                             1000) == "/custom/ime.sock");
        CHECK(kinamoci::resolveImeSocketPath(nullptr, "/run/user/1000/", "/var/tmp", 1000) ==
              "/run/user/1000/kinamoci/ime.sock");
        CHECK(kinamoci::resolveImeSocketPath("", "", "/var/tmp/", 1000) ==
              "/var/tmp/kinamoci-1000/ime.sock");
        CHECK(kinamoci::resolveImeSocketPath(nullptr, "relative/dir", "/var/tmp", 1000) ==
              "/var/tmp/kinamoci-1000/ime.sock");
        CHECK(kinamoci::resolveImeSocketPath(nullptr, nullptr, nullptr, 1000) ==
              "/tmp/kinamoci-1000/ime.sock");
    }

    {
        const fs::path root =
            fs::temp_directory_path() / ("kinamoci-fcitx5-test-" + std::to_string(::getpid()));
        fs::remove_all(root);
        fs::create_directories(root);

        const fs::path ok_dir = root / "ok";
        CHECK(::mkdir(ok_dir.c_str(), 0700) == 0);
        CHECK(::chmod(ok_dir.c_str(), 0700) == 0);
        CHECK(kinamoci::validatePrivateDir(ok_dir.string()));

        const fs::path loose_dir = root / "loose";
        CHECK(::mkdir(loose_dir.c_str(), 0755) == 0);
        CHECK(::chmod(loose_dir.c_str(), 0755) == 0);
        bool not_found = true;
        CHECK(!kinamoci::validatePrivateDir(loose_dir.string(), &not_found));
        CHECK(!not_found);

        const fs::path sticky_dir = root / "sticky";
        CHECK(::mkdir(sticky_dir.c_str(), 0700) == 0);
        CHECK(::chmod(sticky_dir.c_str(), 01700) == 0);
        CHECK(!kinamoci::validatePrivateDir(sticky_dir.string(), &not_found));
        CHECK(!not_found);

        const fs::path link_dir = root / "link";
        fs::create_directory_symlink(ok_dir, link_dir);
        CHECK(!kinamoci::validatePrivateDir(link_dir.string(), &not_found));
        CHECK(!not_found);

        const fs::path missing_dir = root / "missing";
        CHECK(!kinamoci::validatePrivateDir(missing_dir.string(), &not_found));
        CHECK(not_found);

        kinamoci::IpcClient strict_client((loose_dir / "ime.sock").string(), 100, true);
        CHECK(!strict_client.connect("app:test"));
        CHECK(strict_client.lastError() == kinamoci::IpcError::Other);

        fs::remove_all(root);
    }

    {
        kinamoci::RetryPolicy retry;
        auto t = kinamoci::RetryPolicy::Clock::now();
        CHECK(retry.canTry(t));

        for (int i = 0; i < 3; ++i) {
            retry.onFailure(kinamoci::IpcError::TimedOut, t);
            CHECK(retry.canTry(t));
        }

        retry.onFailure(kinamoci::IpcError::TimedOut, t);
        CHECK(!retry.canTry(t + std::chrono::seconds(4)));
        CHECK(retry.canTry(t + std::chrono::seconds(5)));

        t += std::chrono::seconds(5);
        retry.onFailure(kinamoci::IpcError::TimedOut, t);
        CHECK(!retry.canTry(t + std::chrono::seconds(29)));
        CHECK(retry.canTry(t + std::chrono::seconds(30)));

        t += std::chrono::seconds(30);
        retry.onFailure(kinamoci::IpcError::TimedOut, t);
        CHECK(!retry.canTry(t + std::chrono::seconds(59)));
        CHECK(retry.canTry(t + std::chrono::seconds(60)));

        t += std::chrono::seconds(60);
        retry.onFailure(kinamoci::IpcError::TimedOut, t);
        CHECK(retry.gaveUp());
        CHECK(!retry.canTry(t + std::chrono::hours(1)));

        retry.onActivate();
        CHECK(!retry.gaveUp());
        CHECK(retry.canTry(t));

        for (int i = 0; i < 5; ++i) {
            retry.onFailure(kinamoci::IpcError::NotFound, t);
            CHECK(!retry.gaveUp());
            t += std::chrono::seconds(60);
            CHECK(retry.canTry(t));
        }
    }

    if (const char *sock = std::getenv("KINAMOCI_TEST_IME_SOCKET");
        sock != nullptr && sock[0] != '\0') {
        kinamoci::IpcClient client(sock, 2000);
        CHECK(client.connect("app:firefox"));
        CHECK(client.isConnected());
        CHECK(client.initialMode().value_or(kinamoci::Mode::Direct) == kinamoci::Mode::Hiragana);

        for (char ch : std::string("kyouha")) {
            auto out = client.sendKey({{"kind", "char"}, {"char", std::string(1, ch)}},
                                      kinamoci::Modifiers{});
            CHECK(out.has_value());
            CHECK(out->consumed);
        }
        auto committed = client.sendKey({{"kind", "enter"}}, kinamoci::Modifiers{});
        CHECK(committed.has_value());
        CHECK(committed->consumed);
        CHECK(committed->committed.has_value());
        CHECK(*committed->committed == "きょうは");

        kinamoci::IpcClient term_client(sock, 2000);
        CHECK(term_client.connect("app:alacritty"));
        CHECK(term_client.initialMode().value_or(kinamoci::Mode::Hiragana) ==
              kinamoci::Mode::Direct);
    }

    std::cout << "kinamoci_ipc_client_test: OK\n";
    return 0;
}
