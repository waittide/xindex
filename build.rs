use std::{env, path::PathBuf, process::Command};

fn main() {
    for path in [
        "web/src",
        "web/public",
        "web/index.html",
        "web/package.json",
        "web/bun.lock",
        "web/tsconfig.json",
        "web/tsconfig.app.json",
        "web/tsconfig.node.json",
        "web/vite.config.ts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }

    let frontend_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("web");
    let status = Command::new("bun")
        .args(["run", "build"])
        .current_dir(&frontend_dir)
        .status()
        .unwrap_or_else(|error| {
            panic!(
                "failed to start the frontend build in {}: {error}",
                frontend_dir.display()
            )
        });
    assert!(status.success(), "frontend build failed with {status}");
}
