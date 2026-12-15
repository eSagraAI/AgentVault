fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=../../assets/branding/agentvault.ico");

    #[cfg(target_os = "windows")]
    {
        embed_resource::compile(
            "app.rc",
            embed_resource::ParamsIncludeDirs(["../../assets/branding"]),
        )
        .manifest_optional()
        .expect("failed to embed the Windows application icon");
    }
}
