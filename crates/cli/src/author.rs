//! Author tools are clients of the catalog, host and normal save/restore path.
use game_content::{Content, Result, mods::Catalog, valid_pack_id};
use game_sim::hourly::{Engine, SeatId, View};
use serde_json::{Value, json};
use std::{fs, path::Path};

const HELP: &str = "game-cli author
  new mill|harbor PACK_ID NEW_DIR [DAY MIN_STOCK GRANT BASIS_POINTS TITLE]
  check PACKS PROJECT
  test PACKS PROJECT DAYS NEW_DIR
  preview PACKS PROJECT EVENT_ID DAY NEW_DIR
  export PACKS PROJECT NEW_DIR
PROJECT is a directory containing manifest.toml or an explicit TOML file.
Test advances whole days (0 for opening).
Preview seeks a choice on DAY (1-based), then runs each branch through the following day.
New projects use world.base. Export preserves only this pack's source inputs. See docs/author-guide.md.";

// Only publish a new directory after the entire operation succeeds.
fn publish(dest: &str, build: impl FnOnce(&Path) -> Result<Value>) -> Result<Value> {
    let dest = Path::new(dest);
    if dest.exists() || dest.file_name().is_none() {
        return Err(format!("{}: choose a new directory", dest.display()));
    }
    let parent = dest.parent().unwrap();
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let stage = parent.join(format!(".author-{}", std::process::id()));
    fs::create_dir(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    let result = build(&stage).and_then(|report| {
        fs::rename(&stage, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        Ok(report)
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

fn write(dir: &Path, file: &str, text: &str) -> Result<()> {
    super::write_new(dir.join(file).to_str().ok_or("invalid output path")?, text)
}

fn template(kind: &str, id: &str, dir: &Path, fields: &[&str]) -> Result<Value> {
    if !valid_pack_id(id) {
        return Err("invalid pack id, use lowercase names like studio.grain".into());
    }
    let (dep, region, resource, title) = match kind {
        "mill" => ("world.base@^1", "earth:r_fra", "earth:grain", "粮食储备"),
        "harbor" => ("world.base@^1", "earth:r_gbr", "earth:grain", "港口补给"),
        _ => return Err(HELP.into()),
    };
    let number = |s: &str, field: &str| {
        s.parse::<i64>()
            .map_err(|_| format!("{field}: expected integer"))
    };
    let (day, stock, grant, bp, title) = match fields {
        [] => (2, 0, 20, 5000, title),
        [d, m, g, b, t] => (
            number(d, "days")?,
            number(m, "stock")?,
            number(g, "delta")?,
            number(b, "basis_points")?,
            *t,
        ),
        _ => return Err(HELP.into()),
    };
    let key = format!("{id}:supply");
    let manifest = format!(
        "format = 3\nid = \"{id}\"\nversion = \"1.0.0\"\napi_version = 1\ndepends = [\"{dep}\"]\nextensions = \"events.json\"\n"
    );
    let rules = json!({"rules":{
        "narrative_limit":5, "narrative_gap_days":10, "variables":{},
        "events":[{
            "id":key,"root":key,"title":title,"region":region,"hook":"day_start","kind":"agenda",
            "days":[day,day],"every_days":1,"cooldown_days":0,"max_fires":1,"priority":10,"lifetime_days":2,
            "when":{"type":"compare","query":{"type":"stock","region":region,"resource":resource},"op":"ge","value":stock},
            "options":[
                {"id":format!("{id}:grant"),"title":format!("立即调整库存 {grant:+} 箱"),"when":{"type":"always"},
                 "effects":[{"type":"resource","region":region,"resource":resource,"delta":grant}]},
                {"id":format!("{id}:shift"),"title":format!("连续两天调整产量 {bp:+} 基点"),"when":{"type":"always"},
                 "effects":[{"type":"production","region":region,"resource":resource,"basis_points":bp,"days":2}]}
            ]
        }]
    }});
    write(dir, "manifest.toml", &manifest)?;
    write(
        dir,
        "events.json",
        &serde_json::to_string_pretty(&rules).unwrap(),
    )?;
    Ok(json!({"id":id,"event":key,"day":day,"region":region,"resource":resource}))
}

fn advance(engine: &mut Engine, until: u64) -> Result<()> {
    let view = engine.view(SeatId(0))?;
    if until > view.end_tick || until < view.next_tick {
        return Err(format!(
            "expected tick {}..{}",
            view.next_tick, view.end_tick
        ));
    }
    for _ in view.next_tick..until {
        engine.step(&[], None)?;
    }
    Ok(())
}

fn snapshot(view: &View, region: &str) -> Value {
    let site = view.regions.iter().find(|r| r.name == region);
    json!({"tick":view.next_tick,"cash":view.authority.available,"primary":view.primary,
        "industry":site.and_then(|r|r.industry.as_ref()),"daily":site.and_then(|r|r.daily.as_ref()),
        "state":view.events.as_ref().map(|v|&v.region_state)})
}

fn preview(
    content: &Content,
    dir: &Path,
    mut engine: Engine,
    key: &str,
    day: u32,
) -> Result<Value> {
    let c = &content.opening;
    let event = c
        .extensions()
        .rules
        .as_ref()
        .and_then(|r| r.events.iter().find(|e| e.id == key))
        .ok_or_else(|| format!("unknown event {key}, see author check"))?;
    let end = u64::from(day) * 24;
    if day == 0 || day > c.scenario().days {
        return Err(format!("day must be 1..{}", c.scenario().days));
    }
    advance(&mut engine, end - 24)?;
    write(dir, "before.json", &engine.save_json()?)?;
    // Seek by hour so a one-day agenda is still selectable. Never force fire.
    for tick in end - 24..end {
        engine.step(&[], None)?;
        for (i, country) in c.scenario().countries.iter().enumerate() {
            let seat = SeatId(i as u32);
            let view = engine.view(seat)?;
            let Some(pending) = view.events.as_ref().and_then(|v| {
                v.pending
                    .iter()
                    .find(|p| p.key == key && p.opened >= end - 24)
            }) else {
                continue;
            };
            let save = engine.save_json()?;
            write(dir, "pending.json", &save)?;
            let mut branches = Vec::new();
            for opt in &pending.options {
                let mut branch = json!({"option":opt});
                if opt.available && tick + 1 < view.end_tick && tick + 1 < pending.expires {
                    let mut fork = Engine::restore_json(c.clone(), &save)?;
                    super::choose(&mut fork, seat, pending.instance, &opt.key)?;
                    branch["immediate"] = snapshot(&fork.view(seat)?, &event.region);
                    advance(&mut fork, (end + 24).min(view.end_tick))?;
                    let file = format!("branch-{}.json", opt.index);
                    write(dir, &file, &fork.save_json()?)?;
                    branch["save"] = json!(file);
                    branch["result"] = snapshot(&fork.view(seat)?, &event.region);
                    branch["world"] = json!(fork.state_digest()?);
                } else {
                    branch["skipped"] =
                        json!(opt.reason.as_deref().unwrap_or("no time left to choose"));
                }
                branches.push(branch);
            }
            return Ok(
                json!({"event":key,"title":event.title,"region":event.region,"country":country,
                "instance":pending.instance,"initial":snapshot(&view,&event.region),
                "diagnostic":engine.rule_diagnostics().iter().find(|d|d.key==key),"branches":branches}),
            );
        }
    }
    write(dir, "day.json", &engine.save_json()?)?;
    Ok(json!({"event":key,"title":event.title,"branches":[],
        "diagnostic":engine.rule_diagnostics().iter().find(|d|d.key==key),
        "message":"No new pending item. Check days, hook, kind, conditions, budget and feasible options.",
        "records":engine.rule_records().iter().filter(|r|r.event==key).collect::<Vec<_>>() }))
}

fn execute(args: &[&str]) -> Result<Value> {
    let (op, packs, root, tail) = match args {
        ["new", kind, id, dest, fields @ ..] => {
            return publish(dest, |dir| template(kind, id, dir, fields));
        }
        [op, packs, root, tail @ ..] => (*op, Path::new(packs), Path::new(root), tail),
        _ => return Err(HELP.into()),
    };
    let resolved = Catalog::discover(packs)?
        .project(root)
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let content = &resolved.content;
    let map = content.map_report().ok_or(
        "new mods require world.base, schematic scenarios are for compatibility tests only",
    )?;
    let opening = map.opening.as_ref().ok_or("missing compiled opening")?;
    let mut changes = serde_json::Map::new();
    for (id, row) in &opening.regions {
        let base = &map.history[id];
        if row.owner != base.owner || row.controller != base.controller {
            changes.insert(
                id.clone(),
                json!({"base":{"owner":base.owner,"controller":base.controller},"opening":row}),
            );
        }
    }
    let c = &content.opening;
    let mut report = json!({"scenario":c.digest(),"lock":c.profile().lock_digest(),"order":resolved.profile.order});
    report["map"] = json!({"version":map.signature.version,"topology":c.geography().map(|g|g.topology()),"date":opening.date,"regions":opening.regions.len(),"changes":changes});
    match (op, tail) {
        ("check", []) => {
            Engine::new(c.clone())?;
            report["countries"] = json!(c.scenario().countries);
            report["date"] = json!(c.scenario().start);
            report["manifests"] = json!(resolved.profile.manifests);
            report["days"] = json!(c.scenario().days);
            report["regions"] = json!(
                c.scenario()
                    .regions
                    .iter()
                    .map(|r| &r.id)
                    .collect::<Vec<_>>()
            );
            report["resources"] = json!(c.scenario().resources);
            report["events"] = json!(
                c.extensions()
                    .rules
                    .iter()
                    .flat_map(|b| &b.events)
                    .map(|r| json!({"id":r.id,"title":r.title,"days":r.days,"kind":r.kind}))
                    .collect::<Vec<_>>()
            );
            Ok(report)
        }
        ("export", [dest]) => publish(dest, |dir| {
            let manifest = resolved.profile.copy_project(root, dir)?;
            let copy = Catalog::discover(packs)?.project(&manifest)?;
            if copy.profile != resolved.profile {
                return Err("export lock mismatch".into());
            }
            Engine::new(copy.content.opening)?;
            Ok(report)
        }),
        ("test", [_, _]) | ("preview", [_, _, _]) => {
            let day = tail[tail.len() - 2]
                .parse::<u32>()
                .map_err(|_| "expected day number")?;
            publish(tail.last().unwrap(), |dir| {
                let bundle = dir.join("bundle");
                content.export(&bundle)?;
                let loaded = Content::load(&[bundle])?;
                if loaded.summary() != content.summary() {
                    return Err("test bundle mismatch".into());
                }
                let mut engine = Engine::new(loaded.opening.clone())?;
                if op == "test" {
                    advance(&mut engine, u64::from(day) * 24)?;
                    write(dir, "test.json", &engine.save_json()?)?;
                    report["tick"] = json!(u64::from(day) * 24);
                    report["diagnostics"] = json!(engine.rule_diagnostics());
                    report["world"] = json!(engine.state_digest()?);
                } else {
                    report["preview"] = preview(&loaded, dir, engine, tail[0], day)?;
                }
                write(
                    dir,
                    "report.json",
                    &serde_json::to_string_pretty(&report).unwrap(),
                )?;
                Ok(report)
            })
        }
        _ => Err(HELP.into()),
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), [] | ["help" | "--help"]) {
        println!("{HELP}");
    } else {
        println!("{}", execute(&args)?);
    }
    Ok(())
}
