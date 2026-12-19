//! 偽のサーバー(通信路)を使った、`Backend` のテスト。

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use serde_json::{Value, json};

use super::*;

/// 偽のサーバーが、次の要求に、どう振る舞うか。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Behavior {
    /// ふつうに答える
    Normal,
    /// 答えない(読むと、時間切れ)
    Hang,
    /// 答えずに、接続を閉じる
    Close,
}

struct World {
    /// つなげるか(`false` なら、サーバーが動いていない)
    reachable: bool,
    mode: Behavior,
    protocol: u32,
    now: Instant,
    connects: u32,
    /// 届いた要求の `method`
    calls: Vec<String>,
    /// 届いた `SendKey` の `params`
    send_params: Vec<Value>,
    /// `SendKey` と `Commit` への答え(順に使う。なければ、受け取らなかったことにする)
    outputs: VecDeque<Value>,
    eat: bool,
    log: Vec<String>,
    /// `start_server` を呼ばれた回数
    start_calls: u32,
    /// `start_server` が、起動を始められるか
    can_start: bool,
    /// 起動を始めたら、サーバーが動き出す(つなげるようになる)か
    start_makes_reachable: bool,
    /// `CreateSession` の結果に入れる、最初のモード
    create_mode: &'static str,
    /// 最後に作った Session の番号(`CreateSession` のたびに、1 つ増やす)
    last_session: u64,
    /// 次に届いた、その `method` の要求に、返すエラー(`method`, `code`)。前から順に使う
    errors: Vec<(&'static str, &'static str)>,
}

type Shared = Rc<RefCell<World>>;

fn new_world() -> Shared {
    Rc::new(RefCell::new(World {
        reachable: true,
        mode: Behavior::Normal,
        protocol: PROTOCOL_VERSION,
        now: Instant::now(),
        connects: 0,
        calls: Vec::new(),
        send_params: Vec::new(),
        outputs: VecDeque::new(),
        eat: true,
        log: Vec::new(),
        start_calls: 0,
        can_start: false,
        start_makes_reachable: false,
        create_mode: "hiragana",
        last_session: 0,
        errors: Vec::new(),
    }))
}

struct FakeStream {
    world: Shared,
    reply: Vec<u8>,
    pos: usize,
}

impl Write for FakeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let request: Value = serde_json::from_slice(&buf[4..]).unwrap();
        let method = request["method"].as_str().unwrap().to_string();
        let id = request["id"].clone();
        let mut world = self.world.borrow_mut();
        world.calls.push(method.clone());
        if method == "SendKey" {
            world.send_params.push(request["params"].clone());
        }
        if world.mode != Behavior::Normal {
            return Ok(buf.len());
        }
        let error = world
            .errors
            .iter()
            .position(|(m, _)| *m == method)
            .map(|i| world.errors.remove(i).1);
        let result = match method.as_str() {
            _ if error.is_some() => Value::Null,
            "Hello" => json!({
                "protocol": world.protocol,
                "server_version": "test",
                "engine": "running",
            }),
            "CreateSession" => {
                world.last_session += 1;
                json!({"session": world.last_session, "mode": world.create_mode})
            }
            "TestKey" => json!({"eaten": world.eat}),
            "SendKey" | "Commit" => world
                .outputs
                .pop_front()
                .unwrap_or_else(|| json!({"consumed": false, "committed": null, "preedit": null})),
            _ => json!({}),
        };
        let reply = match error {
            Some(code) => json!({"id": id, "error": {"code": code, "message": "x"}}),
            None => json!({"id": id, "result": result}),
        };
        let body = serde_json::to_vec(&reply).unwrap();
        self.reply.clear();
        self.pos = 0;
        self.reply
            .extend_from_slice(&(body.len() as u32).to_le_bytes());
        self.reply.extend_from_slice(&body);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for FakeStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.reply.len() {
            let n = buf.len().min(self.reply.len() - self.pos);
            buf[..n].copy_from_slice(&self.reply[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(n);
        }
        match self.world.borrow().mode {
            Behavior::Hang => Err(io::ErrorKind::TimedOut.into()),
            _ => Ok(0),
        }
    }
}

struct FakeConnector(Shared);

impl Connector for FakeConnector {
    type Stream = FakeStream;

    fn connect(&mut self) -> io::Result<ImeClient<FakeStream>> {
        let mut world = self.0.borrow_mut();
        world.connects += 1;
        if !world.reachable {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(ImeClient::new(FakeStream {
            world: Rc::clone(&self.0),
            reply: Vec::new(),
            pos: 0,
        }))
    }

    fn now(&self) -> Instant {
        self.0.borrow().now
    }

    fn start_server(&mut self) -> bool {
        let mut world = self.0.borrow_mut();
        world.start_calls += 1;
        if world.can_start && world.start_makes_reachable {
            world.reachable = true;
        }
        world.can_start
    }

    fn log(&self, message: &str) {
        self.0.borrow_mut().log.push(message.to_string());
    }
}

fn backend(world: &Shared) -> Backend<FakeConnector> {
    Backend::new(
        FakeConnector(Rc::clone(world)),
        Arc::new(RomajiTable::builtin()),
        None,
    )
}

fn advance(world: &Shared, secs: u64) {
    let mut w = world.borrow_mut();
    w.now += Duration::from_secs(secs);
}

fn calls(world: &Shared) -> Vec<String> {
    world.borrow().calls.clone()
}

fn preedit_out(text: &str, state: &str) -> Value {
    json!({
        "consumed": true,
        "committed": null,
        "preedit": {"text": text, "cursor": text.chars().count(), "state": state},
    })
}

fn key(c: char) -> KeyEvent {
    KeyEvent::char(c)
}

fn keypad(c: char) -> KeyEvent {
    KeyEvent::with(
        Key::Char(c),
        Modifiers {
            keypad: true,
            ..Modifiers::default()
        },
    )
}

#[test]
fn remote_keys_go_to_the_server_and_its_output_is_used() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("きょう", "input"));
    assert!(b.test_key(&key('k')));
    let out = b.send_key(&key('k'));
    assert!(b.is_remote());
    assert!(out.consumed);
    assert_eq!(out.preedit.as_ref().unwrap().text, "きょう");
    assert!(b.is_composing());
    assert_eq!(
        calls(&world),
        ["Hello", "CreateSession", "TestKey", "SendKey"]
    );
}

#[test]
fn idle_space_is_asked_of_the_server_because_it_may_be_full_width() {
    // ひらがなの Space は全角スペースにするので、入力中でなくても、サーバーに聞く(半角のときは、サーバーが「受け取らない」と答える)
    let world = new_world();
    let mut b = backend(&world);
    b.test_key(&KeyEvent::new(Key::Space));
    assert_eq!(calls(&world), ["Hello", "CreateSession", "TestKey"]);
}

