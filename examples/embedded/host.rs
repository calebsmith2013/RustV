// This file can be included by the native driver or by a Rust application.
mod host {
    pub fn rv_delta() -> f32 {
        0.25
    }
}

#[test]
fn fixed_step() {
    use crate::rustv::{lantern::rv_Vec3, rv_Body, rv_step};
    let body = rv_Body(rv_Vec3(1., 5., 0.), rv_Vec3(4., 0., 0.));
    let next = rv_step(body, host::rv_delta());
    assert_eq!(next.p_position, rv_Vec3(2., 5., 0.));
    assert_eq!(body.p_position.p_x, 1.);
}
