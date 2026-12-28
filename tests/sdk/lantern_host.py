"""Exercise native host linking, transform semantics and source invalidation."""
from pathlib import Path
import subprocess
import sys
import tempfile


HOST = r"""
#[cfg(not(rustv_host))]
compile_error!("missing RustV host cfg");
mod host {
    pub fn rv_ground(height: f32, _pos: crate::rustv::lantern::rv_Vec3) -> f32 { height }
    pub fn rv_setting() -> u64 {
        assert_eq!(env!("RUSTV_LANTERN_REVISION"), "__ENGINE__");
        assert!(cfg!(rustv_lantern_revision = "__ENGINE__"));
        __READ_ENDPOINT__
        let request = rustv_modules::http::rv_request("GET".into(), endpoint.to_string());
        let call = rustv_std::block_on(request).unwrap();
        rustv_std::block_on(rustv_modules::http::rv_set_header(
            call, "x-fixture".into(), "yes".into()
        )).unwrap();
        let capture = lantern_engine::FrameCapture::from_rgba(1, 1, vec![7, 9, 11, 13]).unwrap();
        let file = capture.encode_png().unwrap();
        let image = lantern_engine::TextureAsset::from_embedded_png(&file).unwrap();
        assert_eq!((image.width, image.height), (1, 1));
        assert_eq!(image.pixels, [lantern_engine::Color::rgb(7, 9, 11)]);
        assert_eq!(image.alpha, [13]);
        __READ_SETTING__
    }
}
#[test]
fn callback() {
    assert_eq!(rustv::rv_main(), Ok(host::rv_setting()));
    let mut input = lantern_engine::Input::default();
    input.set_key_down(lantern_engine::Key::W, true);
    input.mouse_dx = 5.0;
    input.mouse_dy = -2.0;
    assert!(rustv::rv_controls(&input));
    input.set_key_down(lantern_engine::Key::W, false);
    assert!(!rustv::rv_controls(&input));
    let mut frame = lantern_engine::Frame::new(96, 72);
    frame.set_logical_extent(48, 36);
    let mut expected = lantern_engine::Frame::new(96, 72);
    expected.set_logical_extent(48, 36);
    use lantern_engine::{Color, FrameBlend};
    let white = Color::WHITE;
    let red = Color::rgb(255, 0, 0);
    for target in [&mut frame, &mut expected] {
        target.push_clip_rect(2, 2, 44, 32);
    }
    assert!(rustv::engine::with_canvas(&mut frame, rustv::rv_paint));
    expected.clear_transparent();
    expected.clear(Color::BLACK);
    expected.vertical_gradient_rect(0, 0, 48, 36, red, white);
    expected.set(2, 5, red);
    expected.blend(3, 5, red, 255);
    expected.rect(2, 8, 6, 8, white);
    expected.rect_outline(2, 8, 6, 8, red);
    expected.rounded_rect(12, 1, 10, 12, 2, red);
    expected.blend_rounded_rect(13, 1, 10, 15, 2, FrameBlend::new(white, 159));
    expected.line(-1, 2, 24, 14, white);
    expected.line_thick(4, 10, 43, 20, 1.5, red);
    expected.filled_circle(38, 10, 4.0, red);
    expected.circle_outline(38, 10, 4.0, 1.0, white);
    expected.filled_triangle((33, 22), (23, 11), (12, 18), red);
    lantern_engine::draw_text_scaled(&mut expected, 3, 24, 1, "LANE", white);
    let a = expected.push_clip_rect(32, 22, 8, 8);
    let b = expected.push_clip_rect(28, 26, 16, 10);
    expected.rect(0, 0, 48, 36, white);
    expected.restore_clip(b);
    expected.rect(0, 0, 38, 25, red);
    expected.restore_clip(a);
    // The callback left the first clip open. Its scope has ended and the
    // original host clipping rectangle must still constrain both lines.
    for target in [&mut frame, &mut expected] {
        target.line(0, 20, 47, 20, white);
    }
    assert_eq!(frame.pixels(), expected.pixels());
}
"""
SOURCE = """
use lantern engine;
use std math;
use std text;
use host;

copy struct Pose(engine.Mat4 model, engine.Quat orientation);

fn clipped(engine.Canvas canvas, engine.Color ink) {
    engine.push_clip(canvas, 28i64, 26i64, 16i64, 10i64);
    engine.rect(canvas, 0i64, 0i64, engine.canvas_width(canvas), engine.canvas_height(canvas), ink);
    engine.pop_clip(canvas);
}

fn paint(engine.Canvas canvas) -> bool {
    if engine.canvas_width(canvas) != 48i64 || engine.canvas_height(canvas) != 36i64 ||
       engine.pop_clip(canvas) { return false; }
    let red = engine.rgb24(0xff0000);
    let white = engine.rgb24(0xffffff);
    engine.clear_transparent(canvas);
    engine.clear(canvas, engine.rgb24(0));
    engine.vertical_gradient(canvas, 0i64, 0i64, 48i64, 36i64, red, white);
    engine.set(canvas, 2i64, 5i64, red);
    engine.blend(canvas, 3i64, 5i64, red, 257);
    engine.rect(canvas, 2i64, 8i64, 6i64, 8i64, white);
    engine.rect_outline(canvas, 2i64, 8i64, 6i64, 8i64, red);
    engine.rounded_rect(canvas, 12i64, 1i64, 10i64, 12i64, 2i64, red);
    engine.blend_rounded_rect(canvas, 13i64, 1i64, 10i64, 15i64, 2i64, white, 159);
    engine.line(canvas, -1i64, 2i64, 24i64, 14i64, white);
    engine.line_thick(canvas, 4i64, 10i64, 43i64, 20i64, 1.5, red);
    engine.circle(canvas, 38i64, 10i64, 4.0, red);
    engine.circle_outline(canvas, 38i64, 10i64, 4.0, 1.0, white);
    engine.triangle(canvas, 33i64, 22i64, 23i64, 11i64, 12i64, 18i64, red);
    let ok(caption) = text.fixed(math.widen(8.75), 1) else { return false; };
    if caption != "8.8" { return false; }
    let size = engine.measure("LANE", 1i64);
    if size.width <= 0i64 || size.height <= 0i64 { return false; }
    engine.label(canvas, 3i64, 24i64, 1i64, text.upper("lane"), white);
    engine.push_clip(canvas, 32i64, 22i64, 8i64, 8i64);
    clipped(canvas, white);
    engine.rect(canvas, 0i64, 0i64, 38i64, 25i64, red);
    engine.line(canvas, -9223372036854775808i64, 4i64, 1i64, 2i64, white);
    return true;
}

fn stick(engine.GamepadAxis axis) -> bool {
    return match axis {
        engine.GamepadAxis::LeftX | engine.GamepadAxis::LeftY { true }
        _ { false }
    };
}

fn controls(engine.Input input) -> bool {
    return engine.down(input, engine.Key::W) && !engine.pressed(input, engine.Key::Escape)
        && !engine.gamepad_connected(input) && !engine.gamepad_pressed(input, engine.GamepadButton::South)
        && engine.gamepad_axis(input, engine.GamepadAxis::LeftY) == 0.0
        && !engine.mouse_down(input, engine.MouseButton::Left)
        && engine.mouse_delta(input) == lantern.Vec2(5.0, -2.0)
        && engine.text_input(input) == "" && stick(engine.GamepadAxis::LeftX)
        && !stick(engine.GamepadAxis::RightY);
}

fn wall(f32 height, lantern.Vec3 point) -> bool {
    return point.z < -0.01;
}

fn main() -> result<int> {
    let tint = engine.rgb(300, 128, 64);
    if engine.red(tint) != 255 || engine.green(tint) != 128 || engine.blue(tint) != 64 ||
       engine.pixel(tint) != 0xff8040 || engine.rgb24(0x11ff8040) != tint ||
       engine.mix(tint, engine.rgb24(0), 0.5) != engine.rgb(127, 64, 32) ||
       engine.multiply(tint, engine.rgb(0, 255, 255)) != engine.rgb(0, 128, 64) ||
       engine.shade(tint, 2.0) != engine.rgb(255, 255, 128) {
        return err("color operations");
    }
    let axis = lantern.Vec3(0.0, 0.0, 1.0);
    let rot = engine.axis_angle(axis, math.pi() * 0.5);
    let q = engine.slerp(rot, rot, 0.25);
    let pos = lantern.Vec3(1.0, 2.0, 3.0);
    let scale = lantern.Vec3(2.0, 3.0, 4.0);
    let pose = Pose(engine.transform(pos, q, scale), q);
    let t = engine.compose(engine.translation(pos), engine.compose(engine.rotation(q), engine.scale(scale)));
    let v = lantern.Vec3(1.0, 0.0, 0.0);
    let dest = lantern.Vec3(1.0, 4.0, 3.0);
    if lantern.distance3(engine.transform_point(t, v), dest) > 0.00001 ||
       lantern.distance3(engine.transform_point(pose.model, v), dest) > 0.00001 {
        return err("model composition");
    }
    let x = engine.transform_vector(t, v);
    let n = engine.transform_normal(t, axis);
    if math.abs(lantern.dot3(n, x)) > 0.00001 ||
       lantern.distance3(n, axis) > 0.00001 ||
       lantern.distance3(engine.unit3(x), lantern.Vec3(0.0, 1.0, 0.0)) > 0.00001 {
        return err("direction or normal");
    }
    let camera = engine.camera(pos, 0.0, 0.0, math.radians(60.0), 0.1, 80.0);
    let size = lantern.Vec2(640.0, 360.0);
    let center = lantern.scale(size, 0.5);
    let some(ray) = engine.screen_ray(camera, center, size) else { return err("ray"); };
    let vp = engine.view_projection(camera, size.x / size.y);
    let ahead = engine.ray_at(ray, 4.0);
    let some(hud) = engine.project(vp, ahead, size) else { return err("projection"); };
    let some(edge) = engine.project(vp, lantern.Vec3(100.0, 2.0, 1.0), size)
        else { return err("off-screen indicator"); };
    if hud.pixel != center || !hud.inside || hud.depth <= 0.0 || hud.depth >= 1.0 ||
       edge.inside || edge.pixel.x <= size.x ||
       engine.project(vp, lantern.add3(pos, axis), size) != none() ||
       engine.project(vp, ahead, lantern.Vec2(-1.0, 0.0)) != none() ||
       engine.view(camera) != engine.look_at(pos, ahead, lantern.Vec3(0.0, 1.0, 0.0)) {
        return err("camera projection or visibility");
    }
    let zero = lantern.Vec3(0.0, 0.0, 0.0);
    let extent = lantern.Vec3(2.0, 2.0, 2.0);
    let local = engine.centered_bounds(zero, extent);
    let placed = engine.transform_bounds(local, engine.translation(ahead));
    let minimum = lantern.Vec3(0.0, 1.0, -2.0);
    let maximum = lantern.Vec3(2.0, 3.0, 0.0);
    if engine.bounds(minimum, maximum) != placed ||
       engine.bounds_min(placed) != minimum || engine.bounds_max(placed) != maximum ||
       engine.bounds_center(placed) != ahead || engine.bounds_size(placed) != extent ||
       !engine.contains(placed, ahead) || !engine.intersects(local, placed) ||
       !engine.contains(engine.bounds_union(placed, local), zero) ||
       engine.ray_distance(ray, placed, 3.5) != some(3.0) ||
       engine.ray_distance(ray, placed, 1.0) != none() ||
       engine.ray_distance(ray, placed, -1.0) != none() {
        return err("ray or bounds");
    }
    let scene = engine.frustum(vp);
    if !engine.visible(scene, placed) ||
       !engine.visible_instance(scene, local, engine.translation(ahead)) ||
       engine.visible_instance(scene, local, engine.translation(lantern.Vec3(0.0, 0.0, 10.0))) {
        return err("frustum");
    }
    let some(plan) = engine.orthographic(-2.0, 2.0, -1.0, 1.0, 1.0, 3.0)
        else { return err("orthographic"); };
    let some(tl) = engine.project(plan, lantern.Vec3(-2.0, 1.0, -2.0), size)
        else { return err("orthographic corner"); };
    if tl.pixel != lantern.Vec2(0.0, 0.0) || !tl.inside || tl.depth != 0.0 ||
       engine.orthographic(2.0, 2.0, -1.0, 1.0, 1.0, 3.0) != none() ||
       engine.euler_transform(pos, zero, scale) != engine.compose(engine.translation(pos), engine.scale(scale)) {
        return err("orthographic or Euler transform");
    }
    if ray.origin != pos || ray.direction != engine.forward(camera) ||
       ray.direction != lantern.Vec3(0.0, 0.0, -1.0) || engine.right(camera) != v ||
       engine.up(camera) != lantern.Vec3(0.0, 1.0, 0.0) ||
       engine.screen_ray(camera, center, lantern.Vec2(0.0, 1.0)) != none() {
        return err("camera basis");
    }
    let look = engine.look(camera, lantern.Vec2(1.0, 10.0), 0.5);
    let turned = engine.compose(engine.projection(look, 1.5), engine.view(look));
    if look.pitch != -1.5 || look.yaw != 0.5 || turned != engine.view_projection(look, 1.5) {
        return err("mouse look or projection");
    }
    let state = engine.controller(engine.default_camera());
    let stick = lantern.Vec2(0.0, 1.0);
    let walk = engine.move(2.0, state, 0.1, stick, false, false, host.ground, wall);
    if !walk.grounded || walk.camera.position != lantern.Vec3(0.0, 2.0 + walk.eye_height, 0.0) {
        return err("floor and wall");
    }
    let jump = engine.move(2.0, walk, 0.1, lantern.Vec2(1.0, 0.0), true, true, host.ground, wall);
    if jump.grounded || jump.velocity.y <= 0.0 || jump.camera.position.x <= 0.0 ||
       jump.camera.position.y <= walk.camera.position.y {
        return err("jump");
    }
    return ok(host.setting());
}
"""