#[test]
fn keys_that_do_not_start_input_never_reach_the_server() {
    let world = new_world();
    let mut b = backend(&world);
    for event in [
        KeyEvent::new(Key::Enter),
        KeyEvent::new(Key::Left),
        keypad('1'),
    ] {
        assert!(!b.test_key(&event));
    }
    // つなぎもしない
    assert_eq!(world.borrow().connects, 0);
    assert!(calls(&world).is_empty());
}

#[test]
fn while_composing_the_server_decides_test_key() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().eat = false;
    assert!(!b.test_key(&KeyEvent::new(Key::Space)));
    world.borrow_mut().eat = true;
    assert!(b.test_key(&KeyEvent::new(Key::Space)));
}

#[test]
fn a_timeout_commits_what_is_on_screen_and_goes_local() {
    let world = new_world();
    let mut b = backend(&world);
    // 変換中(画面には、候補が出ている)
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("今日は", "converting"));
    b.send_key(&key('a'));
    assert!(b.is_composing());

    world.borrow_mut().mode = Behavior::Hang;
    let out = b.send_key(&KeyEvent::new(Key::Enter));
    // 画面に出ていたとおりに確定して、Enter は、アプリに渡さない
    assert!(out.consumed);
    assert_eq!(out.committed.as_deref(), Some("今日は"));
    assert!(out.preedit.is_none());
    assert!(!b.is_remote());
    assert!(!b.is_composing());
    assert!(world.borrow().log.iter().any(|m| m.contains("lost")));
}

#[test]
fn a_disconnect_in_test_key_commits_on_the_next_key() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("きょう", "input"));
    b.send_key(&key('k'));

    world.borrow_mut().mode = Behavior::Close;
    // 入力中なので、キーは受け取る。確定は、次の `send_key`
    assert!(b.test_key(&KeyEvent::new(Key::Space)));
    assert!(b.is_composing());
    let out = b.send_key(&KeyEvent::new(Key::Space));
    assert_eq!(out.committed.as_deref(), Some("きょう"));
    assert!(out.consumed);
    assert!(!b.is_composing());
}

#[test]
fn a_typed_letter_during_failover_starts_the_next_input() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));

    world.borrow_mut().mode = Behavior::Close;
    let out = b.send_key(&key('s'));
    assert_eq!(out.committed.as_deref(), Some("か"));
    // 打った文字は、失われずに、新しい入力として始まる
    // (まだかなにならないローマ字は、全角で出る)
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｓ");
    assert!(b.is_composing());
}

#[test]
fn a_keypad_digit_during_failover_is_added_to_the_committed_text() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().mode = Behavior::Close;
    let out = b.send_key(&keypad('1'));
    assert_eq!(out.committed.as_deref(), Some("か1"));
    assert!(out.preedit.is_none());
}

#[test]
fn local_mode_types_hiragana_and_commits_it() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    for c in "kyou".chars() {
        assert!(b.test_key(&key(c)));
        b.send_key(&key(c));
    }
    assert!(!b.is_remote());
    assert_eq!(b.send_key(&key('h')).preedit.unwrap().text, "きょうｈ");
    let out = b.send_key(&KeyEvent::new(Key::Enter));
    // 保留中のローマ字は、そのまま確定する(変換器がないので)
    assert!(out.consumed);
    assert!(out.committed.is_some());
    assert!(!b.is_composing());
}

#[test]
fn a_server_that_is_not_running_does_not_slow_typing() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    b.send_key(&key('a'));
    b.send_key(&key('b'));
    b.send_key(&key('c'));
    // 入力中は、つなぎ直さない。最初の 1 回だけ
    assert_eq!(world.borrow().connects, 1);
}

#[test]
fn reconnect_waits_5_then_30_then_60_seconds_and_then_gives_up() {
    let world = new_world();
    // パイプはあるが、使えない(版が違う)
    world.borrow_mut().protocol = PROTOCOL_VERSION + 1;
    let mut b = backend(&world);

    let try_once = |b: &mut Backend<FakeConnector>| {
        let out = b.send_key(&key('a'));
        assert!(out.consumed);
        b.send_key(&KeyEvent::new(Key::Enter)); // 入力を終える
    };
    try_once(&mut b); // 1 回目の失敗
    assert_eq!(world.borrow().connects, 1);
    advance(&world, 4);
    try_once(&mut b);
    assert_eq!(world.borrow().connects, 1, "5 秒たつまでは、試さない");
    advance(&world, 1);
    try_once(&mut b); // 2 回目の失敗
    assert_eq!(world.borrow().connects, 2);
    advance(&world, 29);
    try_once(&mut b);
    assert_eq!(world.borrow().connects, 2, "30 秒たつまでは、試さない");
    advance(&world, 1);
    try_once(&mut b); // 3 回目の失敗
    assert_eq!(world.borrow().connects, 3);
    advance(&world, 60);
    try_once(&mut b); // 4 回目の失敗 → あきらめる
    assert_eq!(world.borrow().connects, 4);
    advance(&world, 100_000);
    try_once(&mut b);
    assert_eq!(world.borrow().connects, 4, "あきらめたあとは、つながない");

    // サーバーが戻っても、`activate` までは、Local のまま。`activate` で、また試す
    world.borrow_mut().protocol = PROTOCOL_VERSION;
    try_once(&mut b);
    assert!(!b.is_remote());
    b.activate();
    b.send_key(&key('a'));
    assert!(b.is_remote());
}

#[test]
fn a_missing_pipe_is_retried_every_60_seconds_without_giving_up() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    let type_once = |b: &mut Backend<FakeConnector>| {
        b.send_key(&key('a'));
        b.send_key(&KeyEvent::new(Key::Enter));
    };
    type_once(&mut b);
    for (tries, wait) in (1..).zip([5, 30, 60, 60, 60, 60]) {
        advance(&world, wait - 1);
        type_once(&mut b);
        assert_eq!(
            world.borrow().connects,
            tries,
            "{wait} 秒たつまでは、試さない"
        );
        advance(&world, 1);
        type_once(&mut b);
        assert_eq!(world.borrow().connects, tries + 1);
    }
    // あとから起動したサーバーに、`activate` なしでつながる
    world.borrow_mut().reachable = true;
    advance(&world, 60);
    b.send_key(&key('a'));
    assert!(b.is_remote());
}

#[test]
fn it_reconnects_after_the_server_comes_back() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    b.send_key(&key('a'));
    b.send_key(&KeyEvent::new(Key::Enter));
    assert!(!b.is_remote());

    world.borrow_mut().reachable = true;
    advance(&world, 5);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("あ", "input"));
    let out = b.send_key(&key('a'));
    assert!(b.is_remote());
    assert_eq!(out.preedit.unwrap().text, "あ");
}

