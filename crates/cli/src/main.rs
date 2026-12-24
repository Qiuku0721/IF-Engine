mod author;
mod mods;
use game_content::{LockedPack, Result, load_locked, load_packs, read_fixture};
use game_sim::hourly::{Engine, SeatId};
use game_sim::{Execution, Simulation};
use std::{env, path::PathBuf, process};
use std::{fs, io::Write};

fn paths(args: &[String]) -> Vec<PathBuf> {
    args.iter().map(PathBuf::from).collect()
}
fn read(path: &str) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}
fn write_new(path: &str, data: &str) -> Result<()> {
    let mut file = fs::File::create_new(path).map_err(|e| format!("{path}: {e}"))?;
    file.write_all(data.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("{path}: {e}"))
}

fn hourly(mut engine: Engine, days: &str, output: &str) -> Result<()> {
    let days = days.parse::<u64>().map_err(|_| "expected number of days")?;
    let initial = engine.view(SeatId(0))?;
    let target = if days == 0 {
        initial.next_tick
    } else {
        (initial.next_tick / 24)
            .checked_add(days)
            .and_then(|d| d.checked_mul(24))
            .filter(|&t| t <= initial.end_tick)
            .ok_or("past end of campaign")?
    };
    for _ in initial.next_tick..target {
        engine.step(&[], None)?;
    }
    let v = engine.view(SeatId(0))?;
    println!(
        "tick={} government={:?} treasury={} choices={:?}",
        v.next_tick, v.government, v.authority.available, v.authority.choices
    );
    if let Some(fiscal) = &v.fiscal {
        println!("fiscal={}", serde_json::to_string(fiscal).unwrap());
        for region in &v.regions {
            if let Some(report) = &region.daily {
                println!("{}={}", region.name, serde_json::to_string(report).unwrap());
            }
        }
    }
    for region in &v.regions {
        if let Some(p) = &region.population {
            println!(
                "population {}={}",
                region.name,
                serde_json::to_string(p).unwrap()
            );
        }
    }
    if let Some(w) = &v.engineering {
        println!("engineering={}", serde_json::to_string(w).unwrap());
    }
    for region in &v.regions {
        if let Some(f) = &region.facility {
            println!(
                "facility {}={}",
                region.name,
                serde_json::to_string(f).unwrap()
            );
        }
    }
    if let Some(events) = &v.events {
        println!("inbox={}", serde_json::to_string(events).unwrap());
    }
    println!(
        "rules={}",
        serde_json::to_string(&engine.rule_diagnostics()).unwrap()
    );
    for order in &v.orders {
        println!("freight={}", serde_json::to_string(order).unwrap());
    }
    println!("events={:?}", engine.events_log());
    println!("world={}", engine.state_digest()?);
    write_new(output, &engine.save_json()?)
}

fn choose(engine: &mut Engine, seat: SeatId, instance: u64, key: &str) -> Result<()> {
    use game_sim::hourly::{ChooseEvent, Decision};
    let view = engine.view(seat)?;
    let option = view
        .events
        .as_ref()
        .and_then(|v| v.pending.iter().find(|e| e.instance == instance))
        .and_then(|e| e.options.iter().find(|o| o.key == key))
        .ok_or("unknown pending event or option")?;
    if !option.available {
        return Err(option
            .reason
            .clone()
            .unwrap_or_else(|| "option unavailable".into()));
    }
    let receipt = engine.step_event(
        seat,
        ChooseEvent {
            request: engine.next_request(seat)?,
            government: view.government,
            instance,
            option: option.index,
        },
    )?;
    if receipt.decision != Decision::Applied {
        return Err(format!("choice rejected: {:?}", receipt.decision));
    }
    Ok(())
}

fn event_choose(args: &[String]) -> Result<()> {
    let c = load_packs(&paths(&args[6..]))?;
    let seat = SeatId(
        c.scenario()
            .countries
            .iter()
            .position(|k| k == &args[2])
            .ok_or("unknown country")? as u32,
    );
    let mut engine = Engine::restore_json(c, &read(&args[1])?)?;
    let instance = args[3]
        .parse::<u64>()
        .map_err(|_| "invalid event instance")?;
    choose(&mut engine, seat, instance, &args[4])?;
    write_new(&args[5], &engine.save_json()?)?;
    println!(
        "{}",
        serde_json::to_string(&engine.view(seat)?.events).unwrap()
    );
    Ok(())
}