# Exercise the same host boundary, drawing and source invalidation in
# both kits. Only the compatibility build exports the Serde crates.
SERDE_SETTING = r"""
        use serde::{Serialize, Deserialize};
        #[derive(Deserialize, Serialize)]
        struct Config { value: u64 }
        let raw: &serde_json::value::RawValue =
            serde_json::from_str(include_str!("settings.json")).unwrap();
        let config: Config = serde_json::from_str(raw.get()).unwrap();
        assert!(serde_json::to_string(&config).unwrap().contains("value"));
        config.value
"""
ENGINE_SETTING = r"""
        use lantern_engine::json;
        let config: json::Value = json::from_str(include_str!("settings.json")).unwrap();
        assert!(json::to_string(&config).unwrap().contains("value"));
        config.get("value").unwrap().as_u64().unwrap()
"""
HOST_ENDPOINT = r"""
        let endpoint = url::Url::parse("http://127.0.0.1:1/fixture").unwrap();
        assert_eq!(endpoint.path(), "/fixture");
        let base: url::Url = "HTTPS://me:pw@Bücher.example:443/a/b?#".parse().unwrap();
        assert_eq!(base.scheme(), "https");
        assert!(base.is_special() && base.has_host() && base.has_authority());
        assert_eq!(base.authority(), "me:pw@xn--bcher-kva.example");
        assert_eq!((base.username(), base.password()), ("me", Some("pw")));
        assert_eq!(base.domain(), Some("xn--bcher-kva.example"));
        assert_eq!(base.host(), Some(url::Host::Domain("xn--bcher-kva.example")));
        assert_eq!((base.port(), base.port_or_known_default()), (None, Some(443)));
        assert_eq!((base.query(), base.fragment()), (Some(""), Some("")));
        let mut next = base.join("../next item").unwrap();
        assert_eq!(next.path_segments().unwrap().collect::<Vec<_>>(), ["next%20item"]);
        next.set_query(Some("item=雪 #"));
        next.set_fragment(Some("here"));
        assert_eq!(next.as_str(), "https://me:pw@xn--bcher-kva.example/next%20item?item=%E9%9B%AA%20%23#here");
        next.set_query(None);
        next.set_fragment(None);
        assert_eq!(next, base.join("/next%20item").unwrap());
        assert_eq!(endpoint.host(), Some(url::Host::Ipv4(std::net::Ipv4Addr::LOCALHOST)));
        let v6 = url::Url::parse("http://[::1]:9010/").unwrap();
        assert_eq!(v6.host(), Some(url::Host::Ipv6(std::net::Ipv6Addr::LOCALHOST)));
        assert_eq!(v6.host_str(), Some("[::1]"));
        assert_eq!(v6.port(), Some(9010));
        let mapped = url::Url::parse("https://[::ffff:127.0.0.1]").unwrap();
        assert_eq!(mapped.host().unwrap().to_string(), "[::ffff:7f00:1]");
        let custom = url::Url::parse("example://127.0.0.1").unwrap();
        assert_eq!(custom.domain(), Some("127.0.0.1"));
        assert!(custom.path_segments().is_none());
        assert_eq!(url::Url::parse("/a").unwrap_err(), url::ParseError::RelativeUrlWithoutBase);
        assert_eq!(url::Url::parse("https://h:65536").unwrap_err(), url::ParseError::InvalidPort);
        assert!(url::Url::parse("data:,demo").unwrap().cannot_be_a_base());
"""
COMMAND_ENDPOINT = r"""
        let parsed = rustv_std::block_on(rustv_modules::url::rv_parse(
            "http://127.0.0.1:1/fixture".into())).unwrap();
        let endpoint = rustv_std::block_on(rustv_modules::url::rv_text(parsed));
        assert_eq!(endpoint, "http://127.0.0.1:1/fixture");
"""
sdk = Path(sys.argv[1]).resolve()
driver = sdk / "rustv1"
manifest = sdk / "packages/host-libraries.txt"
command = (sdk / "standalone.modules").is_file()
direct = command or (manifest.is_file() and manifest.read_text().splitlines()[0] == "records direct")
HOST = HOST.replace("__READ_ENDPOINT__", COMMAND_ENDPOINT if command else HOST_ENDPOINT)
HOST = HOST.replace("__READ_SETTING__", ENGINE_SETTING if direct else SERDE_SETTING)
with tempfile.TemporaryDirectory(prefix="Lantern host ") as temp:
    work = Path(temp)
    isolated = {"HOME": temp, "PATH": "", "CARGO_HOME": temp, "CARGO_NET_OFFLINE": "true"}
    env = isolated if (sdk / "backend").is_dir() else None
    revision = (sdk / "lantern-engine/REVISION").read_text().strip()
    (work / "lib.rs").write_text(HOST.replace("__ENGINE__", revision))
    (work / "main.rv").write_text(SOURCE)
    binary = work / "game"
    for value in [7, 14]:
        (work / "settings.json").write_text('{"value": %d}' % value)
        subprocess.run([driver, "build", "-O", "--lantern-host", "lib.rs", "main.rv", "-o", binary],
                       check=True, cwd=work, env=env, timeout=120)
        run = subprocess.run([binary], cwd=work, env=isolated, timeout=15, capture_output=True)
        assert run.returncode == value and run.stderr == b"", run
    subprocess.run([driver, "build", "--lantern-host", "lib.rs", "--test", "main.rv", "-o", binary],
                   check=True, cwd=work, env=env, timeout=120)
    report = subprocess.check_output([binary], cwd=work, env=isolated, timeout=15)
    assert b"1 passed" in report, report
    if env:
        original = binary.stat()
        (work / "settings.json").unlink()
        failure = subprocess.run([driver, "build", "--lantern-host", "lib.rs", "main.rv", "-o", binary],
                                 cwd=work, env=env, capture_output=True, timeout=120)
        assert failure.returncode and b"settings.json" in failure.stderr, failure
        assert binary.stat().st_ino == original.st_ino
        assert b"1 passed" in subprocess.check_output([binary], cwd=work, env=isolated, timeout=15)
    example = (sdk if (sdk / "backend").is_dir() else Path(__file__).resolve().parents[2]) / "examples/embedded"
    for arguments in [[], ["--test"]]:
        subprocess.run([driver, "build", "--lantern-host", example / "host.rv", *arguments,
                        example / "motion.rv", "-o", binary], cwd=work, env=env, check=True, timeout=120)
        output = subprocess.check_output([binary], cwd=work, env=isolated, timeout=15)
        assert (b"1 passed" in output if arguments else output == b"2.0\n"), output
    print("Native host, asset reload, transforms, camera and movement callbacks passed")
