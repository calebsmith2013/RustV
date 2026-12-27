#![forbid(unsafe_code)]
// Generated code normally runs in a consumer of this crate. The volume
// helpers run here and use the same absolute path for contract probes.
#[cfg(feature = "contract-probes")]
extern crate self as rustv_std;

include!("../bootstrap/runtime.rs");
include!("../bootstrap/system.rs");
include!("../bootstrap/texture.rs");
include!("../bootstrap/inflate.rs");
include!("../bootstrap/png.rs");
include!("../bootstrap/json.rs");
include!("../bootstrap/glb.rs");

mod callbacks;
pub use callbacks::{RvAction, RvDirect, RvFunction};

#[cfg(unix)]
pub mod unix;

pub mod prelude;
pub mod test_clock {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_session.rs"));
}
pub mod trace;
