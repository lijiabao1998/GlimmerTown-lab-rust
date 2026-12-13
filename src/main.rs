//! Glimmer Town Lab — native Bevy app. All gameplay runs in the same update
//! systems during an interactive session and the automated rendering smoke run.
mod art;
mod canvas;
mod game;
mod hud;
mod sim;
mod world;

use bevy::{
    asset::RenderAssetUsages,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    window::{PresentMode, WindowResolution},
};
use canvas::{Canvas, H, Type, W};
use game::{Action, Game, TOOLS};
use world::Scene;

#[derive(Resource, Default)]
struct Session(Game);
#[derive(Resource)]
struct Display {
    image: Handle<Image>,
    map: Canvas,
    screen: Canvas,
    font: Type,
}
#[derive(Resource, Default)]
struct Smoke {
    frame: u32,
    enabled: bool,
    waiting: u32,
    captures: u8,
    retries: u8,
}

fn main() -> AppExit {
    let smoke = std::env::args().any(|a| a == "--smoke");
    if smoke {
        std::fs::create_dir_all("target").expect("smoke output directory");
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "微光小鎮  /  Glimmer Town Lab  ·  Rust".into(),
                        resolution: WindowResolution::new(W as u32, H as u32)
                            .with_scale_factor_override(1.),
                        present_mode: PresentMode::AutoVsync,
                        focused: !smoke,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb_u8(15, 35, 47)))
        .init_resource::<Session>()
        .insert_resource(Smoke {
            enabled: smoke,
            ..default()
        })
        .add_systems(Startup, start)
        .add_systems(Update, (controls, advance, smoke_run, draw).chain())
        .run()
}

