use std::path::Path;

fn main() {
    pk_build::exe();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    pk_build::resources(&pk_build::Resources {
        icon: Some(&dir.join("assets/pulse.ico")),
        manifest: Some(&dir.join("app.manifest")),
        description: "Pulse",
        file_name: "Pulse.exe",
    });
}
