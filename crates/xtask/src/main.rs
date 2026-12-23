//! Outil de construction : `cargo xtask run` suffit pour compiler et jouer.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{exit, Command},
};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("web") => web(),
        Some("build") => {
            web();
            server(&["build", "--release"], &[]);
            println!("\nExécutable prêt : target/release/volcano");
        }
        Some("run") => {
            web();
            server(&["run", "--release"], &args[1..]);
        }
        _ => {
            eprintln!("Usage :\n  cargo xtask run [--port 8080]   compile tout et lance le serveur\n  cargo xtask build               produit target/release/volcano\n  cargo xtask web                 ne compile que le site (web/dist)");
            exit(2);
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

fn cargo(args: &[&str]) {
    let ok = Command::new(env::var("CARGO").unwrap_or("cargo".into())).current_dir(root()).args(args).status().is_ok_and(|s| s.success());
    if !ok {
        exit(1);
    }
}

fn server(cmd: &[&str], rest: &[String]) {
    let mut a = cmd.to_vec();
    a.extend(["-p", "server"]);
    if !rest.is_empty() {
        a.push("--");
        a.extend(rest.iter().map(String::as_str));
    }
    cargo(&a);
}

fn web() {
    let target = "wasm32-unknown-unknown";
    let sysroot = Command::new("rustc").args(["--print", "sysroot"]).output().expect("rustc introuvable").stdout;
    let lib = Path::new(String::from_utf8_lossy(&sysroot).trim()).join("lib/rustlib").join(target);
    if !lib.exists() {
        eprintln!("La cible Wasm manque à ce compilateur. Installe-la avec :\n  rustup target add {target}");
        exit(1);
    }
    cargo(&["build", "-p", "client", "--profile", "wasm", "--target", target]);

    let (src, dist) = (root().join("web"), root().join("web/dist"));
    let _ = fs::remove_dir_all(&dist);
    fs::create_dir_all(&dist).unwrap();
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(root().join("target").join(target).join("wasm/client.wasm"))
        .web(true)
        .unwrap()
        .typescript(false)
        .omit_default_module_path(false)
        .out_name("client")
        .generate(&dist)
        .expect("wasm-bindgen a échoué");
    for f in fs::read_dir(src).unwrap().flatten().filter(|f| f.path().is_file()) {
        fs::copy(f.path(), dist.join(f.file_name())).unwrap();
    }
    let size = fs::metadata(dist.join("client_bg.wasm")).unwrap().len();
    println!("Site prêt dans web/dist (Wasm : {} Ko)", size / 1024);
}
