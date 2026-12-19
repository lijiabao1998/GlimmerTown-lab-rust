//! Native Lab edition. The replay uses the same systems as a normal window.
mod archive;
mod art;
mod audio;
mod audit;
mod awards;
mod canvas;
mod catalog;
mod council;
mod economy;
mod gallery;
mod game;
mod goals;
mod hud;
mod icons;
mod import;
mod life;
mod logistics;
mod observatory;
#[cfg(test)]
mod regression;
mod share;
mod sim;
mod terrain;
mod world;

use bevy::{
    asset::RenderAssetUsages,
    input::{keyboard::KeyboardInput, mouse::AccumulatedMouseScroll},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    window::{PresentMode, WindowCloseRequested, WindowResolution},
};
use canvas::{Canvas, H, Type, W};
use game::{Action, Game, Page};
use sim::Kind;
use world::Scene;
type Point = (i32, i32);

#[derive(Resource, Default)]
struct Session(Game);
#[derive(Resource)]
struct Display {
    image: Handle<Image>,
    screen: Canvas,
    font: Type,
}
#[derive(Resource, Default)]
struct Smoke {
    frame: u32,
    enabled: bool,
    phone: bool,
    waiting: u32,
    captures: u8,
    retries: u8,
}

fn main() -> AppExit {
    let arg = |name: &str| std::env::args().any(|a| a == name);
    if arg("--audio-check") {
        audio::audit().expect("audio check");
        return AppExit::Success;
    }
    if arg("--survey") {
        audit::survey().expect("map size survey");
        return AppExit::Success;
    }
    if arg("--gallery") {
        if let Err(e) = gallery::capture() {
            eprintln!("{e}");
            return AppExit::error();
        }
        return AppExit::Success;
    }
    let phone = arg("--mobile-smoke") || arg("--portrait");
    let smoke = arg("--smoke") || arg("--mobile-smoke");
    if smoke {
        std::fs::create_dir_all("target/aligned").expect("smoke output directory");
    }
    let driver = audio::Audio::start(!smoke);
    let mut game = if smoke {
        Game::default()
    } else {
        Game::desktop()
    };
    game.narrow = phone;
    let (w, h) = dimensions(&game);
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "微光小鎮  /  Glimmer Town Lab  ·  Rust".into(),
                        resolution: WindowResolution::new(w as u32, h as u32)
                            .with_scale_factor_override(1.),
                        present_mode: PresentMode::AutoVsync,
                        focused: !smoke,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb_u8(15, 23, 43)))
        .insert_resource(Session(game))
        .insert_resource(driver.control())
        .insert_resource(Smoke {
            enabled: smoke,
            phone,
            ..default()
        })
        .add_systems(Startup, start)
        .add_systems(
            Update,
            (keyboard, controls, advance, smoke_run, draw).chain(),
        )
        .run()
}