#[test]
fn it_does_not_reconnect_while_composing() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    b.send_key(&key('a')); // Local で入力中
    world.borrow_mut().reachable = true;
    advance(&world, 100);
    b.send_key(&key('i'));
    // 入力中に、サーバーに乗り換えると、状態が食い違う
    assert!(!b.is_remote());
    assert_eq!(world.borrow().connects, 1);
}

#[test]
fn a_protocol_mismatch_uses_the_local_mode() {
    let world = new_world();
    world.borrow_mut().protocol = PROTOCOL_VERSION + 1;
    let mut b = backend(&world);
    let out = b.send_key(&key('a'));
    assert!(!b.is_remote());
    assert_eq!(out.preedit.unwrap().text, "あ");
    assert!(
        world
            .borrow()
            .log
            .iter()
            .any(|m| m.contains("protocol mismatch"))
    );
}

#[test]
fn commit_uses_the_server_and_falls_back_to_the_shown_text() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("きょう", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().outputs.push_back(json!({
        "consumed": true, "committed": "きょう", "preedit": null,
    }));
    assert_eq!(b.commit().committed.as_deref(), Some("きょう"));
    assert!(!b.is_composing());

    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("きょう", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().mode = Behavior::Hang;
    assert_eq!(b.commit().committed.as_deref(), Some("きょう"));
    assert!(!b.is_remote());
}

#[test]
fn reset_forgets_the_state_without_committing() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    b.reset();
    assert!(!b.is_composing());
    assert_eq!(calls(&world).last().unwrap(), "Reset");
    // サーバーが答えなくても、アプリは止まらない
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().mode = Behavior::Hang;
    b.reset();
    assert!(!b.is_composing());
    assert!(!b.is_remote());
}

#[test]
fn keys_are_converted_to_the_wire_form() {
    assert_eq!(to_ipc_key(Key::Char('あ')), ime::Key::Char { ch: 'あ' });
    assert_eq!(to_ipc_key(Key::PageDown), ime::Key::PageDown);
    assert_eq!(to_ipc_key(Key::Other), ime::Key::Other);
    let event = KeyEvent::with(
        Key::Space,
        Modifiers {
            ctrl: false,
            alt: true,
            shift: true,
            keypad: true,
        },
    );
    let m = to_ipc_mods(&event);
    assert!(!m.ctrl && m.alt && m.shift && m.keypad);
}

#[test]
fn unknown_notices_are_dropped() {
    let out = from_ipc_output(ime::Output {
        consumed: true,
        committed: None,
        preedit: None,
        notice: Some(ime::Notice::Unknown),
        mode: None,
        candidates: None,
        mode_popup: None,
        watch_backspace: false,
        review_after_ms: None,
    });
    assert_eq!(out.notice, None);
    let out = from_ipc_output(ime::Output {
        consumed: true,
        committed: None,
        preedit: None,
        notice: Some(ime::Notice::EngineNotReady),
        mode: None,
        candidates: None,
        mode_popup: None,
        watch_backspace: false,
        review_after_ms: None,
    });
    assert_eq!(out.notice, Some(Notice::EngineNotReady));
}

#[test]
fn it_starts_the_server_when_the_pipe_is_missing_and_connects_a_second_later() {
    let world = new_world();
    {
        let mut w = world.borrow_mut();
        w.reachable = false;
        w.can_start = true;
        w.start_makes_reachable = true;
    }
    let mut b = backend(&world);
    // 最初のキーは、待たずに、Local で処理する
    let out = b.send_key(&key('a'));
    assert!(!b.is_remote());
    assert_eq!(out.preedit.unwrap().text, "あ");
    assert_eq!(world.borrow().start_calls, 1);
    b.send_key(&KeyEvent::new(Key::Enter));

    // 1 秒たたないうちは、つなぎ直さない
    advance_ms(&world, 900);
    b.send_key(&key('a'));
    assert!(!b.is_remote());
    b.send_key(&KeyEvent::new(Key::Enter));
    advance_ms(&world, 200);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("あ", "input"));
    let out = b.send_key(&key('a'));
    assert!(b.is_remote());
    assert_eq!(out.preedit.unwrap().text, "あ");
    // つながったので、もう起動しない
    assert_eq!(world.borrow().start_calls, 1);
}

#[test]
fn it_does_not_start_the_server_for_errors_other_than_a_missing_pipe() {
    let world = new_world();
    {
        let mut w = world.borrow_mut();
        w.can_start = true;
        w.protocol = PROTOCOL_VERSION + 1;
    }
    let mut b = backend(&world);
    b.send_key(&key('a'));
    assert_eq!(world.borrow().start_calls, 0);
}

#[test]
fn launches_are_limited_in_rate_and_count() {
    let world = new_world();
    {
        let mut w = world.borrow_mut();
        w.reachable = false;
        w.can_start = true; // 起動は始められるが、サーバーは動き出さない(すぐ落ちる)
    }
    let mut b = backend(&world);
    let type_once = |b: &mut Backend<FakeConnector>| {
        b.send_key(&key('a'));
        b.send_key(&KeyEvent::new(Key::Enter));
    };
    type_once(&mut b);
    assert_eq!(world.borrow().start_calls, 1);
    // 1 秒あとに、つなぎ直して失敗しても、30 秒たつまでは、起動しない
    advance_ms(&world, 1_000);
    type_once(&mut b);
    assert_eq!(world.borrow().start_calls, 1);
    advance(&world, 29);
    type_once(&mut b);
    assert_eq!(world.borrow().start_calls, 2);
    advance(&world, 60);
    type_once(&mut b);
    advance(&world, 60);
    type_once(&mut b);
    advance(&world, 600);
    type_once(&mut b);
    // 3 回で打ち止め
    assert_eq!(world.borrow().start_calls, 3);
    // `activate` で、数え直す
    b.activate();
    type_once(&mut b);
    assert_eq!(world.borrow().start_calls, 4);
}

#[test]
fn when_the_server_may_not_be_started_it_falls_back_to_the_backoff() {
    let world = new_world();
    world.borrow_mut().reachable = false; // can_start は false
    let mut b = backend(&world);
    b.send_key(&key('a'));
    b.send_key(&KeyEvent::new(Key::Enter));
    // 起動できないときは、いつもの、5 秒の間
    advance_ms(&world, 1_000);
    b.send_key(&key('a'));
    b.send_key(&KeyEvent::new(Key::Enter));
    assert_eq!(world.borrow().connects, 1);
    advance(&world, 4);
    b.send_key(&key('a'));
    assert_eq!(world.borrow().connects, 2);
}

fn advance_ms(world: &Shared, ms: u64) {
    let mut w = world.borrow_mut();
    w.now += Duration::from_millis(ms);
}

fn mode_out(mode: &str) -> Value {
    json!({"consumed": true, "committed": null, "preedit": null, "mode": mode})
}