fn army_run(args: &[String]) -> Result<()> {
    use game_sim::hourly::{ArmyOrder, Decision, SetArmy};
    let c = load_packs(&paths(&args[1..2]))?;
    if args[0] != "ai-run" && c.army().is_none() {
        return Err("expected army scenario".into());
    }
    let seat = SeatId(
        c.scenario()
            .countries
            .iter()
            .position(|k| k == &args[2])
            .ok_or("unknown country")? as u32,
    );
    let hours = args[3].parse::<u64>().map_err(|_| "invalid hours")?;
    let mut engine = match args.get(5).map(String::as_str) {
        None | Some("-") => Engine::new(c.clone())?,
        Some(file) => Engine::restore_json(c.clone(), &read(file)?)?,
    };
    let view = engine.view(seat)?;
    if hours > view.end_tick - view.next_tick {
        return Err("past end of campaign".into());
    }
    if let Some(file) = args.get(6) {
        if hours == 0 {
            return Err("order needs at least one hour".into());
        }
        let r = if args[0] == "ai-run" {
            let order = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
            engine.step_control(
                seat,
                game_sim::hourly::SetControl {
                    request: engine.next_request(seat)?,
                    government: view.government,
                    order,
                },
            )?
        } else if args[0] == "diplomacy-run" {
            let order = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
            engine.step_diplomacy(
                seat,
                game_sim::hourly::SetDiplomacy {
                    order,
                    government: view.government,
                    request: engine.next_request(seat)?,
                },
            )?
        } else if args[0] == "joint-run" {
            let order = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
            engine.step_joint(
                seat,
                game_sim::hourly::SetJoint {
                    government: view.government,
                    request: engine.next_request(seat)?,
                    order,
                },
            )?
        } else if args[0] == "tech-run" {
            let order = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
            engine.step_technology(
                seat,
                game_sim::hourly::SetTechnology {
                    government: view.government,
                    request: engine.next_request(seat)?,
                    order,
                },
            )?
        } else {
            let order: ArmyOrder = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
            engine.step_army(
                seat,
                SetArmy {
                    government: view.government,
                    request: engine.next_request(seat)?,
                    order,
                },
            )?
        };
        if r.decision != Decision::Applied {
            return Err(format!("{} order: {:?}", args[0], r.decision));
        }
    }
    if args[0] == "ai-run" {
        let stop = engine.auto_advance(
            seat,
            hours - u64::from(args.len() == 7),
            game_sim::Execution::Serial,
        )?;
        println!(
            "ai={}",
            serde_json::to_string(&engine.ai_view(seat)?).unwrap()
        );
        println!("stop={stop:?}");
        println!("world={}", engine.state_digest()?);
        return write_new(&args[4], &engine.save_json()?);
    } else {
        for _ in u64::from(args.len() == 7)..hours {
            engine.step(&[], None)?;
        }
    }
    if let Some(v) = engine.diplomacy_view(seat)? {
        println!("diplomacy={}", serde_json::to_string(&v).unwrap());
    }
    if let Some(v) = engine.joint_view(seat)? {
        println!("joint={}", serde_json::to_string(&v).unwrap());
        let state = engine.view(seat)?;
        println!("freight={}", serde_json::to_string(&state.orders).unwrap());
        for region in &state.regions {
            if let Some(f) = &region.facility {
                println!(
                    "facility {}={}",
                    region.name,
                    serde_json::to_string(f).unwrap()
                );
            }
        }
    }
    if let Some(v) = engine.technology_view(seat)? {
        println!("technology={}", serde_json::to_string(&v).unwrap());
        println!(
            "fiscal={}",
            serde_json::to_string(&engine.view(seat)?.fiscal).unwrap()
        );
    }
    let army = engine.army_view(seat)?.unwrap();
    if let Some(b) = &army.battle {
        println!(
            "battle active={} fronts={} occupations={:?} inbound={:?}",
            b.active,
            b.front.len(),
            b.occupations,
            b.inbound
        );
        for u in &b.units {
            println!("report={u:?}");
        }
    }
    for u in &army.units {
        println!(
            "unit={} {} at={} {} {:?} personnel={}/{} equipment={}/{} march={:?} reform_until={:?}",
            u.id.0,
            u.key,
            c.scenario().regions[u.position.0 as usize].id,
            u.template,
            u.posture,
            u.personnel,
            u.establishment,
            u.equipment,
            u.required_equipment,
            u.march,
            u.reform_until
        );
    }
    println!(
        "commands={:?} tick={} world={}",
        army.commands,
        engine.view(seat)?.next_tick,
        engine.state_digest()?
    );
    write_new(&args[4], &engine.save_json()?)
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let content = match args.first().map(String::as_str) {
        Some("author") => return author::run(&args[1..]),
        Some("mods") => return mods::run(&args[1..]),
        Some("ui-info") if args.len()>=3 => {
            let locale=game_content::locale_tag(&args[1])?;
            let c=load_packs(&paths(&args[2..]))?;
            let ui=&c.profile().resources;
            let sizes=|assets:&std::collections::BTreeMap<String,game_content::Picture>| assets.iter()
                .map(|(k,v)|(k.clone(),[v.width,v.height])).collect::<std::collections::BTreeMap<_,_>>();
            println!("{}",serde_json::json!({"locale":locale,"locales":ui.locales().collect::<Vec<_>>(),
                "texts":ui.localized(&locale),"panels":ui.panels,"images":sizes(&ui.images),"icons":sizes(&ui.icons),"sources":ui.sources}));
            return Ok(());
        }
        Some("content-info") if args.len()>=2 => {
            let content = game_content::Content::load(&paths(&args[1..]))?;
            println!("{}",content.summary());
            return Ok(());
        }
        Some("compile") if args.len()>=3 => {
            let content = game_content::Content::load(&paths(&args[2..]))?;
            content.export(args[1].as_ref())?;
            println!("{}",content.summary());
            return Ok(());
        }
        Some("diplomacy-compile") if (6..=7).contains(&args.len())=>{
            let base=game_content::map::compile_file(args[1].as_ref(),&args[4],512,None)?;
            let people=args.get(6).map(|file|serde_json::from_str(&read(file)?).map_err(|e|e.to_string())).transpose()?;
            let joint=base.with_joint_population(game_content::joint::JointPack::load(args[2].as_ref())?,people)?;
            return joint.with_diplomacy(game_content::diplomacy::DiplomacyBook::load(args[3].as_ref())?)?.export(args[5].as_ref());
        }
        Some("joint-compile") if args.len()==5=>{
            let base=game_content::map::compile_file(args[1].as_ref(),&args[3],512,None)?;
            return base.with_joint(game_content::joint::JointPack::load(args[2].as_ref())?)?.export(args[4].as_ref());
        }
        Some("tech-compile") if args.len()==6=>{
            let base=game_content::map::compile_file(args[1].as_ref(),&args[4],512,None)?;
            let battle=base.with_battle(game_content::battle::BattlePack::load(args[2].as_ref())?)?;
            let scenario=battle.with_technology(game_content::technology::TechnologyPack::load(args[3].as_ref())?)?;
            return scenario.export(args[5].as_ref());
        }
        Some("battle-compile") if args.len()==5=>{
            let base=game_content::map::compile_file(args[1].as_ref(),&args[3],512,None)?;
            return base.with_battle(game_content::battle::BattlePack::load(args[2].as_ref())?)?.export(args[4].as_ref());
        }
        Some("army-compile") if args.len()==5=>{
            let base=game_content::map::compile_file(args[1].as_ref(),&args[3],512,None)?;
            return base.with_army(game_content::army::ArmyPack::load(args[2].as_ref())?)?.export(args[4].as_ref());
        }
        Some("ai-run"|"diplomacy-run"|"army-run"|"tech-run"|"joint-run") if (5..=7).contains(&args.len())=>return army_run(&args),
        Some("mapc"|"map-release") if (4..=6).contains(&args.len())=>{
            let block=args.get(4).map_or(Ok(512),|s|s.parse().map_err(|_|"invalid block"))?;
            let map=game_content::map::compile_file(args[1].as_ref(),&args[2],block,args.get(5).map(AsRef::as_ref))?;
            println!("{} regions, {} segments, {} warnings, {:?}",map.opening.scenario().regions.len(),map.atlas.raster.segments.len(),map.report.warnings.len(),map.report.signature);
            if args[0]=="map-release"{map.check_release()?;}
            return map.export(args[3].as_ref());
        }
        Some("map-compare") if args.len()==3=>{
            let a=game_content::map::Compiled::load(args[1].as_ref())?;
            let b=game_content::map::Compiled::load(args[2].as_ref())?;
            a.atlas.signature.compatible(&b.atlas.signature)?;
            println!("compatible maps, same appearance={}",a.atlas.signature.appearance==b.atlas.signature.appearance);
            return Ok(());
        }
        Some("map-run") if args.len()==4||args.len()==5=>{
            let c=load_packs(&paths(&args[1..2]))?;
            if c.geography().is_none(){return Err("expected compiled map".into());}
            let engine=if let Some(save)=args.get(4){Engine::restore_json(c,&read(save)?)?}else{Engine::new(c)?};
            return hourly(engine,&args[2],&args[3]);
        }
        Some("check")=> {
            let c=load_packs(&paths(&args[1..]))?;
            println!("{}",serde_json::to_string_pretty(c.profile()).unwrap());
            println!("content={}",c.digest());
            return Ok(());
        }
        Some("lock") if args.len()>=3=>{
            let c=load_packs(&paths(&args[2..]))?;
            return write_new(&args[1],&serde_json::to_string_pretty(&c.profile().packs).unwrap());
        }
        Some("verify-lock") if args.len()>=3=>{
            let lock:Vec<LockedPack>=serde_json::from_str(&read(&args[1])?).map_err(|e|e.to_string())?;
            let c=load_locked(&paths(&args[2..]),Some(&lock))?;
            println!("verified {} packs, content={}",lock.len(),c.digest());
            return Ok(());
        }
        Some("inspect") if args.len()==2=>{
            match Engine::inspect_json(&read(&args[1])?)? {
                Some(info)=>println!("{}",serde_json::to_string_pretty(&info).unwrap()),
                None=>println!("industry-1: migrate with resume and the original packs"),
            }
            return Ok(());
        }
        Some("event-choose") if args.len()>=7=>return event_choose(&args),
        Some("hourly") if args.len()>=4=>return hourly(Engine::new(load_packs(&paths(&args[3..]))?)?,&args[1],&args[2]),
        Some("resume") if args.len()>=5=>{
            let json=read(&args[1])?;
            let info=Engine::inspect_json(&json)?;
            let c=load_locked(&paths(&args[4..]),info.as_ref().map(|i|i.packs.as_slice()))?;
            return hourly(Engine::restore_json(c,&json)?,&args[2],&args[3]);
        }
        Some("fixture") => {
            read_fixture(&PathBuf::from(
                args.get(1).ok_or("fixture requires a file")?,
            ))?
            .0
        }
        Some("packs") => load_packs(&args[1..].iter().map(PathBuf::from).collect::<Vec<_>>())?,
        _ => return Err("usage: game-cli author help | mods help | ui-info LOCALE INPUT... | content-info INPUT... | compile NEW_DIR INPUT... | ai-run LOGIC COUNTRY HOURS NEW [SAVE|- [CONTROL]] | diplomacy-compile MAP JOINT DIPLOMACY DATE NEW_DIR [POPULATION] | diplomacy-run LOGIC COUNTRY HOURS NEW [SAVE|- [ORDER]] | joint-compile MAP PACK DATE NEW_DIR | joint-run LOGIC COUNTRY HOURS NEW [SAVE|- [ORDER]] | tech-compile MAP BATTLE TECHNOLOGY DATE NEW_DIR | tech-run LOGIC COUNTRY HOURS NEW [SAVE|- [ORDER]] | battle-compile MAP BATTLE DATE NEW_DIR | army-compile MAP ARMY DATE NEW_DIR | army-run LOGIC COUNTRY HOURS NEW [SAVE|- [ORDER]] | mapc|map-release FILE DATE NEW_DIR [BLOCK [STYLE]] | map-compare DIR DIR | map-run LOGIC DAYS NEW [SAVE] | fixture FILE | packs DIR... | check DIR... | lock NEW DIR... | verify-lock FILE DIR... | inspect SAVE | event-choose SAVE COUNTRY INSTANCE OPTION NEW INPUT... | hourly DAYS NEW DIR... | resume SAVE DAYS NEW DIR...".into()),
    };
    let ticks = u64::from(content.scenario().days) * 24;
    let mut sim = Simulation::new(content)?;
    println!("rules=legacy-v1 content={}", sim.content_digest());
    for _ in 0..ticks {
        if let Some(day) = sim.step(Execution::Parallel)? {
            println!(
                "{}",
                serde_json::to_string(&day).map_err(|e| e.to_string())?
            );
        }
    }
    println!("world={}", sim.state_digest());
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        process::exit(1);
    }
}
