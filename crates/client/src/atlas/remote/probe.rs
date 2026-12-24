use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

pub(super) struct Run {
    stop: u64,
    start: Option<(Instant, u64)>,
    last: Instant,
    samples: Vec<f64>,
    closing: u32,
    rejoin: Option<u64>,
    last_checked: Option<(u64, u64)>,
}
impl Run {
    pub(super) fn new() -> Self {
        Self {
            stop: std::env::var("IF_ROOM_STOP").unwrap().parse().unwrap(),
            start: None,
            last: Instant::now(),
            samples: vec![],
            closing: 0,
            rejoin: None,
            last_checked: None,
        }
    }
    fn click(net: &mut Link, b: &mut Board, name: &str) {
        if let Some(i) = net.controls(b).iter().position(|(s, _)| *s == name) {
            net.click(b, Vec2::new(490. + 93. * i as f32, 36.));
        } else {
            let i = net
                .actions(b)
                .iter()
                .position(|a| a.0 == name && a.1.is_some())
                .unwrap_or_else(|| panic!("missing button {name} at {}", b.view().tick));
            net.page = i / 6;
            net.click(b, Vec2::new(1040., 260. + 50. * (i % 6) as f32));
        }
    }
    pub(super) fn frame(
        &mut self,
        net: &mut Link,
        b: &mut Board,
        commands: &mut Commands,
        exit: &mut MessageWriter<AppExit>,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64() * 1000.;
        self.last = now;
        if self.start.is_some() && self.closing == 0 {
            self.samples.push(dt);
        }
        if !net.online {
            return;
        }
        let stamp = net.cache.stamp.as_ref().unwrap();
        let d = &net.cache.data;
        let north = b.view().seat == "tide:north";
        let tag = if north { "north" } else { "south" };
        let t = b.view().tick;
        if self.last_checked != Some((stamp.connection, stamp.version)) {
            self.last_checked = Some((stamp.connection, stamp.version));
            for (k, val) in d {
                if k.starts_with("region/") && val["controller"]["slot"] != stamp.government.slot {
                    assert!(val["industry"].is_null() && val["adults"].is_null());
                }
                if k.starts_with("ticket/") {
                    assert_eq!(
                        north,
                        matches!(val["tick"].as_u64().unwrap(), 0 | 1 | 2 | 3 | 144)
                    );
                }
            }
            let goals = &b.view().campaign.as_ref().unwrap().progress;
            assert_eq!(goals.len(), 2);
            assert!(
                goals
                    .iter()
                    .all(|p| p.goal.country.as_ref().is_none_or(|c| c == &b.view().seat))
            );
            assert!(!d.contains_key(if north {
                "unit/relief:reserve"
            } else {
                "unit/relief:guard"
            }));
            if !north && t == 3 {
                std::fs::write("draft-checked", "ok").unwrap();
                assert_eq!(d["diplomacy"]["treaties"].as_array().unwrap().len(), 0);
            }
            if t.is_multiple_of(24) {
                eprintln!("room {tag} hour={t} version={}", stamp.version);
            }
        }
        if net.busy {
            return;
        }
        if d["room"]["started"] != true {
            if net.controls(b).iter().any(|(s, _)| *s == "准备") {
                Self::click(net, b, "准备");
            } else if north && net.controls(b).iter().any(|(s, _)| *s == "开局") {
                Self::click(net, b, "开局");
            }
            return;
        }
        let (start, initial) = *self.start.get_or_insert((now, t));
        if t == self.stop {
            self.closing += 1;
            if self.closing == 1 {
                assert_eq!(
                    d.keys().filter(|k| k.starts_with("ticket/")).count(),
                    if north { 5 } else { 3 }
                );
                if t == b.view().end {
                    assert_eq!(d["state"]["relief"]["account"]["delivered"], 640);
                    assert_eq!(d["state"]["relief"]["account"]["foreign"], 18000);
                    assert_eq!(
                        b.view().campaign.as_ref().unwrap().personal,
                        Some(game_protocol::campaign::Status::Won)
                    );
                }
                for (_, v) in d.iter().filter(|(k, _)| k.starts_with("ticket/")) {
                    assert_eq!(v["receipt"]["decision"], "Applied");
                }
                self.samples.sort_by(f64::total_cmp);
                let n = self.samples.len();
                assert!(n > 0);
                println!(
                    "seat={tag} from={initial} to={t} frames={n} p50_ms={:.2} p95_ms={:.2} hours_per_s={:.2} privacy=ok",
                    self.samples[n / 2],
                    self.samples[n * 95 / 100],
                    (t - initial) as f64 / start.elapsed().as_secs_f64()
                );
                net.tab = if t == b.view().end { 4 } else { 0 };
                net.page = 0;
                b.dirty = true;
            }
            if self.closing == 10 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("{tag}-{t}.png")));
            }
            if self.closing == 50 {
                exit.write(AppExit::Success);
            }
            return;
        }
        if t == 8 && !north {
            match self.rejoin {
                None => {
                    self.rejoin = Some(stamp.connection);
                    net.reconnect();
                    return;
                }
                Some(id) if id != stamp.connection => {
                    std::fs::write("rejoined", "ok").unwrap();
                }
                _ => {}
            }
        }
        if north && t == 3 && !Path::new("draft-checked").exists() {
            return;
        }
        let action = match t {
            0 => Some((true, 1, "进驻选区", "earth:r_bel")),
            1 => Some((true, 0, "投入三成", "earth:r_fra")),
            2 => Some((true, 2, "联合修路", "earth:r_fra")),
            3 => Some((true, 2, "提案", "earth:r_fra")),
            4 => Some((false, 2, "签署", "earth:r_deu")),
            6 => Some((false, 0, "投入三成", "earth:r_deu")),
            144 => Some((true, 0, "恢复生产", "earth:r_fra")),
            145 => Some((false, 0, "恢复生产", "earth:r_deu")),
            _ => None,
        };
        if let Some((host, tab, label, key)) = action {
            let marker = format!("submitted-{t}");
            if host == north {
                if !d
                    .iter()
                    .any(|(k, v)| k.starts_with("ticket/") && v["tick"] == t)
                {
                    b.selected = b.index(key);
                    net.tab = tab;
                    Self::click(net, b, label);
                    return;
                }
                if !north {
                    std::fs::write(&marker, "ok").unwrap();
                }
            } else if !Path::new(&marker).exists() {
                return;
            }
        }
        if north
            && (t != 8 || Path::new("rejoined").exists())
            && d["room"]["seats"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["online"] == true)
        {
            Self::click(net, b, "单步");
        }
    }
}