fn dimensions(g: &Game) -> Point {
    if g.narrow { (390, 844) } else { (W, H) }
}
fn texture(w: i32, h: i32) -> Image {
    Image::new_fill(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[15, 23, 43, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}
fn start(mut commands: Commands, mut images: ResMut<Assets<Image>>, session: Res<Session>) {
    commands.spawn((Camera2d, Msaa::Off));
    let (w, h) = dimensions(&session.0);
    let image = images.add(texture(w, h));
    commands.spawn(Sprite::from_image(image.clone()));
    commands.insert_resource(Display {
        image,
        screen: Canvas::new(w, h),
        font: Type::load(),
    });
}
fn fit(window: &Window, (w, h): Point) -> f32 {
    (window.width() / w as f32)
        .min(window.height() / h as f32)
        .max(0.001)
}
fn logical(window: &Window, pos: Vec2, (w, h): Point) -> Option<Point> {
    let q = (pos - Vec2::new(window.width(), window.height()) / 2.) / fit(window, (w, h))
        + Vec2::new(w as f32, h as f32) / 2.;
    if q.x < 0. || q.y < 0. || q.x >= w as f32 || q.y >= h as f32 {
        return None;
    }
    Some((q.x as i32, q.y as i32))
}

fn keyboard(
    mut session: ResMut<Session>,
    window: Single<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    smoke: Res<Smoke>,
    mut input: MessageReader<KeyboardInput>,
) {
    let g = &mut session.0;
    use KeyCode::*;
    if smoke.enabled || !window.focused {
        input.clear();
        return;
    }
    let ctrl = [ControlLeft, ControlRight, SuperLeft, SuperRight]
        .iter()
        .any(|&k| keys.pressed(k) || keys.just_pressed(k) || keys.just_released(k));
    let shift = [ShiftLeft, ShiftRight]
        .iter()
        .any(|&k| keys.pressed(k) || keys.just_pressed(k) || keys.just_released(k));
    if keys.just_pressed(Escape) {
        g.apply(Action::Back);
        input.clear();
        return;
    }
    if g.page == Page::Catalog {
        for ev in input.read().filter(|ev| ev.state.is_pressed()) {
            if ev.key_code == Backspace {
                g.search.pop();
                g.page_no = 0;
            } else if let Some(text) = &ev.text
                && !ctrl
            {
                for ch in text.chars().filter(|v| !v.is_control()) {
                    if g.search.chars().count() < 32 {
                        g.search.push(ch);
                        g.page_no = 0;
                    }
                }
            }
        }
        return;
    }
    input.clear();
    if g.page != Page::City {
        return;
    }
    if ctrl {
        if keys.just_pressed(KeyZ) {
            g.apply(if shift { Action::Redo } else { Action::Undo });
        }
        if keys.just_pressed(KeyY) {
            g.apply(Action::Redo);
        }
        return;
    }
    if keys.just_pressed(F9) {
        g.backup_mode = g.state.town.sandbox;
        g.apply(Action::Load(g.prefs.slot));
    }
    for (key, action) in [
        (KeyR, Action::Rotate),
        (F1, Action::Open(Page::Help)),
        (Space, Action::Speed),
        (KeyF, Action::Open(Page::Catalog)),
        (F5, Action::Save(g.prefs.slot)),
        (Digit1, Action::Select(None)),
        (Digit3, Action::Select(Some(Kind::Road))),
        (Digit7, Action::Select(Some(Kind::Home))),
        (Digit8, Action::Select(Some(Kind::Shop))),
        (Digit9, Action::Select(Some(Kind::Factory))),
        (Digit0, Action::Select(Some(Kind::Park))),
        (Minus, Action::Select(Some(Kind::Clear))),
        (KeyW, Action::Select(Some(Kind::Tower))),
    ] {
        if keys.just_pressed(key) {
            g.apply(action);
            return;
        }
    }
    for (key, id) in [
        (Digit2, "alley"),
        (Digit4, "coll"),
        (Digit5, "art"),
        (Digit6, "hwy"),
        (Equal, "rdec"),
        (KeyB, "bus"),
        (KeyG, "wpipe"),
        (KeyJ, "police"),
        (KeyH, "hospital"),
        (KeyC, "clinic"),
        (KeyL, "library"),
        (KeyO, "post"),
        (KeyM, "cemetery"),
    ] {
        if keys.just_pressed(key) {
            g.choose_id(id);
            return;
        }
    }
}
#[derive(Default)]
struct Gesture {
    first: Option<Point>,
    last: Option<Point>,
    elapsed: f32,
    pan: Vec2,
    pinch: f32,
    tap: Option<(Point, f32)>,
    minimap: bool,
    tool_button: Option<Action>,
    inspect: Option<usize>,
    drag: bool,
    was_touch: bool,
    blocked: bool,
}
impl Gesture {
    fn down(&mut self, g: &mut Game, p: Point) {
        self.first = Some(p);
        self.last = Some(p);
        self.elapsed = 0.;
        self.drag = false;
        self.inspect = None;
        self.minimap = false;
        self.tool_button = if matches!(g.page, Page::Catalog | Page::City) {
            hud::widgets(g)
                .into_iter()
                .rev()
                .find(|b| b.contains(p.0, p.1))
                .map(|b| b.action)
                .filter(|a| matches!(a, Action::Select(_)))
        } else {
            None
        };
        if self.tool_button.is_some() {
            return;
        }
        if g.page == Page::Inspect
            && let Some((prev, when)) = self.tap.take()
            && g.seconds - when <= 0.32
            && (p.0 - prev.0).abs() + (p.1 - prev.1).abs() < 12
        {
            g.apply(Action::Back);
            self.zoom(g, 1, p);
            self.first = None;
            return;
        }
        self.minimap =
            g.page == Page::City && hud::minimap_pick(p.0, p.1, g.state.town.n, g.narrow).is_some();
        g.point(Some(p));
        self.inspect = g.hover;
        let page = g.page;
        g.down(p);
        if g.page != page {
            self.first = None;
        }
        if g.page != Page::City || g.hover.is_none() {
            self.inspect = None;
        }
    }
    fn drag(&mut self, g: &mut Game, p: Point, dt: f32, touch: bool) {
        let Some(a) = self.first else {
            return;
        };
        self.elapsed += dt;
        let b = self.last.replace(p).unwrap_or(p);
        if (p.0 - a.0).abs() + (p.1 - a.1).abs() > 6 {
            self.drag = true;
        }
        if let Some(Action::Select(k)) = self.tool_button {
            if self.drag || self.elapsed >= 0.52 {
                if !self.drag {
                    g.say(hud::tool_info(g, k));
                }
                self.first = None;
                self.tool_button = None;
            }
            return;
        }
        if touch
            && !self.drag
            && self.elapsed >= 0.55
            && g.area_tool()
            && g.stroke.is_some()
            && let Some(i) = self.inspect
        {
            g.inspect(i);
            self.first = None;
            return;
        }
        if self.minimap {
            if let Some(i) = hud::minimap_pick(p.0, p.1, g.state.town.n, g.narrow) {
                g.view.center_on(i);
                if !self.drag && self.elapsed > 0.52 {
                    g.state.pin = Some(i);
                    g.dirty = true;
                    g.say("小地圖已標記");
                    self.first = None;
                }
            }
            return;
        }
        if touch && self.drag && self.elapsed >= 0.43 && g.stroke.is_some() {
            let (w, h) = dimensions(g);
            let step = (dt * 270.).round() as i32;
            let dx = if p.0 < 28 {
                step
            } else if p.0 > w - 28 {
                -step
            } else {
                0
            };
            let dy = if p.1 < 95 {
                step
            } else if p.1 > h - 121 {
                -step
            } else {
                0
            };
            if dx != 0 || dy != 0 {
                g.view.shift(dx, dy);
            }
        }
        if touch && self.drag && self.elapsed < 0.43 && g.stroke.is_some() {
            g.cancel();
        }
        if self.drag && g.stroke.is_none() && self.inspect.is_some() {
            g.ledger.stop();
            g.view.shift(p.0 - b.0, p.1 - b.1);
        }
        g.point(Some(p));
        if !self.drag
            && self.elapsed >= 0.52
            && let Some(i) = self.inspect
            && g.tool.is_none()
        {
            g.inspect(i);
            self.first = None;
        }
    }
    fn up(&mut self, g: &mut Game) {
        if let Some((x, y)) = self.first.take() {
            if let Some(a) = self.tool_button.take() {
                if hud::widgets(g)
                    .iter()
                    .any(|b| b.action == a && b.contains(x, y))
                {
                    g.apply(a);
                }
                self.last = None;
                return;
            }
            g.up();
            if !self.drag
                && g.page == Page::City
                && g.tool.is_none()
                && let Some(i) = self.inspect
                && g.hover == Some(i)
            {
                self.tap = Some(((x, y), g.seconds));
                g.inspect(i);
            }
        }
        self.inspect = None;
        self.last = None;
    }
    fn zoom(&self, g: &mut Game, amount: i32, (x, y): Point) {
        let (x, y) = g.map_point(x, y);
        g.view.zoom_by(amount, x, y);
    }
}

#[allow(clippy::too_many_arguments)]
fn controls(
    mut session: ResMut<Session>,
    window: Single<&Window>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    touches: Res<Touches>,
    time: Res<Time>,
    smoke: Res<Smoke>,
    mut hand: Local<Gesture>,
    mut events: MessageReader<bevy::window::WindowEvent>,
) {
    let ordered = events.read().collect::<Vec<_>>();
    if smoke.enabled {
        return;
    }
    let g = &mut session.0;
    if !window.focused {
        g.cancel();
        *hand = Gesture::default();
        return;
    }
    let narrow = window.width() < window.height() * 0.9;
    if narrow != g.narrow {
        g.cancel();
        g.narrow = narrow;
        g.page_no = 0;
        *hand = Gesture::default();
    }
    let size = dimensions(g);
    let cursor = |p| logical(&window, p, size);
    let dt = time.delta_secs();
    let mut fingers = touches.iter();
    if touches.iter_just_canceled().next().is_some() {
        g.cancel();
        hand.first = None;
        hand.blocked = true;
    }
    if let Some(a) = fingers.next() {
        hand.was_touch = true;
        if let Some(b) = fingers.next() {
            g.cancel();
            hand.first = None;
            hand.blocked = true;
            let dist = a.position().distance(b.position());
            if g.page == Page::City
                && hand.pinch > 1.
                && let Some(p) = cursor((a.position() + b.position()) / 2.)
            {
                let ratio = dist / hand.pinch;
                if (0.82..1.22).contains(&ratio) {
                    return;
                }
                hand.zoom(g, if ratio > 1. { 1 } else { -1 }, p);
            }
            hand.pinch = dist;
        } else if !hand.blocked
            && let Some(p) = cursor(a.position())
        {
            if hand.first.is_none() && touches.just_pressed(a.id()) {
                hand.down(g, p);
            } else {
                hand.drag(g, p, dt, true);
            }
        }
        return;
    } else if hand.was_touch {
        if !hand.blocked {
            if let Some(a) = touches.iter_just_released().next() {
                g.point(cursor(a.position()));
            }
            hand.up(g);
        }
        *hand = Gesture {
            tap: hand.tap,
            ..default()
        };
        return;
    }
    use KeyCode::*;
    let p = window.cursor_position().and_then(cursor);
    if g.page == Page::City {
        if let Some(q) = p
            && scroll.delta.y != 0.
        {
            hand.zoom(g, scroll.delta.y.signum() as i32, q);
        }
        let dx = i32::from(keys.pressed(ArrowLeft)) - i32::from(keys.pressed(ArrowRight));
        let dy = i32::from(keys.pressed(ArrowUp)) - i32::from(keys.pressed(ArrowDown));
        hand.pan += Vec2::new(dx as f32, dy as f32) * dt * 380.;
        let offset = hand.pan.trunc();
        if offset != Vec2::ZERO {
            g.ledger.stop();
            g.view.shift(offset.x as i32, offset.y as i32);
            hand.pan -= offset;
        }
        if buttons.just_pressed(MouseButton::Right) {
            g.cancel();
            hand.first = None;
        }
        if buttons.pressed(MouseButton::Right) || buttons.pressed(MouseButton::Middle) {
            if let (Some(a), Some(b)) = (p, hand.last) {
                g.ledger.stop();
                g.view.shift(a.0 - b.0, a.1 - b.1);
            }
            hand.last = p;
            return;
        }
    } else if g.page == Page::Catalog && scroll.delta.y != 0. {
        g.apply(Action::List(-scroll.delta.y.signum() as i32));
    }
    // Press, movement and release can all arrive between two redraws.
    // ButtonInput has only frame-level state. Keep the original event order
    // so a fast drag still has distinct start and end tiles.
    let mut at = hand.last;
    let mut handled = false;
    for event in ordered {
        use bevy::window::WindowEvent;
        match event {
            WindowEvent::CursorMoved(e) => at = cursor(e.position),
            WindowEvent::CursorLeft(_) => at = None,
            WindowEvent::MouseButtonInput(e) if e.button == MouseButton::Left => {
                handled = true;
                if e.state.is_pressed() {
                    if let Some(q) = at.or(p) {
                        hand.down(g, q);
                    }
                } else {
                    if let Some(q) = at.or(p) {
                        hand.drag(g, q, 0., false);
                    } else {
                        g.point(None);
                    }
                    hand.up(g);
                }
            }
            _ => {}
        }
    }
    if handled {
        hand.last = p;
        return;
    }
    g.point(p);
    if buttons.just_pressed(MouseButton::Left)
        && let Some(q) = p
    {
        hand.down(g, q);
    } else if buttons.pressed(MouseButton::Left)
        && let Some(q) = p
    {
        hand.drag(g, q, dt, false);
    }
    if buttons.just_released(MouseButton::Left) {
        hand.up(g);
    }
    hand.last = p;
}
fn advance(
    time: Res<Time>,
    mut session: ResMut<Session>,
    smoke: Res<Smoke>,
    sound: Res<audio::Control>,
    mut closing: MessageReader<WindowCloseRequested>,
    window: Single<&Window>,
    mut focus: Local<bool>,
) {
    if !smoke.enabled {
        let g = &mut session.0;
        if (*focus && !window.focused) || closing.read().next().is_some() {
            g.auto();
        }
        *focus = window.focused;
        g.tick(time.delta_secs());
        if let Some(i) = g.ledger.follow(&g.state.life, g.seconds) {
            g.view.center_on(i);
        }
        sound.set(g);
    }
}
fn draw(
    session: Res<Session>,
    mut display: ResMut<Display>,
    mut images: ResMut<Assets<Image>>,
    window: Single<&Window>,
    mut sprite: Single<(&mut Transform, &mut Sprite)>,
) {
    let g = &session.0;
    let (w, h) = dimensions(g);
    sprite.0.scale = Vec3::splat(fit(&window, (w, h)));
    let d = &mut *display;
    if (d.screen.w, d.screen.h) != (w, h) {
        d.screen = Canvas::new(w, h);
        d.image = images.add(texture(w, h));
        sprite.1.image = d.image.clone();
    }
    let mut image = images.get_mut(&d.image).expect("canvas image");
    let surface = &mut d.screen;
    let stride = [6, 2, 1][g.prefs.quality as usize];
    let time = (g.seconds * 10.) as u32 / stride * stride;
    Scene {
        town: &g.state.town,
        stats: &g.stats,
        view: g.view,
        hover: g.hover,
        tool: g.tool,
        time,
        hour: if g.prefs.night { g.state.hour } else { 12. },
        layer: g.layer,
        alerts: g.prefs.alerts,
        life: Some(&g.state.life),
    }
    .draw(surface);
    hud::draw(surface, &mut d.font, g);

    d.screen
        .rgba(image.data.as_deref_mut().expect("CPU canvas pixels"));
}
fn verify_capture(frame: On<ScreenshotCaptured>, mut smoke: ResMut<Smoke>) {
    // A slow driver may still be compiling the sprite pipeline on first draw.
    // Require both light and dark pixels before advancing the replay.
    let bytes = frame.image.data.as_deref().unwrap_or_default();
    let (mut dark, mut bright) = (0, 0);
    for pixel in bytes.as_chunks::<4>().0.iter().step_by(29) {
        let sum = u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2]);
        if sum < 180 {
            dark += 1;
        }
        if sum > 510 {
            bright += 1;
        }
    }
    smoke.waiting = 0;
    if dark < 16 || bright < 16 {
        smoke.retries += 1;
        assert!(smoke.retries <= 45, "GPU did not render the town");
        smoke.frame -= 1;
    } else {
        smoke.captures += 1;
    }
}

