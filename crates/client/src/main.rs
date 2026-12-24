//! Local industrial allocation demo and hidden rendering checks.
mod atlas;
mod desk;
mod map;
mod panels;
use bevy::prelude::*;
use bevy::{
    app::AppExit,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    winit::WinitSettings,
};

#[derive(Resource)]
struct Probe {
    frames: u32,
    screenshot: Option<String>,
}

#[derive(Resource)]
struct Selection(Option<game_content::Content>, String, Option<Campaign>);
struct Campaign {
    file: std::path::PathBuf,
    country: String,
}

fn run() -> game_content::Result<AppExit> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let remote = matches!(
        args.first().map(String::as_str),
        Some("remote" | "remote-probe")
    );
    let campaign_args = matches!(
        args.first().map(String::as_str),
        Some(
            "campaign-info"
                | "campaign-new"
                | "campaign-check"
                | "campaign-play"
                | "campaign-thread-probe"
                | "campaign-smoke"
        )
    );
    let mut campaign = None;
    let probe = args.first().is_some_and(|a| a == "campaign-smoke")
        || args.iter().any(|a| a == "--content-smoke");
    let inspect = args.first().is_some_and(|a| a == "content-info");
    let paths: Vec<std::path::PathBuf> = if remote {
        if args.len() != 4 {
            return Err("remote ADDRESS#CODE SEAT_FILE CONTENT".into());
        }
        vec![args[3].clone().into()]
    } else if campaign_args {
        if args.len() != if args[0] == "campaign-info" { 2 } else { 4 } {
            return Err("expected snapshot [country slot]".into());
        }
        vec![args[1].clone().into()]
    } else if inspect {
        args[1..].iter().map(Into::into).collect()
    } else {
        args.iter()
            .filter_map(|a| a.strip_prefix("--content=").map(Into::into))
            .collect()
    };
    let locale = game_content::locale_tag(
        args.iter()
            .find_map(|a| a.strip_prefix("--locale="))
            .unwrap_or("zh"),
    )?;
    let selected = if probe || inspect || !paths.is_empty() {
        let content = game_content::Content::load(&paths)?;
        let summary = content.summary();
        if inspect {
            if content.opening.geography().is_some() {
                let host = game_session::map_view::MapHost::new(content.opening)?;
                host.view()?;
            } else {
                game_session::LocalSession::from_content(
                    content.opening,
                    "output/unused.json".into(),
                )?;
            }
            println!("{summary}");
            return Ok(AppExit::Success);
        }
        if remote {
            let _: game_protocol::Invitation =
                serde_json::from_slice(&std::fs::read(&args[2]).map_err(|e| e.to_string())?)
                    .map_err(|_| "invalid seat file")?;
            if !content.has_atlas() {
                return Err("remote strategy requires a map".into());
            }
        } else if campaign_args {
            let c = &content.opening;
            if args[0] == "campaign-info" {
                println!(
                    "{}",
                    serde_json::json!({"has_map":content.has_atlas(),"labels":content.country_labels(),"days":c.scenario().days,"flags":c.scenario().countries.iter().map(|k|(k,content.country_flag(k).unwrap_or_else(||atlas::strategy::flag(k)))).collect::<std::collections::BTreeMap<_,_>>(),"date":c.scenario().start,"countries":c.playable().collect::<Vec<_>>(),"scenario":c.digest(),"lock":c.profile().lock_digest()})
                );
                return Ok(AppExit::Success);
            }
            let slot = &args[3];
            if slot.len() != 32 || !slot.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("invalid campaign id".into());
            }
            let root = std::path::Path::new("output/campaigns");
            std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
            let file = root.join(slot).join("world.json");
            let country = args[2].clone();
            let (tick, pending) =
                game_session::campaign_status(c, &file, &country, args[0] == "campaign-new")?;
            if matches!(args[0].as_str(), "campaign-new" | "campaign-check") {
                println!(
                    "{}",
                    serde_json::json!({"tick":tick,"pending":pending,"country":country,"flag":content.country_flag(&country).unwrap_or_else(||atlas::strategy::flag(&country))})
                );
                return Ok(AppExit::Success);
            }
            campaign = Some(Campaign { file, country });
        } else if args.iter().any(|a| {
            !(a.starts_with("--content=")
                || a == "--content-smoke"
                || a.starts_with("--locale=")
                || (probe && content.has_atlas() && a == "--smoke-day"))
        }) {
            return Err(
                "use [--locale=TAG] and repeat --content=PATH for each selected pack".into(),
            );
        }
        if content.opening.geography().is_some() && !content.has_atlas() {
            return Err(
                "the map viewer needs a complete compiled directory or source packs".into(),
            );
        }
        println!("{summary}");
        Some(content)
    } else {
        None
    };
    if selected.is_none()
        && args
            .iter()
            .any(|a| a == "--smoke-day" || a.starts_with("--locale="))
    {
        return Err("--locale and --smoke-day require explicit --content".into());
    }
    let explicit = selected.is_some();
    eprintln!("renderer probe: entering main");
    let rectangle = std::env::args().any(|a| a == "--smoke");
    let bench = benchmark();
    let map = campaign.is_some()
        || selected
            .as_ref()
            .is_some_and(|c| c.opening.geography().is_some())
        || bench
        || std::env::args().any(|a| {
            a == "--battle"
                || a == "--battle-smoke"
                || a.starts_with("--battle=")
                || a == "--army"
                || a.starts_with("--army=")
                || a == "--army-smoke"
                || a == "--map"
                || a == "--map-smoke"
                || a.starts_with("--atlas=")
        });
    let screenshot = if bench {
        None
    } else if probe {
        Some(
            if selected.as_ref().is_some_and(|c| c.has_atlas()) {
                "output/content-map.png"
            } else {
                "output/content-desk.png"
            }
            .to_owned(),
        )
    } else if std::env::args().any(|a| a == "--battle-smoke") {
        Some("output/battle-probe.png".into())
    } else if std::env::args().any(|a| a == "--army-smoke") {
        Some("output/army-probe.png".into())
    } else if std::env::args().any(|a| a == "--map-smoke") {
        Some("output/map-probe.png".into())
    } else if rectangle {
        Some("output/renderer-probe.png".to_owned())
    } else if std::env::args().any(|a| a == "--events-smoke") {
        Some("output/events-probe.png".into())
    } else if std::env::args().any(|a| a == "--engineering-smoke") {
        Some("output/engineering-probe.png".into())
    } else if std::env::args().any(|a| a == "--population-smoke") {
        Some("output/population-probe.png".into())
    } else if std::env::args().any(|a| a == "--freight-smoke") {
        Some("output/freight-probe.png".into())
    } else if std::env::args().any(|a| a == "--factory-smoke") {
        Some("output/factory-probe.png".into())
    } else if std::env::args().any(|a| a == "--cabinet-smoke") {
        Some("output/cabinet-probe.png".into())
    } else if std::env::args().any(|a| a == "--session-smoke") {
        Some("output/industry-probe.png".to_owned())
    } else {
        None
    };
    let visible = screenshot.is_none()
        && !bench
        && args
            .first()
            .is_none_or(|a| a != "remote-probe" && a != "campaign-thread-probe");
    if screenshot.is_some() {
        std::fs::create_dir_all("output").expect("probe output directory");
    }
    let mut app = App::new();
    let expanded = selected
        .as_ref()
        .is_some_and(|c| !c.opening.profile().resources.panels.is_empty());
    app.insert_resource(Selection(selected, locale, campaign));
    app.insert_resource(Probe {
        frames: 0,
        screenshot,
    })
    .insert_resource(WinitSettings::continuous())
    .add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: if explicit {
                "IF Engine".into()
            } else if map {
                "IF Engine · 北海沿岸 · 地图".into()
            } else {
                "IF Engine · 共同走廊 · 工业调度".into()
            },
            resolution: if bench {
                bevy::window::WindowResolution::new(1920, 1080).with_scale_factor_override(1.)
            } else if map {
                (1280, 720).into()
            } else {
                (if expanded { 1304 } else { 960 }, 640).into()
            },
            visible,
            resizable: false,
            ..default()
        }),
        ..default()
    }))
    .add_systems(Update, smoke);
    if map {
        atlas::install(&mut app);
    } else if rectangle {
        app.add_systems(Startup, setup);
    } else {
        app.add_systems(Startup, desk::setup)
            .add_systems(Update, (desk::input, desk::draw).chain());
    }
    Ok(app.run())
}
fn benchmark() -> bool {
    std::env::args().any(|a| a == "--map-bench")
        || (std::env::args().nth(1).as_deref() == Some("campaign-smoke")
            && std::env::var_os("IF_ART_BENCH").is_some())
}

