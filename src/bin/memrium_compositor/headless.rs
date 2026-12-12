//! Headless backend: the whole shell drawn offscreen, no window and no display needed. For screenshots in tests
//! (`--headless --shot out.png --after-ms 3000`), also when the desktop the nested window would need is not
//! on screen. Size: `MEMRIUM_HEADLESS_SIZE=1600x900`, scale: `MEMRIUM_HEADLESS_SCALE=1`, `MEMRIUM_GPU=low|high`: the
//! integrated GPU (as the session picks it) or the discrete one.

use crate::nested::{apply_test_hooks, capture};
use crate::state::{ClientState, State};
use crate::Args;
use memrium_de::renderer::Renderer;
use smithay::{reexports::wayland_server::{Display, ListeningSocket}, wayland::compositor::CompositorClientState};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn run(mut args: Args) {
    let size = std::env::var("MEMRIUM_HEADLESS_SIZE").ok().and_then(|v| v.split_once('x').map(|(w, h)| (w.parse().unwrap_or(1600u32), h.parse().unwrap_or(900u32)))).unwrap_or((1600, 900));
    let scale: f32 = std::env::var("MEMRIUM_HEADLESS_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let (mut w, mut h) = ((size.0 as f32 * scale) as u32, (size.1 as f32 * scale) as u32);

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: match std::env::var("MEMRIUM_GPU").as_deref() { Ok("low") => wgpu::PowerPreference::LowPower, Ok("high") => wgpu::PowerPreference::HighPerformance, _ => wgpu::PowerPreference::None }, ..Default::default() })).expect("no GPU adapter");
    eprintln!("adapter: {}", adapter.get_info().name);
    let (device, queue) = memrium_de::renderer::create_device(&adapter, &wgpu::DeviceDescriptor { required_features: if std::env::var_os("MEMRIUM_BENCH").is_some() { adapter.features() & wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() }, ..Default::default() }).expect("GPU device");
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = Renderer::new(device.clone(), queue, format, w, h, scale, crate::load_wallpaper(&args));

    if std::env::var_os("MEMRIUM_BENCH").is_some() && !renderer.enable_gpu_timer() {
        eprintln!("bench: this GPU has no timestamp queries");
    }
    let mut display: Display<State> = Display::new().unwrap();
    let dh = display.handle();
    let listener = ListeningSocket::bind_auto("memrium", 1..32).expect("could not create a wayland socket");
    let socket = listener.socket_name().unwrap().to_string_lossy().to_string();
    eprintln!("listening on WAYLAND_DISPLAY={socket}");
    let mut state = State::new(&dh, renderer, (w, h), scale);
    state.publish_cursor_env();
    crate::nested::nested_layout(&mut state, w, h, scale);
    state.socket = socket.clone();
    state.default_wallpaper = Some(std::path::PathBuf::from(crate::wallpaper_path(&args)));
    if let Some(id) = &args.live {
        let kind = if memrium_de::video::is_video(std::path::Path::new(id)) { memrium_de::theme::WallKind::Video } else { memrium_de::theme::WallKind::Live };
        state.theme.wallpaper = memrium_de::theme::WallpaperSpec { kind, path: id.clone() };
    }
    state.init_wallpaper();
    apply_test_hooks(&mut state, &mut args, &socket);
    state.allow_skip = true;
    state.persistent_target = true;
    let mut calloop: calloop::EventLoop<'static, State> = calloop::EventLoop::try_new().expect("event loop");
    state.init_dmabuf();
    state.init_syncobj(adapter.get_info().vendor);
    state.init_screencopy();
    state.start_notifications();
    state.tray.start();
    state.appmenu.start();
    state.settings_service.start();
    state.start_xwayland(calloop.handle());

    // test hook: `MEMRIUM_VMON=1` offers the phone's monitor here too (a program connects to its socket)
    let mut vmon = std::env::var_os("MEMRIUM_VMON").map(|_| crate::vmon::VMon::start());
    let real = [memrium_de::display::Placed { name: "main".into(), x: 0, y: 0, w, h, hz: 60, primary: true }];
    let mut target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("headless"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let (path, after) = args.shot.clone().unwrap_or_else(|| ("headless.png".into(), 3000));
    let mut last = Instant::now();
    // test hook: open Files part-way through, to catch the menu bar while its names glide
    let files_at: Option<u128> = std::env::var("MEMRIUM_TEST_FILES_AT").ok().and_then(|v| v.parse().ok());
    let mut files_opened = false;
    // test hook: the same for Settings (`MEMRIUM_TEST_SETTINGS_AT`)
    let settings_at: Option<u128> = std::env::var("MEMRIUM_TEST_SETTINGS_AT").ok().and_then(|v| v.parse().ok());
    // test hook: the volume indicator, as Settings' "Show the indicator" button shows it (`MEMRIUM_TEST_OSD_AT`)
    let mut osd_at: Option<u128> = std::env::var("MEMRIUM_TEST_OSD_AT").ok().and_then(|v| v.parse().ok());
    let mut settings_opened = false;
    // test hook: the launcher (`MEMRIUM_TEST_LAUNCHER_AT`)
    let launcher_at: Option<u128> = std::env::var("MEMRIUM_TEST_LAUNCHER_AT").ok().and_then(|v| v.parse().ok());
    let mut launcher_opened = false;
    // test hook: a bar action part-way through (`MEMRIUM_TEST_ACTION=audio`, at `MEMRIUM_TEST_ACTION_AT` ms)
    let action: Option<(u128, String)> = std::env::var("MEMRIUM_TEST_ACTION").ok().map(|a| (std::env::var("MEMRIUM_TEST_ACTION_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(500), a));
    let mut action_done = false;
    // test hook: scripted pointer input, `MEMRIUM_TEST_INPUT="2000:move 520,300;2100:down;2200:move 640,300;2300:up"`
    // (milliseconds since the start; desk N | swipe begin|dx|end | move x,y | rel dx,dy | down | up | rdown | rup | scroll dy | key enter|esc|backspace|delete|f2 | text abc |
    // snap file.png)
    let mut script: Vec<(u128, String)> = std::env::var("MEMRIUM_TEST_INPUT")
        .ok()
        .map(|v| v.split(';').filter_map(|step| step.trim().split_once(':').and_then(|(t, c)| Some((t.trim().parse().ok()?, c.trim().to_string())))).collect())
        .unwrap_or_default();
    script.sort_by_key(|s| s.0);
    let mut snap: Option<String> = None;
    script.reverse();
    // test hook: MEMRIUM_BENCH=1 times every frame that is drawn (CPU and GPU) and prints the figures at the end
    let bench = std::env::var_os("MEMRIUM_BENCH").is_some();
    let bench_from: u128 = std::env::var("MEMRIUM_BENCH_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut times: Vec<f32> = Vec::new();
    let mut cpus: Vec<f32> = Vec::new();
    // how much of the screen each benched frame redrew (kpx)
    let mut redrawn: Vec<f32> = Vec::new();
    let mut gpus: Vec<(f32, f32, f32)> = Vec::new();
    // what a pass of the loop costs on the CPU: (`update`, looking for something to draw when nothing changed), µs and count
    let mut passes = ([0.0f64; 2], [0u32; 2]);
    // demo recording (see record.rs): a virtual clock, one picture pair per frame
    let mut rec = crate::record::Recorder::from_env();
    let mut vt_ms: u128 = 0;
    // `glide x,y,ms`: the pointer travels there smoothly (from, to, started at, takes)
    let mut glide: Option<([f32; 2], [f32; 2], u128, u128)> = None;
    if rec.is_some() {
        state.allow_skip = false;
    }
    loop {
        let now_ms = if rec.is_some() { vt_ms } else { state.start.elapsed().as_millis() };
        // where a program that holds the pointer wants it (as the session does it)
        if let Some(w) = state.warp_to.take() {
            if state.pointer_locked() {
                state.mouse = w;
            } else {
                state.pointer_motion(w[0], w[1]);
            }
        }
        while script.last().is_some_and(|(at, _)| now_ms >= *at) {
            let (_, cmd) = script.pop().unwrap();
            let mut it = cmd.split_whitespace();
            match it.next() {
                Some("move") => {
                    if let Some((x, y)) = it.next().and_then(|c| c.split_once(',')) {
                        state.pointer_motion(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                    }
                }
                Some("down") => {
                    state.flush_relative();
                    state.pointer_button(0x110, true);
                    if let Some(r) = &mut rec {
                        r.down = true;
                        r.clicked = true;
                    }
                }
                Some("up") => {
                    state.pointer_button(0x110, false);
                    if let Some(r) = &mut rec {
                        r.down = false;
                    }
                }
                // `glide 900,500,800`: move the pointer there over that many milliseconds
                Some("glide") => {
                    let to = it.next().and_then(|c| c.split_once(',')).map(|(x, y)| [x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)]).unwrap_or(state.mouse);
                    let ms = it.next().and_then(|v| v.parse().ok()).unwrap_or(600u128).max(1);
                    glide = Some((state.mouse, to, now_ms, ms));
                }
                // `focus 960,540` / `focus off`: the recording camera looks there instead of at the pointer
                Some("focus") => {
                    if let Some(r) = &mut rec {
                        r.focus = it.next().and_then(|c| c.split_once(',')).map(|(x, y)| [x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)]);
                    }
                }
                // `zoom 2.2`: the recording camera holds this zoom (0 = follows the pointer by itself)
                Some("zoom") => {
                    if let Some(r) = &mut rec {
                        r.zoom_override = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    }
                }
                // `livetext`: the Copilot key (Live Text over the frozen screen); `selectall`: Ctrl+A in it
                Some("livetext") => state.begin_live_text(),
                Some("dictate") => state.toggle_dictation(),
                Some("clipboard") => {
                    let x = state.size[0] / 2.0;
                    state.toggle_card(crate::popup::PopKind::Clipboard, None, x);
                }
                Some("selectall") => {
                    state.live_text_key(true, smithay::input::keyboard::Keysym::a);
                }
                // `hibernate` / `wake`: the front program, as the Dock's menu does it
                Some(c @ ("hibernate" | "wake")) => {
                    if let Some(key) = state.wins.iter().rev().find(|w| w.mapped && !w.or).map(|w| state.key_of(w)) {
                        if c == "wake" {
                            state.wake_app(&key);
                            state.apply_focus();
                        } else {
                            state.hibernate(&key);
                        }
                    }
                }
                // `launch id`: an installed program, as the Dock starts it
                Some("launch") => {
                    let id = it.next().unwrap_or("");
                    if let Some(app) = state.apps.iter().find(|a| a.id.trim_end_matches(".desktop") == id).cloned() {
                        state.launch_app(&app);
                    }
                }
                Some("rdown") => state.pointer_button(0x111, true),
                Some("rup") => state.pointer_button(0x111, false),
                Some("key") => {
                    use smithay::input::keyboard::Keysym as K;
                    let spec = it.next().unwrap_or("");
                    let mut mods = smithay::input::keyboard::ModifiersState::default();
                    let mut parts: Vec<&str> = spec.split('+').collect();
                    let last = parts.pop().unwrap_or("");
                    for m in parts {
                        match m {
                            "ctrl" => mods.ctrl = true,
                            "alt" => mods.alt = true,
                            "shift" => mods.shift = true,
                            "super" => mods.logo = true,
                            _ => {}
                        }
                    }
                    let sym = match Some(last) {
                        Some("space") => K::space,
                        Some("slash") => K::slash,
                        Some("enter") => K::Return,
                        Some("esc") => K::Escape,
                        Some("backspace") => K::BackSpace,
                        Some("delete") => K::Delete,
                        Some("f2") => K::F2,
                        Some("left") => K::Left,
                        Some("right") => K::Right,
                        Some("up") => K::Up,
                        Some("down") => K::Down,
                        Some("comma") => K::comma,
                        Some("tab") => K::Tab,
                        Some("f4") => K::F4,
                        Some("print") => K::Print,
                        Some(c) if c.chars().count() == 1 => K::from_char(c.chars().next().unwrap()),
                        other => {
                            eprintln!("test input: unknown key {other:?}");
                            continue;
                        }
                    };
                    if let Some(r) = &mut rec {
                        r.keys = Some(spec.to_string());
                    }
                    state.test_chord(mods, sym);
                }
                // `text abc`: the letters one after the other (no spaces: the steps are split at spaces)
                Some("text") => {
                    for c in it.next().unwrap_or("").chars() {
                        state.test_key(smithay::input::keyboard::Keysym::from_char(c));
                    }
                }
                // real key presses (evdev codes, as from the keyboard), so they reach the focused program: `type ls_-la`
                // (`_` is a space, `~` is Enter)
                // `hold super` ... `release super`: a modifier kept down across pointer steps (Super + drag)
                Some(cmd @ ("hold" | "release")) => {
                    let code = match it.next() {
                        Some("super") => 125,
                        Some("alt") => 56,
                        Some("ctrl") => 29,
                        Some("shift") => 42,
                        // the Copilot key's own code (KEY_F23), read through the real keymap
                        Some("f23") => 193,
                        _ => 0,
                    };
                    if code != 0 {
                        state.key(code, cmd == "hold");
                    }
                }
                Some("type") => {
                    for c in it.next().unwrap_or("").chars() {
                        let (code, shift) = evdev_of(c);
                        if code == 0 {
                            continue;
                        }
                        if shift {
                            state.key(42, true);
                        }
                        state.key(code, true);
                        state.key(code, false);
                        if shift {
                            state.key(42, false);
                        }
                    }
                }
                // `desk 2`: go to a desktop; `swipe begin|-300|end`: a three-finger swipe
                Some("desk") => state.switch_workspace(it.next().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1)),
                Some("swipe") => match it.next() {
                    Some("begin") => state.swipe_begin(),
                    Some("end") => state.swipe_end(false),
                    // `swipe up 400`: vertical travel (negative = fingers up)
                    Some("up") => state.swipe_move(0.0, -it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0), 0.016),
                    Some("down") => state.swipe_move(0.0, it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0), 0.016),
                    Some(v) => state.swipe_move(v.parse().unwrap_or(0.0), 0.0, 0.016),
                    // (`overview on|off` is a step of its own, below)
                    None => {}
                },
                // `evdev 99 down|up`: a real key event by its evdev code (99 is Print), for keys that act on release or on holding
                Some("evdev") => {
                    let code = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    state.key(code, it.next() == Some("down"));
                }
                Some("notify") => state.test_notify(it.next().unwrap_or("")),
                Some("overview") => state.ov_set(it.next() != Some("off")),
                Some("mdown") => state.pointer_button(0x112, true),
                Some("mup") => state.pointer_button(0x112, false),
                // `windows`: the windows, their desktops and who has the pointer, written to stderr
                Some("windows") => eprintln!("windows: at {now_ms} {}", state.ov_dump()),
                Some("scroll") => state.pointer_axis(0.0, it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0)),
                // `snap a.png`: save the screen as it is now (several pictures in one run)
                Some("snap") => snap = it.next().map(str::to_string),
                // `rel 3,0`: the mouse itself moved by that much (logical px), as the session hands it on
                Some("rel") => {
                    if let Some((dx, dy)) = it.next().and_then(|c| c.split_once(',')) {
                        let (dx, dy): (f32, f32) = (dx.parse().unwrap_or(0.0), dy.parse().unwrap_or(0.0));
                        if state.phone_motion(state.mouse, [dx, dy], [dx, dy]) {
                            continue;
                        }
                        state.pointer_relative(dx as f64, dy as f64);
                        if !state.pointer_locked() {
                            state.pointer_motion(state.mouse[0] + dx, state.mouse[1] + dy);
                        }
                    }
                }
                _ => eprintln!("test input: unknown step {cmd:?}"),
            }
        }
        state.flush_relative();
        if let (Some(at), false) = (files_at, files_opened) {
            if now_ms > at {
                state.open_files(None);
                files_opened = true;
            }
        }
        if osd_at.is_some_and(|at| now_ms > at) {
            osd_at = None;
            state.test_osd();
        }
        if let (Some(at), false) = (settings_at, settings_opened) {
            if now_ms > at {
                state.open_shell(crate::state::Sw::Settings);
                settings_opened = true;
                // test hooks: a page by its position in the sidebar list, and made-up fingers for the touchpad test
                if let Some(i) = std::env::var("MEMRIUM_TEST_PAGE").ok().and_then(|v| v.parse().ok()) {
                    state.settings.set_page(i);
                }
                if std::env::var_os("MEMRIUM_FAKE_TOUCH").is_some() {
                    use memrium_de::touchpad::{Finger, SNAP};
                    if let Ok(mut sn) = SNAP.lock() {
                        sn.present = true;
                        sn.aspect = 1.55;
                        sn.fingers = vec![Finger { id: 1, x: 0.3, y: 0.4, press: 0.4 }, Finger { id: 2, x: 0.5, y: 0.35, press: 0.6 }, Finger { id: 3, x: 0.7, y: 0.45, press: 0.5 }];
                        sn.peak = 3;
                        sn.touches = 7;
                    }
                }
            }
        }
        if let (Some(at), false) = (launcher_at, launcher_opened) {
            if now_ms > at {
                state.launcher.toggle();
                launcher_opened = true;
            }
        }
        if let (Some((at, name)), false) = (&action, action_done) {
            if now_ms > *at {
                state.bar_action(name);
                action_done = true;
            }
        }
        let _ = calloop.dispatch(Some(Duration::ZERO), &mut state);
        while let Ok(Some(stream)) = listener.accept() {
            let _ = dh.clone().insert_client(stream, Arc::new(ClientState { compositor: CompositorClientState::default() }));
        }
        let _ = display.dispatch_clients(&mut state);
        let _ = display.flush_clients();
        if let Some(v) = vmon.as_mut() {
            v.tick(&mut state, &target);
            if v.take_layout_dirty() {
                (w, h) = v.apply(&mut state, &real, scale);
                target = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("headless"),
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
            }
        }
        if let Some((from, to, t0, dur)) = glide {
            let k = ((now_ms.saturating_sub(t0)) as f32 / dur as f32).clamp(0.0, 1.0);
            let e = if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) / 2.0 };
            state.pointer_motion(from[0] + (to[0] - from[0]) * e, from[1] + (to[1] - from[1]) * e);
            if k >= 1.0 {
                glide = None;
            }
        }
        let now = Instant::now();
        state.update(rec.as_ref().map_or((now - last).as_secs_f32(), |r| r.dt()));
        last = now;
        let view = target.create_view(&Default::default());
        let t0 = Instant::now();
        passes.0[0] += (t0 - now).as_secs_f64() * 1e6;
        passes.1[0] += 1;
        let drawn = state.render_lazy(|| Some(view));
        if drawn.is_none() {
            passes.0[1] += t0.elapsed().as_secs_f64() * 1e6;
            passes.1[1] += 1;
        }
        if let Some(enc) = drawn {
            let cpu = t0.elapsed().as_secs_f32() * 1000.0;
            state.renderer.queue().submit([enc.finish()]);
            if let Some(v) = vmon.as_mut() {
                v.damage(state.renderer.last_region());
            }
            if bench && state.start.elapsed().as_millis() >= bench_from {
                cpus.push(cpu);
                redrawn.push(state.renderer.last_region().map_or((w * h) as f32, |r| (r.2 * r.3) as f32) / 1000.0);
                if let Some(g) = state.renderer.gpu_times() {
                    gpus.push(g);
                }
                let _ = state.renderer.device().poll(wgpu::PollType::Wait);
                times.push(t0.elapsed().as_secs_f32() * 1000.0);
            }
        }
        state.send_frame_callbacks();
        let _ = display.flush_clients();
        if let Some(r) = &mut rec {
            // the icon index and the programs need real time to get ready: the virtual clock starts after the warm-up
            let warm: u128 = std::env::var("MEMRIUM_RECORD_WARMUP").ok().and_then(|v| v.parse::<f32>().ok()).map_or(0, |v| (v * 1000.0) as u128);
            if state.start.elapsed().as_millis() < warm {
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }
            let px = capture(&mut state, &target, w, h, format);
            r.push(px, w, h, scale, state.mouse);
            vt_ms += (1000.0 / r.fps) as u128;
            if r.done() {
                eprintln!("recorded {} frames", (r.secs * r.fps) as u32);
                return;
            }
            continue;
        }
        if let Some(p) = snap.take() {
            let px = capture(&mut state, &target, w, h, format);
            let _ = image::save_buffer(&p, &px, w, h, image::ColorType::Rgba8);
        }
        if rec.is_none() && now_ms > after {
            let px = capture(&mut state, &target, w, h, format);
            image::save_buffer(&path, &px, w, h, image::ColorType::Rgba8).unwrap();
            eprintln!("saved {path} ({} windows)", state.wins.len());
            if bench && !times.is_empty() {
                let warm = if bench_from > 0 { 0 } else { times.len() / 5 };
                let mut t: Vec<f32> = times[warm..].to_vec();
                t.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let avg = t.iter().sum::<f32>() / t.len() as f32;
                if !gpus.is_empty() {
                    let g = &gpus[warm.min(gpus.len() - 1)..];
                    eprintln!("bench: GPU window pass avg {:.2} ms, shell pass avg {:.2} ms, whole frame avg {:.2} ms", g.iter().map(|x| x.0).sum::<f32>() / g.len() as f32, g.iter().map(|x| x.1).sum::<f32>() / g.len() as f32, g.iter().map(|x| x.2).sum::<f32>() / g.len() as f32);
                }
                eprintln!("bench: CPU (building the frame) avg {:.2} ms", cpus[warm..].iter().sum::<f32>() / cpus[warm..].len() as f32);
                eprintln!("bench: a pass of the loop: update avg {:.0} us over {} passes, an unchanged desktop is found out in {:.0} us ({} passes)", passes.0[0] / passes.1[0].max(1) as f64, passes.1[0], passes.0[1] / passes.1[1].max(1) as f64, passes.1[1]);
                eprintln!("bench: {} frames drawn, avg {:.2} ms, median {:.2}, p95 {:.2}, max {:.2}", t.len(), avg, t[t.len() / 2], t[t.len() * 95 / 100], t[t.len() - 1]);
                eprintln!("bench: redrawn avg {:.0} kpx of {:.0} per frame", redrawn[warm..].iter().sum::<f32>() / redrawn[warm..].len() as f32, (w * h) as f32 / 1000.0);
            }
            // a debugging aid: where the GPU memory went
            if std::env::var_os("MEMRIUM_MEM_REPORT").is_some() {
                if let Some(r) = state.renderer.device().generate_allocator_report() {
                    eprintln!("gpu memory: {:.1} MB allocated in {} blocks, {:.1} MB reserved", r.total_allocated_bytes as f64 / 1e6, r.blocks.len(), r.total_reserved_bytes as f64 / 1e6);
                    for a in r.allocations.iter().filter(|a| a.size > 1_000_000) {
                        eprintln!("  {:>7.1} MB  {}", a.size as f64 / 1e6, a.name);
                    }
                }
            }
            return;
        }
        if !bench {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

/// The evdev key code of a character on a US layout, and whether it needs Shift (0: no such key here).
fn evdev_of(c: char) -> (u32, bool) {
    const ROWS: [(&str, u32); 4] = [("1234567890-=", 2), ("qwertyuiop[]", 16), ("asdfghjkl;'", 30), ("zxcvbnm,./", 44)];
    const SHIFTED: [(&str, u32); 4] = [("!@#$%^&*()_+", 2), ("QWERTYUIOP{}", 16), ("ASDFGHJKL:\"", 30), ("ZXCVBNM<>?", 44)];
    match c {
        '_' => return (57, false),
        '~' => return (28, false),
        _ => {}
    }
    for (row, first) in ROWS {
        if let Some(i) = row.find(c) {
            return (first + i as u32, false);
        }
    }
    for (row, first) in SHIFTED {
        if let Some(i) = row.find(c) {
            return (first + i as u32, true);
        }
    }
    (0, false)
}
