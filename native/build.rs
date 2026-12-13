fn main() {
    println!("cargo:rerun-if-changed=statvfs.c");
    if std::env::var_os("CARGO_CFG_UNIX").is_some() {
        cc::Build::new()
            .file("statvfs.c")
            .std("c99")
            .compile("rvstat");
    }
}