#[test]
fn direct_mode_from_the_server_is_mirrored_and_keys_are_not_sent() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().outputs.push_back(mode_out("direct"));
    let out = b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert!(out.consumed);
    assert_eq!(out.mode, Some(Mode::Direct));
    let before = calls(&world).len();
    // 直接入力では、文字のキーも、Space も、サーバーに聞かずに「受け取らない」
    assert!(!b.test_key(&key('k')));
    assert!(!b.test_key(&KeyEvent::new(Key::Space)));
    assert_eq!(calls(&world).len(), before);
    // 切り替えのキーは、いつも受け取る
    assert!(b.test_key(&KeyEvent::new(Key::ToggleMode)));
}

#[test]
fn the_servers_first_mode_is_adopted_on_the_first_connection() {
    // アプリごとの最初のモード(M-2)で、サーバーが、直接入力から始めさせる
    let world = new_world();
    world.borrow_mut().create_mode = "direct";
    let mut b = backend(&world);
    // 最初は、ひらがなの前提で、つなぐ。つないだら、直接入力と分かって、「受け取らない」
    assert!(!b.test_key(&key('k')));
    assert!(b.is_remote());
    assert_eq!(calls(&world), ["Hello", "CreateSession"]);
}

#[test]
fn the_local_mode_toggles_without_a_server_and_is_kept_after_failover() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    let out = b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert!(out.consumed);
    assert_eq!(out.mode, Some(Mode::Direct));
    assert!(!b.test_key(&key('k')));
    let out = b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert_eq!(out.mode, Some(Mode::Hiragana));
    assert!(b.test_key(&key('k')));
}

#[test]
fn the_users_mode_wins_when_the_server_restarts_in_another_mode() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    // サーバーがない間に、利用者が、直接入力にした(たとえば、ターミナルで)
    b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert!(!b.test_key(&key('k')));
    // サーバーが戻る(新しい Session は、ひらがなで始まる)。切り替えのキーで、つなぎ直す
    world.borrow_mut().reachable = true;
    advance(&world, 5);
    assert!(b.test_key(&KeyEvent::new(Key::ToggleMode)));
    // つないだとき、サーバーを、利用者のモード(直接入力)に合わせさせた
    assert_eq!(
        calls(&world),
        ["Hello", "CreateSession", "SendKey", "TestKey"]
    );
    world.borrow_mut().outputs.push_back(mode_out("hiragana"));
    let out = b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert_eq!(out.mode, Some(Mode::Hiragana));
    assert!(b.test_key(&key('k')));
}

#[test]
fn a_toggle_during_failover_commits_the_text_and_switches_the_mode() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("きょう", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().mode = Behavior::Close;
    let out = b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert_eq!(out.committed.as_deref(), Some("きょう"));
    assert_eq!(out.mode, Some(Mode::Direct));
    assert!(!b.test_key(&key('k')));
}

/// アプリの名前を指定した `Backend`。
fn backend_for(world: &Shared, app: &str) -> Backend<FakeConnector> {
    Backend::new(
        FakeConnector(Rc::clone(world)),
        Arc::new(RomajiTable::builtin()),
        Some(app.into()),
    )
}

#[test]
fn a_code_editor_starts_in_direct_mode_even_without_a_server() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend_for(&world, "exe:code");
    b.activate();
    assert!(!b.test_key(&key('a')));
    // 半角/全角で、ひらがなに入れる
    let toggle = KeyEvent::new(Key::ToggleMode);
    assert!(b.test_key(&toggle));
    b.send_key(&toggle);
    assert!(b.test_key(&key('a')));
}

#[test]
fn the_server_may_override_the_builtin_direct_mode() {
    // 利用者の一覧で、ひらがなにしている
    let world = new_world();
    let mut b = backend_for(&world, "exe:code");
    b.activate();
    assert!(b.test_key(&key('a')));
}

#[test]
fn in_direct_mode_the_server_is_asked_only_once() {
    let world = new_world();
    world.borrow_mut().create_mode = "direct";
    let mut b = backend_for(&world, "exe:code");
    b.activate();
    for c in ['a', 'b', 'c'] {
        assert!(!b.test_key(&key(c)));
    }
    assert_eq!(world.borrow().connects, 1);
    assert_eq!(calls(&world), ["Hello", "CreateSession"]);
}

#[test]
fn activating_again_goes_back_to_the_apps_first_mode() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend_for(&world, "exe:code");
    b.activate();
    b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert!(b.test_key(&key('a')));
    b.activate();
    assert!(!b.test_key(&key('a')));
}

#[test]
fn candidates_from_the_server_are_kept_until_the_conversion_ends() {
    let world = new_world();
    let mut converting = preedit_out("今日", "converting");
    converting["candidates"] = json!({"items": ["今日", "京"], "selected": 0});
    world.borrow_mut().outputs.push_back(converting.clone());
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("き", "input"));
    world.borrow_mut().outputs.push_back(converting);
    let mut b = backend(&world);
    b.activate();
    b.send_key(&key('a'));
    assert_eq!(b.candidates().unwrap().items, ["今日", "京"]);
    // 変換でない答えが来たら、消える
    b.send_key(&key('a'));
    assert!(b.candidates().is_none());
    // 変換中に、サーバーが落ちたら、消える
    b.send_key(&key('a'));
    assert!(b.candidates().is_some());
    world.borrow_mut().mode = Behavior::Close;
    b.send_key(&key('a'));
    assert!(b.candidates().is_none());
}

fn ask(world: &Shared) -> Option<Mode> {
    let connector = FakeConnector(Rc::clone(world));
    ask_initial_mode(connector, Arc::new(RomajiTable::builtin()), None)
}

#[test]
fn asking_for_the_mode_returns_the_servers_mode() {
    let world = new_world();
    world.borrow_mut().create_mode = "direct";
    assert_eq!(ask(&world), Some(Mode::Direct));
    assert_eq!(calls(&world), ["Hello", "CreateSession"]);
}

#[test]
fn asking_for_the_mode_never_starts_the_server() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    world.borrow_mut().can_start = true;
    assert_eq!(ask(&world), None);
    assert_eq!(world.borrow().start_calls, 0);
}

#[test]
fn a_late_answer_corrects_the_first_mode_without_connecting() {
    let world = new_world();
    let mut backend = backend(&world);
    assert_eq!(backend.mode(), Mode::Hiragana);
    backend.adopt_initial_mode(Mode::Direct);
    assert_eq!(backend.mode(), Mode::Direct);
    // 直接入力なので、打っても、聞き直さない
    assert!(!backend.test_key(&key('a')));
    assert!(calls(&world).is_empty());
}

#[test]
fn a_late_answer_does_not_override_the_user() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut backend = backend(&world);
    backend.send_key(&KeyEvent::new(Key::ToggleMode));
    let chosen = backend.mode();
    backend.adopt_initial_mode(Mode::Hiragana);
    assert_eq!(backend.mode(), chosen);
    assert_eq!(chosen, Mode::Direct);
}