fn main() -> AppExit {
    run().unwrap_or_else(|e| {
        eprintln!("{e}");
        AppExit::error()
    })
}

fn smoke(
    mut commands: Commands,
    mut probe: ResMut<Probe>,
    desk: Option<Res<desk::Desk>>,
    mut exit: MessageWriter<AppExit>,
) {
    if probe.screenshot.is_none() {
        return;
    }
    probe.frames += 1;
    if probe.frames.is_multiple_of(30) && desk.as_ref().is_none_or(|d| d.ready) {
        commands.spawn(Screenshot::primary_window()).observe(
            |event: On<ScreenshotCaptured>,
             probe: Res<Probe>,
             desk: Option<Res<desk::Desk>>,
             mut exit: MessageWriter<AppExit>| {
                let img = event.image.clone().try_into_dynamic().unwrap().to_rgb8();
                let center = img.get_pixel(img.width() / 2, img.height() / 2).0;
                eprintln!("frame {} center {center:?}", probe.frames);
                let pixel = |x: u32, y: u32| {
                    img.get_pixel(x * img.width() / 960, y * img.height() / 640)
                        .0
                };
                let valid = if std::env::var_os("IF_DETAIL_PROBE").is_some() {
                    (440..900).any(|x| (260..550).any(|y| pixel(x, y)[0] > 200))
                        && (65..380).any(|x| (300..440).any(|y| pixel(x, y)[0] > 130))
                } else if let Ok(tab) = std::env::var("IF_COUNCIL_PROBE") {
                    // Sparse receipts may contain just one row. Verify the selected tab,
                    // its icon and actual text in the first record instead of map colors.
                    let left = 18 + 132 * tab.parse::<u32>().unwrap();
                    let lit = |x, y| pixel(x, y)[0] > 190;
                    (left + 8..left + 120).any(|x| (60..68).any(|y| lit(x, y)))
                        && (left + 5..left + 35).any(|x| (68..100).any(|y| lit(x, y)))
                        && (28..198).any(|x| (234..260).any(|y| lit(x, y)))
                        && (217..700).any(|x| (234..260).any(|y| lit(x, y)))
                } else if matches!(
                    probe.screenshot.as_deref(),
                    Some("output/content-map.png" | "output/content-desk.png")
                ) {
                    // Wait for both the title glyphs and the map or region panel.
                    let title = (12..220).any(|x| {
                        (12..58).any(|y| {
                            let [r, g, b] = pixel(x, y);
                            r > 190 && g > 190 && b > 160
                        })
                    });
                    let mut colors = std::collections::BTreeSet::new();
                    // Glyphs may finish before the material pipeline. Sparse labels alone
                    // must not pass a map probe while the raster is still blank.
                    let painted = desk.is_some()
                        || (40..670)
                            .step_by(9)
                            .flat_map(|x| (90..570).step_by(9).map(move |y| pixel(x, y)))
                            .filter(|&rgb| {
                                rgb != pixel(0, 0)
                                    && rgb
                                        .iter()
                                        .zip([20u8, 38, 45])
                                        .any(|(a, b)| a.abs_diff(b) > 2)
                            })
                            .count()
                            > 900;
                    // The exposed fallback frame is brass until the mini mesh appears.
                    let mini = pixel(823, 444);
                    let ready = desk.is_some()
                        || mini
                            .iter()
                            .zip([178u8, 139, 82])
                            .any(|(x, y)| x.abs_diff(y) > 2);
                    title
                        && ready
                        && painted
                        && (80..670).step_by(7).any(|x| {
                            (120..450)
                                .step_by(5)
                                .any(|y| colors.insert(pixel(x, y)) && colors.len() >= 16)
                        })
                } else if probe.screenshot.as_deref() == Some("output/battle-probe.png") {
                    let count = |xs: std::ops::Range<u32>,
                                 ys: std::ops::Range<u32>,
                                 test: fn([u8; 3]) -> bool| {
                        xs.flat_map(|x| ys.clone().map(move |y| pixel(x, y)))
                            .filter(|&p| test(p))
                            .count()
                    };
                    count(30..670, 92..580, |[r, g, b]| r > 180 && g < 95 && b < 80) > 120
                        && count(720..925, 150..218, |[r, g, _]| g > 160 && r < 160) > 50
                        && count(30..670, 92..580, |[r, g, b]| b > 180 && g > 150 && r < 175) > 2000
                } else if probe.screenshot.as_deref() == Some("output/army-probe.png") {
                    let sea = pixel(400, 200);
                    let green = pixel(725, 187);
                    let route = (80..310).any(|x| {
                        (220..410).any(|y| {
                            let p = pixel(x, y);
                            p[0] > 140 && p[1] < 90 && p[2] < 70
                        })
                    });
                    let land = pixel(110, 175);
                    green[1] > 170
                        && sea[2] > 140
                        && sea[2] > sea[0].saturating_add(35)
                        && land[0] > 180
                        && land[0] > land[2].saturating_add(35)
                        && center[0] > 180
                        && center[1] > 150
                        && route
                } else if probe.screenshot.as_deref() == Some("output/map-probe.png") {
                    let sea = pixel(400, 200);
                    let land = pixel(110, 175);
                    let occupied = pixel(565, 460);
                    sea[2] > sea[0].saturating_add(15)
                        && land[0] > land[2]
                        && occupied[2] > occupied[1]
                        && occupied[0] > 110
                } else if desk.as_ref().is_some_and(|d| d.events_test) {
                    pixel(708, 566)[1] > 180
                        && pixel(60, 263)[1] > 50
                        && (70..450).any(|x| (185..220).any(|y| pixel(x, y)[0] > 205))
                } else if desk.as_ref().is_some_and(|d| d.engineering_test) {
                    pixel(708, 566)[1] > 180
                        && pixel(55, 185)[1] > 30
                        && (54..250).any(|x| (176..197).any(|y| pixel(x, y)[1] > 190))
                } else if desk.as_ref().is_some_and(|d| d.population_test) {
                    pixel(708, 566)[1] > 180
                        && pixel(65, 120)[1] > 180
                        && (54..450).any(|x| (176..200).any(|y| pixel(x, y)[0] > 205))
                } else if desk.as_ref().is_some_and(|d| d.freight_test) {
                    pixel(708, 566)[1] > 180
                        && pixel(450, 176)[1] > 155
                        && (54..186).any(|x| (269..292).any(|y| pixel(x, y)[0] > 205))
                } else if desk.as_ref().is_some_and(|d| d.factory_test) {
                    pixel(708, 566)[1] > 180
                        && (670..752).any(|x| (189..215).any(|y| pixel(x, y)[1] > 190))
                        && (319..383).any(|x| (226..255).any(|y| pixel(x, y)[1] > 190))
                } else if desk.as_ref().is_some_and(|d| d.cabinet_test) {
                    pixel(600, 248)[1] > 180
                        && pixel(600, 348)[0] > 200
                        && (590..800).any(|x| (141..170).any(|y| pixel(x, y)[0] > 200))
                } else if desk.is_some() {
                    pixel(708, 566)[1] > 180
                        && pixel(710, 263)[1] > 180
                        && pixel(730, 263)[1] < 150
                        && (598..680).any(|x| (382..416).any(|y| pixel(x, y)[0] > 210))
                } else {
                    center[2] > 130 && center[0] < 100 && center != img.get_pixel(0, 0).0
                };
                if valid {
                    img.save(probe.screenshot.as_ref().unwrap()).unwrap();
                    exit.write(AppExit::Success);
                }
            },
        );
    }
    let frame_limit = if desk.as_ref().is_some_and(|d| d.engineering_test) {
        1200
    } else {
        600
    };
    if probe.frames > frame_limit {
        exit.write(AppExit::error());
    }
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite::from_color(Color::srgb(0.25, 0.55, 0.65), Vec2::new(480.0, 240.0)),
        Transform::default(),
    ));
}
