use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=XINDEX_SKIP_WEB_BUILD");
    for path in [
        "web/src",
        "web/public",
        "web/index.html",
        "web/package.json",
        "web/pnpm-lock.yaml",
        "web/tsconfig.json",
        "web/tsconfig.app.json",
        "web/tsconfig.node.json",
        "web/vite.config.ts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }

    if env::var_os("XINDEX_SKIP_WEB_BUILD").is_some() {
        return;
    }

    let frontend_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("web");
    let status = Command::new("pnpm")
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