#[test]
fn a_late_answer_is_ignored_once_a_key_has_connected() {
    let world = new_world();
    let mut backend = backend(&world);
    backend.test_key(&key('a'));
    assert!(backend.is_remote());
    backend.adopt_initial_mode(Mode::Direct);
    assert_eq!(backend.mode(), Mode::Hiragana);
}

#[test]
fn a_single_timeout_does_not_stop_the_server_for_long() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().mode = Behavior::Hang;
    // 入力を始めるキーで、時間切れ(最初の数回の変換が遅い、など)
    b.send_key(&key('k'));
    assert!(!b.is_remote());
    // 時間がたたなくても、次のキーで、つなぎ直す
    world.borrow_mut().mode = Behavior::Normal;
    let before = world.borrow().connects;
    // (逃げ道で入った文字を、確定する)
    b.send_key(&KeyEvent::new(Key::Enter));
    b.send_key(&key('k'));
    assert!(b.is_remote());
    assert_eq!(world.borrow().connects, before + 1);
}

#[test]
fn repeated_timeouts_fall_back_to_the_normal_delays() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().mode = Behavior::Hang;
    // 続けて時間切れになる間は、`QUICK_RETRIES` 回までは、すぐ試し直す
    for _ in 0..=QUICK_RETRIES {
        b.send_key(&key('k'));
        b.send_key(&KeyEvent::new(Key::Enter));
    }
    let connects = world.borrow().connects;
    // それ以上は、間をあける(5 秒)
    b.send_key(&key('k'));
    b.send_key(&KeyEvent::new(Key::Enter));
    assert_eq!(world.borrow().connects, connects);
    world.borrow_mut().mode = Behavior::Normal;
    advance(&world, 5);
    b.send_key(&key('k'));
    assert!(b.is_remote());
}

fn shift_space() -> KeyEvent {
    KeyEvent::with(
        Key::Space,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    )
}

/// 入力していないときの Space の結果(受け取ったか、確定した文字)。
fn idle_space(b: &mut Backend<FakeConnector>, event: &KeyEvent) -> (bool, Option<String>) {
    let eaten = b.test_key(event);
    let out = b.send_key(event);
    assert_eq!(eaten, out.consumed, "TestKey と SendKey が合っている");
    assert!(out.preedit.is_none() && !b.is_composing());
    (out.consumed, out.committed)
}

#[test]
fn without_a_server_space_is_full_width_and_shift_space_is_left_to_the_app() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    let full = Some("\u{3000}".to_string());
    assert_eq!(
        idle_space(&mut b, &KeyEvent::new(Key::Space)),
        (true, full.clone())
    );
    // 半角は、IME が確定せず、アプリに渡す
    assert_eq!(idle_space(&mut b, &shift_space()), (false, None));
    // 直接入力では、逆になる
    b.send_key(&KeyEvent::new(Key::ToggleMode));
    assert_eq!(
        idle_space(&mut b, &KeyEvent::new(Key::Space)),
        (false, None)
    );
    assert_eq!(idle_space(&mut b, &shift_space()), (true, full));
}

#[test]
fn a_full_width_space_from_the_server_is_committed_without_a_composition() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().outputs.push_back(json!({
        "consumed": true,
        "committed": "\u{3000}",
        "preedit": null,
    }));
    let out = b.send_key(&KeyEvent::new(Key::Space));
    assert_eq!(out.committed.as_deref(), Some("\u{3000}"));
    assert!(out.consumed && out.preedit.is_none() && !b.is_composing());
}

#[test]
fn a_timeout_between_a_consonant_and_a_vowel_does_not_commit() {
    let world = new_world();
    let mut backend = backend(&world);
    world
        .borrow_mut()
        .outputs
        .extend([preedit_out("あ", "input"), preedit_out("あｔ", "input")]);
    backend.send_key(&key('a'));
    backend.send_key(&key('t'));
    world.borrow_mut().mode = Behavior::Hang;

    let out = backend.send_key(&key('o'));
    assert_eq!(out.committed, None);
    assert_eq!(out.preedit.expect("入力中のまま").text, "あと");
}

#[test]
fn a_timeout_in_test_key_keeps_the_input_and_commit_uses_the_screen() {
    let world = new_world();
    let mut backend = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("亜", "input"));
    backend.send_key(&key('a'));
    world.borrow_mut().mode = Behavior::Hang;

    assert!(backend.test_key(&key('i')));
    assert!(backend.is_composing());
    // 次のキーの前に確定するときは、画面に出ている文字
    assert_eq!(backend.commit().committed.as_deref(), Some("亜"));
    assert!(!backend.is_composing());
}

#[test]
fn registering_a_word_gives_a_message_once() {
    let world = new_world();
    let mut b = backend(&world);
    let mut out = preedit_out("今日は", "converting");
    out["notice"] = json!("registered");
    world.borrow_mut().outputs.push_back(out);
    b.send_key(&key('a'));
    assert_eq!(b.take_message(), Some("登録しました"));
    assert_eq!(b.take_message(), None);

    let mut out = preedit_out("Vf", "converting");
    out["notice"] = json!("cannot_register_reading");
    world.borrow_mut().outputs.push_back(out);
    b.send_key(&key('a'));
    assert_eq!(b.take_message(), Some("登録できません(読みはひらがなだけ)"));
}

#[test]
fn the_no_learning_flag_goes_with_each_key() {
    let world = new_world();
    let mut backend = backend(&world);
    // 何も言わなければ、学習する
    backend.send_key(&key('k'));
    backend.set_no_learning(true);
    backend.send_key(&key('y'));
    backend.set_no_learning(false);
    backend.send_key(&key('o'));
    let flags: Vec<bool> = world
        .borrow()
        .send_params
        .iter()
        .map(|p| p["no_learning"].as_bool().unwrap_or(false))
        .collect();
    assert_eq!(flags, [false, true, false]);
}

#[test]
fn a_mode_switch_asks_for_a_popup_once_unless_the_setting_is_off() {
    let world = new_world();
    let mut backend = backend(&world);
    let toggle = KeyEvent::new(Key::ToggleMode);
    let toggled = |mode: &str, popup: bool| {
        let mut out = mode_out(mode);
        if popup {
            out["mode_popup"] = serde_json::to_value(ime::WindowLook::default()).unwrap();
        }
        out
    };
    world.borrow_mut().outputs.extend([
        toggled("direct", true),
        toggled("hiragana", false),
        toggled("direct", true),
    ]);

    backend.send_key(&toggle);
    let (mode, _) = backend.take_mode_popup().expect("オンなら出す");
    assert_eq!(mode, Mode::Direct);
    assert!(backend.take_mode_popup().is_none(), "1 回だけ");

    // 設定がオフなら、サーバーが付けないので、出さない
    backend.send_key(&toggle);
    assert!(backend.take_mode_popup().is_none());

    backend.send_key(&toggle);
    assert!(backend.take_mode_popup().is_some());

    // ふつうのキーでは出さない
    backend.send_key(&key('a'));
    assert!(backend.take_mode_popup().is_none());
}

