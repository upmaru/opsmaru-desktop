fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/spawn.c");
        cc::Build::new().file("src/spawn.c").compile("macus_spawn");
    }
}
