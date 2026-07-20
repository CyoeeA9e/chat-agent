use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

fn main() {
    let client_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("client crate must live under client/src-tauri");

    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("index.html").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("package.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("pnpm-lock.yaml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("tsconfig.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("vite.config.ts").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        client_dir.join("src").display()
    );

    build_frontend_if_needed(client_dir);
    tauri_build::build()
}

fn build_frontend_if_needed(client_dir: &Path) {
    let dist_index = client_dir.join("dist").join("index.html");

    if !frontend_is_fresh(client_dir, &dist_index) {
        let status = Command::new("pnpm")
            .arg("build")
            .current_dir(client_dir)
            .status()
            .expect("failed to run `pnpm build` for the client frontend");

        if !status.success() {
            panic!("`pnpm build` failed with {status}");
        }
    }
}

fn frontend_is_fresh(client_dir: &Path, dist_index: &Path) -> bool {
    let Ok(dist_modified) = modified_at(dist_index) else {
        return false;
    };

    let roots = [
        client_dir.join("index.html"),
        client_dir.join("package.json"),
        client_dir.join("pnpm-lock.yaml"),
        client_dir.join("tsconfig.json"),
        client_dir.join("vite.config.ts"),
        client_dir.join("src"),
    ];

    roots
        .iter()
        .filter_map(|path| newest_modified_at(path))
        .all(|modified| modified <= dist_modified)
}

fn newest_modified_at(path: &Path) -> Option<SystemTime> {
    if path.is_dir() {
        let mut newest = modified_at(path).ok();
        for entry in fs::read_dir(path).ok()? {
            let entry = entry.ok()?;
            let child_newest = newest_modified_at(&entry.path());
            newest = match (newest, child_newest) {
                (Some(left), Some(right)) => Some(left.max(right)),
                (None, Some(right)) => Some(right),
                (Some(left), None) => Some(left),
                (None, None) => None,
            };
        }
        newest
    } else {
        modified_at(path).ok()
    }
}

fn modified_at(path: &Path) -> std::io::Result<SystemTime> {
    fs::metadata(PathBuf::from(path))?.modified()
}