fn click(g: &mut Game, action: Action) {
    let b = hud::widgets(g)
        .into_iter()
        .find(|b| b.action == action)
        .unwrap_or_else(|| panic!("No {action:?} on {:?}", g.page));
    g.down((b.x + b.w / 2, b.y + b.h / 2));
    g.up();
    g.point(None);
}
// Use real widget bounds. The smoke runs never load player preferences or saves.
fn smoke_run(mut smoke: ResMut<Smoke>, mut session: ResMut<Session>, mut commands: Commands) {
    if !smoke.enabled {
        return;
    }
    if smoke.waiting > 0 {
        smoke.waiting += 1;
        assert!(smoke.waiting < 600, "GPU readback timed out");
        return;
    }
    smoke.frame += 1;
    let phone = smoke.phone;
    let g = &mut session.0;
    use Action::*;
    let frame = smoke.frame;
    let mut capture = |name: &str| {
        smoke.waiting = 1;
        let prefix = if phone { "phone" } else { "desktop" };
        commands
            .spawn(Screenshot::primary_window())
            .observe(verify_capture)
            .observe(save_to_disk(format!("target/aligned/{prefix}-{name}.png")));
    };
    match frame {
        15 => capture("title"),
        18 => click(g, Open(Page::New)),
        25 => capture("options"),
        28 => {
            click(g, Start(goals::Mode::Free));
            g.expires = 0.;
            assert_eq!(g.state.town.n, 72);
        }
        35 => capture("new"),
        38 => {
            click(g, Open(Page::Catalog));
            click(g, Category(1));
        }
        45 => capture("roads"),
        48 => {
            click(g, Select(Some(Kind::Road)));
            let pos = if phone { (195, 438) } else { (640, 416) };
            let tile = 40 * 72 + 43;
            let cost = g.state.town.cash;
            g.down(pos);
            assert_eq!(g.hover, Some(tile));
            g.up();
            assert_eq!(g.state.town.cells[tile].kind, Kind::Road);
            assert!(g.state.town.cash < cost);
            click(g, Undo);
            assert_eq!(g.state.town.cash, cost);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Redo);
            assert_eq!(g.state.town.cells[tile].kind, Kind::Road);
            if g.page == Page::More {
                click(g, Back);
            }
            click(g, Rotate);
            assert_eq!(g.view.turn, 1);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Mayor));
            click(g, ToggleMayor);
            click(g, Back);
            assert!(g.mayor);
            for _ in 0..90 {
                g.tick(0.901);
            }
            let s = &g.stats;
            println!(
                "SMOKE day={} pop={} shops={} jobs={} net={} cash={}",
                g.state.town.day, s.pop, s.shops, s.jobs, s.income, g.state.town.cash
            );
            assert!(s.pop > 0 && g.state.town.day >= 91);
            let path = std::path::Path::new("target/aligned/smoke.json");
            archive::save(path, g.state.clone()).unwrap();
            let loaded = archive::load(path).unwrap();
            assert_eq!(loaded.town.reported_stats().pop, s.pop);
            assert_eq!(loaded.town.day, g.state.town.day);
            g.point(None);
            g.view.zoom_by(-1, 640, 400);
            g.expires = 0.;
        }
        56 => capture("mayor"),
        59 => {
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Ledger(0));
        }
        66 => capture("residents"),
        69 => {
            g.apply(Back);
            g.state.hour = 0.48;
        }
        76 => capture("night"),
        79 => {
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Logistics));
            let (batch, rail, run) = if phone {
                ((172, 587), (330, 121), (147, 121))
            } else {
                ((700, 597), (571, 129), (220, 130))
            };
            for pos in [batch, rail, run, rail, run] {
                g.down(pos);
                g.up();
            }
        }
        86 => capture("logistics"),
        89 => {
            g.apply(Back);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Observation));
        }
        96 => capture("observatory"),
        99 => {
            g.apply(Back);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Council));
        }
        106 => capture("council"),
        109 => {
            g.apply(Back);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Ledger(2));
        }
        116 => capture("transit"),
        119 => {
            g.apply(Back);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Economy));
        }
        126 => capture("economy"),
        129 => {
            g.apply(Back);
            if phone {
                click(g, Open(Page::More));
            }
            click(g, Open(Page::Mayor));
        }
        136 => capture("office"),
        143 => {
            assert_eq!(smoke.captures, 13);
            println!("SMOKE 13 rendered frames verified");
            commands.write_message(AppExit::Success);
        }
        _ => {}
    }
}
#[cfg(test)]
mod input_tests {
    use super::*;
    #[test]
    fn mouse_drag_delivered_in_one_frame_builds_the_whole_road() {
        use bevy::input::{ButtonState, mouse::MouseButtonInput};
        use bevy::window::{CursorMoved, WindowEvent};
        let mut app = App::new();
        app.init_resource::<Session>()
            .init_resource::<Smoke>()
            .init_resource::<Touches>()
            .add_message::<WindowEvent>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .add_systems(Update, controls);
        let window = app
            .world_mut()
            .spawn(Window {
                resolution: WindowResolution::new(1280, 800),
                focused: true,
                ..default()
            })
            .id();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.apply(Action::Start(goals::Mode::Free));
        g.select(Some(Kind::Road));
        let a = g.view.point(40 * 72 + 40);
        let b = g.view.point(40 * 72 + 45);
        for (q, state) in [(a, ButtonState::Pressed), (b, ButtonState::Released)] {
            app.world_mut()
                .write_message(WindowEvent::CursorMoved(CursorMoved {
                    position: Vec2::new(q.0 as f32, q.1 as f32),
                    window,
                    delta: None,
                }));
            app.world_mut()
                .write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    window,
                    state,
                    button: MouseButton::Left,
                }));
        }
        app.update();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        assert!((40..=45).all(|x| g.state.town.cells[40 * 72 + x].kind == Kind::Road));
        g.apply(Action::Undo);
        assert_eq!(g.state.town.cash, 3000);
    }
    #[test]
    fn scaled_bevy_pointer_and_shortcuts() {
        let mut app = App::new();
        app.init_resource::<Session>()
            .init_resource::<Smoke>()
            .init_resource::<Touches>()
            .add_message::<bevy::window::WindowEvent>()
            .add_message::<KeyboardInput>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .add_systems(Update, (keyboard, controls).chain());
        let mut window = Window {
            resolution: WindowResolution::new(800, 400),
            focused: true,
            ..default()
        };
        assert_eq!(logical(&window, Vec2::new(60., 20.), (W, H)), None);
        window.set_cursor_position(Some(Vec2::new(400., 200.)));
        app.world_mut().spawn(window);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<Session>().0.page, Page::New);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        click(
            &mut app.world_mut().resource_mut::<Session>().0,
            Action::Start(goals::Mode::Free),
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit3);
        app.update();
        assert_eq!(app.world().resource::<Session>().0.tool, Some(Kind::Road));
    }
    #[test]
    fn bevy_touch_pinch_cancel_and_new_contact() {
        use bevy::input::touch::{TouchInput, TouchPhase::*, touch_screen_input_system};
        let mut app = App::new();
        app.init_resource::<Session>()
            .init_resource::<Smoke>()
            .init_resource::<Touches>()
            .add_message::<bevy::window::WindowEvent>()
            .add_message::<TouchInput>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .add_systems(Update, (touch_screen_input_system, controls).chain());
        let window = app
            .world_mut()
            .spawn(Window {
                resolution: WindowResolution::new(390, 844),
                focused: true,
                ..default()
            })
            .id();
        let touch = |app: &mut App, id, phase, x, y| {
            app.world_mut().write_message(TouchInput {
                phase,
                position: Vec2::new(x, y),
                window,
                force: None,
                id,
            });
            app.update();
        };
        for (i, y) in [(1, 381.), (2, 650.)] {
            touch(&mut app, i, Started, 188., y);
            touch(&mut app, i, Ended, 188., y);
        }
        let game = &mut app.world_mut().resource_mut::<Session>().0;
        assert_eq!(game.page, Page::City);
        game.select(Some(Kind::Road));
        let cash = game.state.town.cash;
        touch(&mut app, 3, Started, 195., 438.);
        assert!(app.world().resource::<Session>().0.stroke.is_some());
        touch(&mut app, 4, Started, 240., 438.);
        touch(&mut app, 4, Moved, 297., 438.);
        touch(&mut app, 4, Ended, 297., 438.);
        touch(&mut app, 3, Ended, 195., 438.);
        let g = &app.world().resource::<Session>().0;
        assert!(g.view.zoom > 1.);
        assert_eq!(cash, g.state.town.cash);
        touch(&mut app, 5, Started, 195., 438.);
        touch(&mut app, 5, Canceled, 195., 438.);
        assert_eq!(cash, app.world().resource::<Session>().0.state.town.cash);
        touch(&mut app, 6, Started, 195., 438.);
        touch(&mut app, 6, Ended, 195., 438.);
        assert!(app.world().resource::<Session>().0.state.town.cash < cash);
    }
    #[test]
    fn held_catalog_tool_describes_it_without_selecting_or_charging() {
        for narrow in [false, true] {
            let mut g = Game::default();
            g.narrow = narrow;
            g.apply(Action::Start(goals::Mode::Free));
            g.apply(Action::Open(Page::Catalog));
            click(&mut g, Action::Category(1));
            let road = Some(Kind::Road);
            let button = hud::widgets(&g)
                .into_iter()
                .find(|b| b.action == Action::Select(road))
                .unwrap();
            let p = (button.x + button.w / 2, button.y + button.h / 2);
            let mut hand = Gesture::default();
            let cash = g.state.town.cash;
            hand.down(&mut g, p);
            hand.drag(&mut g, p, 0.53, narrow);
            hand.up(&mut g);
            assert_eq!(g.page, Page::Catalog);
            assert!(g.message.contains("支路"));
            assert_eq!(g.tool, None);
            hand.down(&mut g, p);
            hand.up(&mut g);
            assert_eq!(g.tool, road);
            assert_eq!(g.page, Page::City);
            assert_eq!(g.state.town.cash, cash);
        }
    }
    #[test]
    fn long_touch_on_a_zoning_rectangle_switches_to_inspect() {
        let mut g = Game::default();
        g.narrow = true;
        g.apply(Action::Start(goals::Mode::Free));
        g.select(Some(Kind::Home));
        let mut hand = Gesture::default();
        let p = (195, 438);
        let initial = g.state.town.cash;
        hand.down(&mut g, p);
        hand.drag(&mut g, p, 0.54, true);
        assert!(g.stroke.is_some());
        hand.drag(&mut g, p, 0.02, true);
        hand.up(&mut g);
        assert_eq!(g.page, Page::Inspect);
        assert_eq!(g.selected, Some(40 * 72 + 43));
        assert_eq!(g.state.town.cash, initial);
        assert!(g.preview.is_empty());
    }

    #[test]
    fn compact_tap_and_cancelled_drag() {
        let mut g = Game::default();
        g.narrow = true;
        click(&mut g, Action::Open(Page::New));
        click(&mut g, Action::Start(goals::Mode::Free));
        assert_eq!(dimensions(&g), (390, 844));
        let mut hand = Gesture::default();
        hand.down(&mut g, (195, 438));
        hand.up(&mut g);
        assert_eq!(g.selected, Some(40 * 72 + 43));
        g.apply(Action::Back);
        g.select(Some(Kind::Road));
        let cash = g.state.town.cash;
        hand.down(&mut g, (195, 438));
        hand.drag(&mut g, (220, 450), 0.1, true);
        hand.up(&mut g);
        assert_eq!(g.state.town.cash, cash);
    }
}