#[test]
fn a_mode_switch_without_a_server_shows_the_popup() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut backend = backend(&world);
    backend.send_key(&KeyEvent::new(Key::ToggleMode));
    let (mode, _) = backend
        .take_mode_popup()
        .expect("一度も聞いていなければ、オン");
    assert_eq!(mode, Mode::Direct);
}

// ---- 確定の直後の Backspace(打ち間違いの記録)-----------------------------------------

fn commit_out(watch: bool) -> Value {
    let mut out = json!({"consumed": true, "committed": "確定", "preedit": null});
    if watch {
        out["watch_backspace"] = json!(true);
    }
    out
}

/// 確定の答えを 1 つ使って、確定した直後の状態にする。
fn after_commit(world: &Shared, watch: bool) -> Backend<FakeConnector> {
    let mut b = backend(world);
    world.borrow_mut().outputs.push_back(commit_out(watch));
    let out = b.send_key(&KeyEvent::new(Key::Enter));
    assert_eq!(out.committed.as_deref(), Some("確定"));
    b
}

fn backspaces_sent(world: &Shared) -> usize {
    world
        .borrow()
        .send_params
        .iter()
        .filter(|p| p["key"]["kind"] == "backspace")
        .count()
}

#[test]
fn a_backspace_right_after_a_watched_commit_is_told_once() {
    let world = new_world();
    let mut b = after_commit(&world, true);
    let backspace = KeyEvent::new(Key::Backspace);
    assert!(!b.test_key(&backspace), "Backspace は、アプリに渡す");
    assert_eq!(backspaces_sent(&world), 1);
    // TestKeyDown が、もう一度呼ばれても、知らせは 1 回
    assert!(!b.test_key(&backspace));
    assert_eq!(backspaces_sent(&world), 1);
}

#[test]
fn without_the_flag_nothing_is_told() {
    let world = new_world();
    let mut b = after_commit(&world, false);
    assert!(!b.test_key(&KeyEvent::new(Key::Backspace)));
    assert_eq!(backspaces_sent(&world), 0);
}

#[test]
fn another_key_a_pause_or_modifiers_end_the_watch() {
    let backspace = KeyEvent::new(Key::Backspace);
    // 別のキーが先に来た
    let world = new_world();
    let mut b = after_commit(&world, true);
    b.test_key(&KeyEvent::new(Key::Left));
    b.test_key(&backspace);
    assert_eq!(backspaces_sent(&world), 0);
    // 10 秒より後
    let world = new_world();
    let mut b = after_commit(&world, true);
    advance(&world, 11);
    b.test_key(&backspace);
    assert_eq!(backspaces_sent(&world), 0);
    // 修飾キーつき
    let world = new_world();
    let mut b = after_commit(&world, true);
    let ctrl = KeyEvent::with(
        Key::Backspace,
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    );
    b.test_key(&ctrl);
    b.test_key(&backspace);
    assert_eq!(backspaces_sent(&world), 0);
    // reset(フォーカスが外れたなど)
    let world = new_world();
    let mut b = after_commit(&world, true);
    b.reset();
    b.test_key(&backspace);
    assert_eq!(backspaces_sent(&world), 0);
}

#[test]
fn a_watched_commit_that_keeps_composing_does_not_watch() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().outputs.push_back(json!({
        "consumed": true,
        "committed": "確定",
        "preedit": {"text": "あ", "cursor": 1, "state": "input"},
        "watch_backspace": true
    }));
    b.send_key(&key('a'));
    // 入力中の Backspace は、ふつうに、サーバーが受け取る(この旗とは関係ない)
    advance(&world, 0);
    assert!(b.watch_backspace.is_none());
}

// ---- サーバーが返したエラー(接続は続ける)---------------------------------------------

/// サーバーで、読み「か」を打っている途中にする。
fn composing_ka(world: &Shared) -> Backend<FakeConnector> {
    let mut b = backend(world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    assert!(b.is_remote());
    b
}

fn fail_next(world: &Shared, method: &'static str, code: &'static str) {
    world.borrow_mut().errors.push((method, code));
}

/// 最後の `n` 個の要求。
fn last_calls(world: &Shared, n: usize) -> Vec<String> {
    let calls = calls(world);
    calls[calls.len() - n..].to_vec()
}

fn log_has(world: &Shared, text: &str) -> bool {
    world.borrow().log.iter().any(|m| m.contains(text))
}

#[test]
fn a_server_error_commits_the_screen_and_resends_the_key_on_the_same_connection() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "internal");
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("ｓ", "input"));
    let started = std::time::Instant::now();
    let out = b.send_key(&key('s'));
    // 1 打鍵 30 ms を超えない(送るのは、エラーのキー・Reset・送り直しの 3 回だけ)
    assert!(started.elapsed() < Duration::from_millis(30));
    // 画面の文字を確定して、打った文字は、サーバーで新しい入力になる
    assert!(out.consumed);
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｓ");
    assert_eq!(out.notice, None);
    assert_eq!(last_calls(&world, 3), ["SendKey", "Reset", "SendKey"]);
    // 接続は、そのまま
    assert!(b.is_remote());
    assert_eq!(world.borrow().connects, 1);
    assert!(log_has(&world, "keeping the connection (code: Internal)"));
    assert!(!log_has(&world, "lost"));
    // ログには、打った内容を書かない
    assert!(!world.borrow().log.iter().any(|m| m.contains('か')));

    // 次のキーは、ふつうにサーバーで変換される
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("さ", "input"));
    b.send_key(&key('a'));
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("差", "converting"));
    let out = b.send_key(&KeyEvent::new(Key::Space));
    assert_eq!(out.notice, None);
    assert_eq!(out.preedit.as_ref().unwrap().text, "差");
    assert_eq!(
        out.preedit.as_ref().unwrap().state,
        PreeditState::Converting
    );
    assert!(b.is_remote());
    assert_eq!(b.server_errors, 0);
}

#[test]
fn a_server_error_on_space_commits_the_reading_and_is_not_engine_not_ready() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "internal");
    let out = b.send_key(&KeyEvent::new(Key::Space));
    // 「準備中です」にならず、読みのまま確定する。Space は、空のサーバーに送り直さない(空白が入るため)
    assert_ne!(out.notice, Some(Notice::EngineNotReady));
    assert!(out.consumed);
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert!(out.preedit.is_none());
    assert_eq!(last_calls(&world, 2), ["SendKey", "Reset"]);
    assert!(b.is_remote());
    assert!(!b.is_composing());

    // 次の入力も、サーバーで
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("ｋ", "input"));
    assert!(b.test_key(&key('k')));
    let out = b.send_key(&key('k'));
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｋ");
    assert_eq!(last_calls(&world, 2), ["TestKey", "SendKey"]);
    assert_eq!(world.borrow().connects, 1);
}

