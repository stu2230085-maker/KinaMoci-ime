//! kinamoci-ctl: サーバーの状態を見る・止める、コンソール用のコマンド。使い方と終了コードは、`kinamoci_server::ctl`。

#[cfg(any(windows, unix))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(kinamoci_server::ctl::run(&args));
}

#[cfg(not(any(windows, unix)))]
fn main() {
    eprintln!("kinamoci-ctl は、この OS にまだ対応していません");
    std::process::exit(1);
}