fn start(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((Camera2d, Msaa::Off));
    let texture = Image::new_fill(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[15, 35, 47, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let image = images.add(texture);
    commands.spawn(Sprite::from_image(image.clone()));
    commands.insert_resource(Display {
        image,
        map: Canvas::new(W / 2, H / 2),
        screen: Canvas::new(W, H),
        font: Type::load(),
    });
}
fn fit(window: &Window) -> f32 {
    (window.width() / W as f32)
        .min(window.height() / H as f32)
        .max(0.001)
}
fn logical_cursor(window: &Window) -> Option<(i32, i32)> {
    let pos = window.cursor_position()?;
    let logical = (pos - Vec2::new(window.width(), window.height()) / 2.) / fit(window)
        + Vec2::new(W as f32, H as f32) / 2.;
    if logical.x < 0. || logical.y < 0. || logical.x >= W as f32 || logical.y >= H as f32 {
        return None;
    }
    Some((logical.x as i32, logical.y as i32))
}

#[allow(clippy::too_many_arguments)]
fn controls(
    mut session: ResMut<Session>,
    window: Single<&Window>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    smoke: Res<Smoke>,
    mut pan: Local<Vec2>,
) {
    if smoke.enabled {
        return;
    }
    let g = &mut session.0;
    use KeyCode::*;
    if !window.focused {
        g.end_stroke();
        return;
    }
    if keys.just_pressed(KeyH) || (keys.just_pressed(Escape) && g.help) {
        g.apply(Action::Help);
        return;
    }
    if g.help {
        if buttons.just_pressed(MouseButton::Left) {
            g.apply(Action::Help);
        }
        return;
    }
    for (key, action) in [
        (KeyZ, Action::Undo),
        (KeyY, Action::Redo),
        (KeyR, Action::Rotate),
        (KeyN, Action::Fresh),
        (Home, Action::Center),
        (F5, Action::Save),
        (F9, Action::Load),
        (KeyM, Action::Mayor),
        (Escape, Action::Select(0)),
    ] {
        if keys.just_pressed(key) {
            g.apply(action);
        }
    }
    for (index, key) in [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(key) {
            g.apply(Action::Select(index));
        }
    }
    if keys.just_pressed(Space) {
        g.pause();
    }
    let cursor = logical_cursor(&window);
    if let Some((x, y)) = cursor
        && scroll.delta.y != 0.
    {
        g.view.zoom_by(scroll.delta.y.signum() as i32, x, y);
    }
    let dx = i32::from(keys.pressed(ArrowLeft)) - i32::from(keys.pressed(ArrowRight));
    let dy = i32::from(keys.pressed(ArrowUp)) - i32::from(keys.pressed(ArrowDown));
    *pan += Vec2::new(dx as f32, dy as f32) * time.delta_secs() * 260.;
    if buttons.pressed(MouseButton::Right) || buttons.pressed(MouseButton::Middle) {
        *pan += motion.delta / fit(&window) / g.view.zoom as f32;
    }
    let offset = pan.trunc();
    g.view.shift(offset.x as i32, offset.y as i32);
    *pan -= offset;
    g.move_cursor(cursor);
    if buttons.just_pressed(MouseButton::Left) {
        g.cursor_down();
    } else if buttons.pressed(MouseButton::Left) {
        g.drag();
    } else {
        g.end_stroke();
    }
}

fn advance(time: Res<Time>, mut session: ResMut<Session>, smoke: Res<Smoke>) {
    if !smoke.enabled {
        session.0.tick(time.delta_secs());
    }
}

fn draw(
    session: Res<Session>,
    mut display: ResMut<Display>,
    mut images: ResMut<Assets<Image>>,
    window: Single<&Window>,
    mut sprite: Single<&mut Transform, With<Sprite>>,
) {
    let g = &session.0;
    sprite.scale = Vec3::splat(fit(&window));
    let stats = g.town.stats();
    let scene = Scene {
        town: &g.town,
        stats: &stats,
        view: g.view,
        hover: g.hover,
        tool: TOOLS[g.tool],
        time: (g.elapsed * 10.) as u32,
        hour: g.hour,
    };
    let d = &mut *display;
    scene.draw(&mut d.map);
    d.screen.scale_from(&d.map, g.view.zoom);
    hud::hud(&mut d.screen, &mut d.font, g, &stats);
    let mut image = images.get_mut(&d.image).expect("canvas image");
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

// Capture frames from the real GPU swapchain. The replay uses the same toolbar,
// mouse hit testing and clock as normal play, without accessing any player save.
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
    if matches!(smoke.frame, 15 | 34 | 55 | 77) {
        smoke.waiting = 1;
    }
    let g = &mut session.0;
    let click = |g: &mut Game, pos| {
        g.move_cursor(Some(pos));
        g.cursor_down();
        g.end_stroke();
    };
    match smoke.frame {
        15 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(verify_capture)
                .observe(save_to_disk("target/day.png"));
        }
        26 => {
            click(g, (160, 736));
            let pos = g.view.point(8 * sim::N + 7);
            click(g, pos);
            assert_eq!(g.town.cash, 1590);
            click(g, (950, 710));
            assert_eq!(g.town.cash, 1600);
            click(g, (1080, 710));
            assert_eq!(g.town.cash, 1590);
            click(g, (1200, 710));
            assert_eq!(g.view.turn, 1);
            g.move_cursor(None);
            g.tick(8.);
        }
        34 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(verify_capture)
                .observe(save_to_disk("target/night.png"));
        }
        45 => {
            click(g, (1150, 193));
            click(g, (1150, 193));
            assert_eq!(g.town.stats().pop, 0);
            click(g, (1190, 760));
            assert!(g.mayor);
            for _ in 0..30 {
                g.tick(16.);
            }
            let s = g.town.stats();
            assert!(s.pop > 0 && s.shops > 0 && s.income > 0);
            println!(
                "SMOKE: day={} pop={} shops={} jobs={} net={} cash={}",
                g.town.day, s.pop, s.shops, s.jobs, s.income, g.town.cash
            );
            g.move_cursor(None);
        }
        55 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(verify_capture)
                .observe(save_to_disk("target/mayor.png"));
        }
        70 => {
            g.apply(Action::Help);
        }
        77 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(verify_capture)
                .observe(save_to_disk("target/help.png"));
        }
        100 => {
            assert_eq!(smoke.captures, 4);
            println!("SMOKE: 4 rendered frames verified");
            commands.write_message(AppExit::Success);
        }
        _ => {}
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn resized_window_routes_mouse_and_keyboard_through_bevy() {
        let mut app = App::new();
        app.init_resource::<Session>()
            .init_resource::<Smoke>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Time>()
            .add_systems(Update, controls);
        let mut window = Window {
            resolution: WindowResolution::new(800, 400),
            focused: true,
            ..default()
        };
        // Scaled to 640x400, including the 80px left margin.
        window.set_cursor_position(Some(Vec2::new(160., 368.)));
        let window_id = app.world_mut().spawn(window).id();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<Session>().0.tool, 1);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.update();
        let tile = 8 * sim::N + 7;
        let (x, y) = app.world().resource::<Session>().0.view.point(tile);
        app.world_mut()
            .get_mut::<Window>(window_id)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(x as f32 / 2. + 80., y as f32 / 2.)));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(
            app.world().resource::<Session>().0.town.cells[tile].kind,
            sim::Kind::Road
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyZ);
        app.update();
        assert_eq!(app.world().resource::<Session>().0.town.cash, 1600);
    }
}
