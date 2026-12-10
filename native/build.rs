fn main() {
    println!("cargo:rerun-if-changed=statvfs.c");
    cc::Build::new().file("statvfs.c").std("c99").compile("rvstat");
}
