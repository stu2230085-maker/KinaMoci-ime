// SPDX-License-Identifier: MIT OR Apache-2.0
// Unit and integration tests for the fcitx5 C++ IPC client.

#include "ipc_client.h"

#include <cassert>
#include <cstdlib>
#include <iostream>
#include <string>

int main() {
    // 1. UTF-8 codepoint-to-byte offset conversion
    {
        std::string s = "今日はa"; // 今(3) 日(3) は(3) a(1)
        assert(kinamoci::utf8CodepointToByteOffset(s, 0) == 0);
        assert(kinamoci::utf8CodepointToByteOffset(s, 1) == 3);
        assert(kinamoci::utf8CodepointToByteOffset(s, 2) == 6);
        assert(kinamoci::utf8CodepointToByteOffset(s, 3) == 9);
        assert(kinamoci::utf8CodepointToByteOffset(s, 4) == 10);
        assert(kinamoci::utf8CodepointToByteOffset(s, 99) == 10);
    }

    // 2. Linux app ID formatting
    {
        assert(kinamoci::linuxAppId("/usr/bin/Alacritty") == "app:alacritty");
        assert(kinamoci::linuxAppId("org.gnome.Terminal") == "app:org.gnome.terminal");
        assert(kinamoci::linuxAppId("code") == "app:code");
    }

    // 3. Optional live integration test against a running kinamoci-server
    if (const char *sock = std::getenv("KINAMOCI_TEST_IME_SOCKET");
        sock != nullptr && sock[0] != '\0') {
        kinamoci::IpcClient client(sock, 2000);
        assert(client.connect("app:firefox"));
        assert(client.isConnected());
        assert(client.initialMode().value_or(kinamoci::Mode::Direct) == kinamoci::Mode::Hiragana);

        // Type "kyouha" + Enter (works even without dictionaries loaded, commits reading)
        for (char ch : std::string("kyouha")) {
            auto out = client.sendKey({{"kind", "char"}, {"char", std::string(1, ch)}},
                                      kinamoci::Modifiers{});
            assert(out.has_value());
            assert(out->consumed);
        }
        auto committed = client.sendKey({{"kind", "enter"}}, kinamoci::Modifiers{});
        assert(committed.has_value());
        assert(committed->consumed);
        assert(committed->committed.has_value());
        assert(*committed->committed == "きょうは");

        // Verify direct initial mode for a terminal app
        kinamoci::IpcClient term_client(sock, 2000);
        assert(term_client.connect("app:alacritty"));
        assert(term_client.initialMode().value_or(kinamoci::Mode::Hiragana) ==
               kinamoci::Mode::Direct);
    }

    std::cout << "kinamoci_ipc_client_test: OK\n";
    return 0;
}
