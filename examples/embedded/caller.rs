include!("host.rs");
include!("motion.rs");

fn main() {
    rustv::rv_main().expect("motion");
}