#[test]
fn a_server_error_when_not_composing_just_resends_the_key() {
    let world = new_world();
    let mut b = backend(&world);
    fail_next(&world, "SendKey", "internal");
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("ｋ", "input"));
    let out = b.send_key(&key('k'));
    assert_eq!(out.committed, None);
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｋ");
    assert_eq!(last_calls(&world, 3), ["SendKey", "Reset", "SendKey"]);
    assert!(b.is_remote());
}

#[test]
fn if_the_resent_key_fails_too_it_falls_over() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "internal");
    fail_next(&world, "SendKey", "internal");
    let out = b.send_key(&key('s'));
    // 今までと同じ逃げ道: 画面の文字を確定して、打った文字は Local で始める
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｓ");
    assert!(!b.is_remote());
    assert!(log_has(&world, "lost"));
}

#[test]
fn an_error_in_test_key_is_answered_locally_and_the_next_key_realigns() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "TestKey", "internal");
    // 入力中なので、受け取る
    assert!(b.test_key(&KeyEvent::new(Key::Space)));
    assert!(b.is_remote());
    // もう一度聞かれても、サーバーには聞かない
    assert!(b.test_key(&KeyEvent::new(Key::Space)));
    assert_eq!(last_calls(&world, 1), ["TestKey"]);
    // サーバーは入力を空に戻したかもしれないので、画面の文字を確定して、そろえる
    let out = b.send_key(&KeyEvent::new(Key::Space));
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_ne!(out.notice, Some(Notice::EngineNotReady));
    assert_eq!(last_calls(&world, 2), ["TestKey", "Reset"]);
    assert!(b.is_remote());
}

#[test]
fn an_error_in_test_key_before_input_uses_the_local_answer() {
    let world = new_world();
    let mut b = backend(&world);
    b.send_key(&KeyEvent::new(Key::Enter)); // つなぐ
    fail_next(&world, "TestKey", "internal");
    assert!(b.test_key(&key('k')));
    assert!(!b.test_key(&KeyEvent::new(Key::Enter)));
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("ｋ", "input"));
    let out = b.send_key(&key('k'));
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｋ");
    assert_eq!(last_calls(&world, 3), ["TestKey", "Reset", "SendKey"]);
}

#[test]
fn an_unknown_session_is_created_again_on_the_same_connection() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "unknown_session");
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("ｓ", "input"));
    let out = b.send_key(&key('s'));
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_eq!(out.preedit.as_ref().unwrap().text, "ｓ");
    assert_eq!(
        last_calls(&world, 3),
        ["SendKey", "CreateSession", "SendKey"]
    );
    // 送り直したキーは、新しい Session へ
    assert_eq!(world.borrow().send_params.last().unwrap()["session"], 2);
    assert_eq!(world.borrow().connects, 1);
    assert!(b.is_remote());
}

#[test]
fn a_new_session_is_switched_to_the_current_mode() {
    let world = new_world();
    let mut b = composing_ka(&world);
    // 作り直した Session が、直接入力で始まった(いまは、ひらがな)
    world.borrow_mut().create_mode = "direct";
    fail_next(&world, "Commit", "unknown_session");
    let out = b.commit();
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_eq!(
        last_calls(&world, 3),
        ["Commit", "CreateSession", "SendKey"]
    );
    assert_eq!(
        world.borrow().send_params.last().unwrap()["key"]["kind"],
        "toggle_mode"
    );
    assert_eq!(b.mode(), Mode::Hiragana);
    assert!(b.is_remote());
}

#[test]
fn a_server_error_on_commit_commits_the_screen() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("今日", "converting"));
    b.send_key(&key('k'));
    fail_next(&world, "Commit", "internal");
    let out = b.commit();
    assert_eq!(out.committed.as_deref(), Some("今日"));
    assert!(!b.is_composing());
    assert_eq!(last_calls(&world, 2), ["Commit", "Reset"]);
    assert!(b.is_remote());
}

#[test]
fn a_server_error_on_reset_is_ignored() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "Reset", "internal");
    b.reset();
    assert!(b.is_remote());
    assert!(!b.is_composing());
    assert!(!log_has(&world, "lost"));
    // 取り消しのエラーは、数えない
    assert_eq!(b.server_errors, 0);
}

#[test]
fn three_server_errors_in_a_row_fall_over() {
    let world = new_world();
    let mut b = composing_ka(&world);
    for round in 1..=2 {
        fail_next(&world, "TestKey", "internal");
        assert!(b.test_key(&key('s')));
        world
            .borrow_mut()
            .outputs
            .push_back(preedit_out("ｓ", "input"));
        b.send_key(&key('s'));
        // 送り直しが通っても、続いている数は戻さない(同じ失敗を、繰り返さないため)
        assert_eq!(b.server_errors, round);
        assert!(b.is_remote(), "{round} 回目は、接続を続ける");
    }
    fail_next(&world, "TestKey", "internal");
    assert!(b.test_key(&key('s')));
    // 3 回目: 今までと同じに、Local に切り替える
    assert!(!b.is_remote());
    assert!(log_has(&world, "lost"));
    assert!(log_has(
        &world,
        "error reply from the server (code: Internal)"
    ));
    let out = b.send_key(&key('s'));
    assert_eq!(out.committed.as_deref(), Some("ｓ"));
}

#[test]
fn a_normal_answer_resets_the_count_of_server_errors() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "internal");
    b.send_key(&key('s'));
    assert_eq!(b.server_errors, 1);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("さ", "input"));
    b.send_key(&key('a'));
    assert_eq!(b.server_errors, 0);
}

// ---- 決まったモードにするキー(ひらがな・英数)-----------------------------------------

#[test]
fn the_hiragana_key_turns_japanese_on_and_does_nothing_when_it_is_on() {
    let world = new_world();
    world.borrow_mut().create_mode = "direct";
    let mut b = backend(&world);
    world.borrow_mut().outputs.push_back(mode_out("hiragana"));
    let out = b
        .send_mode_key(Mode::Hiragana)
        .expect("英語なので、切り替える");
    assert_eq!(out.mode, Some(Mode::Hiragana));
    assert_eq!(b.mode(), Mode::Hiragana);
    assert_eq!(
        world.borrow().send_params.last().unwrap()["key"]["kind"],
        "toggle_mode"
    );
    // もう一度押しても、英語に戻らない
    let sent = world.borrow().send_params.len();
    assert!(b.send_mode_key(Mode::Hiragana).is_none());
    assert_eq!(world.borrow().send_params.len(), sent);
    assert_eq!(b.mode(), Mode::Hiragana);
    assert!(b.take_mode_popup().is_none());
}

