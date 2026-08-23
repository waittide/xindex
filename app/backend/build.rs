use std::{env, path::PathBuf, process::Command};

fn main() {
    for path in [
        "../frontend/src",
        "../frontend/index.html",
        "../frontend/package.json",
        "../frontend/bun.lock",
        "../frontend/tsconfig.json",
        "../frontend/tsconfig.app.json",
        "../frontend/vite.config.ts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }

    let frontend_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../frontend");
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