#[test]
fn the_eisu_key_turns_japanese_off_and_does_nothing_when_it_is_off() {
    let world = new_world();
    let mut b = backend(&world);
    world.borrow_mut().outputs.push_back(mode_out("direct"));
    let out = b
        .send_mode_key(Mode::Direct)
        .expect("日本語なので、切り替える");
    assert_eq!(out.mode, Some(Mode::Direct));
    assert!(b.send_mode_key(Mode::Direct).is_none());
    assert_eq!(b.mode(), Mode::Direct);
}

#[test]
fn the_mode_is_compared_after_connecting() {
    // 組み込みの一覧では英語のアプリでも、利用者の一覧(サーバー)で日本語なら、ひらがなキーは何もしない
    // (つなぐ前のモードで比べると、切り替えて、英語にしてしまう)
    let world = new_world();
    let mut b = backend_for(&world, "exe:code");
    b.activate();
    assert_eq!(b.mode(), Mode::Direct);
    assert!(b.send_mode_key(Mode::Hiragana).is_none());
    assert_eq!(b.mode(), Mode::Hiragana);
    assert!(!calls(&world).contains(&"SendKey".to_string()));
}

#[test]
fn the_hiragana_key_while_composing_keeps_the_input() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    assert!(b.send_mode_key(Mode::Hiragana).is_none());
    assert!(b.is_composing());
}

#[test]
fn the_eisu_key_while_composing_commits_and_turns_japanese_off() {
    let world = new_world();
    let mut b = backend(&world);
    world
        .borrow_mut()
        .outputs
        .push_back(preedit_out("か", "input"));
    b.send_key(&key('k'));
    world.borrow_mut().outputs.push_back(json!({
        "consumed": true, "committed": "か", "preedit": null, "mode": "direct"
    }));
    let out = b.send_mode_key(Mode::Direct).unwrap();
    assert_eq!(out.committed.as_deref(), Some("か"));
    assert_eq!(b.mode(), Mode::Direct);
    assert!(!b.is_composing());
}

#[test]
fn without_a_server_the_mode_keys_work_locally() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    let out = b.send_mode_key(Mode::Direct).unwrap();
    assert_eq!(out.mode, Some(Mode::Direct));
    assert!(b.send_mode_key(Mode::Direct).is_none());
    let out = b.send_mode_key(Mode::Hiragana).unwrap();
    assert_eq!(out.mode, Some(Mode::Hiragana));
}

// ---- 割り当てを変えられるキー(変換・無変換・Ctrl+Space)-----------------------------------

fn ctrl_space() -> KeyEvent {
    KeyEvent::with(
        Key::Space,
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    )
}

fn mode_out_with_popup(mode: &str) -> Value {
    let mut out = mode_out(mode);
    out["mode_popup"] = serde_json::to_value(ime::WindowLook::default()).unwrap();
    out
}

#[test]
fn assignable_keys_are_always_asked_of_the_server() {
    for mode in ["hiragana", "direct"] {
        for event in [
            KeyEvent::new(Key::Henkan),
            KeyEvent::new(Key::Muhenkan),
            ctrl_space(),
        ] {
            let world = new_world();
            world.borrow_mut().create_mode = mode;
            let mut b = backend(&world);
            assert!(b.test_key(&event), "{mode} {event:?}");
            assert_eq!(calls(&world), ["Hello", "CreateSession", "TestKey"]);
            // 設定が「アプリに渡す」なら、サーバーが「受け取らない」と答える
            world.borrow_mut().eat = false;
            assert!(!b.test_key(&event), "{mode} {event:?}");
        }
    }
}

#[test]
fn other_keys_in_direct_mode_are_still_not_asked() {
    let world = new_world();
    world.borrow_mut().create_mode = "direct";
    let mut b = backend(&world);
    b.test_key(&key('a'));
    let before = calls(&world).len();
    let shift_henkan = KeyEvent::with(
        Key::Henkan,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    for event in [key('a'), KeyEvent::new(Key::Enter), shift_henkan] {
        assert!(!b.test_key(&event), "{event:?}");
    }
    assert_eq!(calls(&world).len(), before);
}

#[test]
fn a_mode_change_by_an_assigned_key_shows_the_popup_and_is_kept() {
    let world = new_world();
    let mut b = backend(&world);
    let henkan = KeyEvent::new(Key::Henkan);
    let muhenkan = KeyEvent::new(Key::Muhenkan);
    world
        .borrow_mut()
        .outputs
        .push_back(mode_out_with_popup("direct"));
    b.send_key(&muhenkan);
    assert_eq!(b.take_mode_popup().map(|(m, _)| m), Some(Mode::Direct));
    assert_eq!(b.mode(), Mode::Direct);
    // すでに英語: 知らせは出さない
    world.borrow_mut().outputs.push_back(mode_out("direct"));
    b.send_key(&muhenkan);
    assert!(b.take_mode_popup().is_none());
    // つなぎ直しても、利用者のモードに合わせる
    assert!(b.user_toggled);
    // 知らせの見た目は、モードが変わらなかった答えでは消えない
    assert!(b.popup_look.is_some());
    // 設定で知らせがオフなら、出さない
    world.borrow_mut().outputs.push_back(mode_out("hiragana"));
    b.send_key(&henkan);
    assert_eq!(b.mode(), Mode::Hiragana);
    assert!(b.take_mode_popup().is_none());
}

#[test]
fn without_a_server_the_assignable_keys_use_the_defaults() {
    let world = new_world();
    world.borrow_mut().reachable = false;
    let mut b = backend(&world);
    let henkan = KeyEvent::new(Key::Henkan);
    let muhenkan = KeyEvent::new(Key::Muhenkan);
    assert!(b.test_key(&muhenkan));
    b.send_key(&muhenkan);
    assert_eq!(b.mode(), Mode::Direct);
    assert!(!b.test_key(&ctrl_space()));
    assert!(b.test_key(&henkan));
    b.send_key(&henkan);
    assert_eq!(b.mode(), Mode::Hiragana);
    // 入力中の無変換は、サーバーがなくてもカタカナになる
    b.send_key(&key('k'));
    b.send_key(&key('a'));
    assert!(b.test_key(&muhenkan));
    let out = b.send_key(&muhenkan);
    assert_eq!(out.preedit.unwrap().text, "カ");
    assert_eq!(b.mode(), Mode::Hiragana);
}

#[test]
fn a_server_error_on_muhenkan_commits_but_does_not_switch_the_mode() {
    let world = new_world();
    let mut b = composing_ka(&world);
    fail_next(&world, "SendKey", "internal");
    let out = b.send_key(&KeyEvent::new(Key::Muhenkan));
    assert_eq!(out.committed.as_deref(), Some("か"));
    // 空のサーバーに送り直すと、英語になってしまうので、送り直さない
    assert_eq!(last_calls(&world, 2), ["SendKey", "Reset"]);
    assert_eq!(b.mode(), Mode::Hiragana);
}
