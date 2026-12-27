mod asked;
#[cfg(target_os = "linux")]
mod checking;
mod error;
#[cfg(target_os = "linux")]
mod filming;
#[cfg(test)]
#[expect(dead_code)]
mod guide;
mod log;
#[cfg(target_os = "linux")]
mod looking;
#[cfg(target_os = "linux")]
mod shelved;
#[cfg(target_os = "linux")]
mod shipped;
#[cfg(target_os = "linux")]
mod shot;
#[cfg(target_os = "linux")]
mod tested;
#[cfg(target_os = "linux")]
mod told;
#[cfg(target_os = "linux")]
mod worded;

use std::{env, error::Error as Failure, process::ExitCode};

use crate::{
    asked::{Asked, HELP},
    error::Result,
};

#[cfg(target_os = "linux")]
mod here {
    use std::{
        cell::RefCell,
        env,
        ffi::OsStr,
        os::unix::process::CommandExt as _,
        path::{self, Path, PathBuf},
        process::Command,
        rc::Rc,
        time::{Duration, Instant},
    };

    use laurus_runtime::{
        Bound, Capture, Culled, CulledClusters, Deck, Drawn, FRAMES_THE_TRUTH_SETTLES_OVER,
        Folders, Game, GameToMod, Gpu, HeldFor, Lags, Language, Layout, MeetingPlace, Metering,
        Net, NetworkConditions, OnShow, Opened, Reaches, Report, Role, Room, Scenario, Score,
        Scored, Server, Session, Shipping, Size, Spent, SpokenIn, Stage, Step, Streaming, Timed,
        Validation, VoicedIn, account_into, block_into, captured, captured_metered,
        costs_of_a_stage_played, data_home_of_this_person, definitions_written, entry_installed,
        entry_removed, exported_with, hills_into, key_of_this_person, network_played_over,
        pack_made, packed_beside, plain_into, plant_into, reference_written,
        rendezvous_of_this_person, sample_pictured, scene_asked_for,
        scored as scored_against_the_truth, tries_the_mod, upscaler_taken_in, upscalers_for,
        window_for, without_a_window_beside,
    };

    use crate::{
        asked::{Asked, SCENES, Told},
        checking::{checked, checked_over, tells_what_is_broken},
        error::{Error, Result},
        filming::{self, filming_of, grain_told},
        looking::Looking,
        shelved::{cooked, swept},
        shipped::told_of_an_export,
        shot::{shot, spoken_in},
        tested::tested,
        worded::{Translating, worded},
    };

    const EDITOR: &str = "laurus-editor";
    const AS_ANSWERING: &str = "--mcp";
    const AS_OVER: &str = "--over";
    const HALF_OF_THEM: f64 = 0.5;
    const ALL_BUT_THE_LATEST: f64 = 0.95;

    fn staged(
        scene: &Path,
        held_to: Option<u64>,
        (language, voices): (Option<Language>, Option<Language>),
        shows: Option<OnShow>,
    ) -> Result<(Gpu, Stage)> {
        let folders = Folders::of_this_person()?;
        let gpu = without_a_window_beside(&folders, Validation::of_this_build())?;

        if let Some(megabytes) = held_to {
            gpu.hold_to(megabytes << 20);
        }

        let scene = scene_asked_for(scene)?;

        let mut game = spoken_in(language, voices);

        game.shows_sketches(shows == Some(OnShow::Sketches));
        game.shows_solids(shows == Some(OnShow::Solids));
        game.shows_sounds(shows == Some(OnShow::Sounds));

        let stage = Stage::open(&gpu, &scene, &folders, game)?;

        Ok((gpu, stage))
    }

    fn asked_for(scene: Option<PathBuf>) -> Result<Option<PathBuf>> {
        let here = Path::new(".");
        let beside = || packed_beside(&env::current_exe().ok()?);

        let scene = scene
            .or_else(beside)
            .or_else(|| Opened::is_at(here).then(|| here.to_owned()));

        Ok(scene.as_deref().map(scene_asked_for).transpose()?)
    }

    fn becomes_the_editor_that_answers(project: &Path, over: Option<&Path>) -> Result<()> {
        let path = env::current_exe()
            .map_err(|source| Error::NotKnown { source })?
            .with_file_name(EDITOR);

        if !path.is_file() {
            return Err(Error::NoEditor { path });
        }

        let over = over
            .into_iter()
            .flat_map(|game| [OsStr::new(AS_OVER), game.as_os_str()]);
        let source = Command::new(&path)
            .arg(AS_ANSWERING)
            .arg(project)
            .args(over)
            .exec();

        Err(Error::EditorNotStarted { path, source })
    }

    fn definitions_kept_around(scene: &Path) {
        let Some(opened) = Opened::around(scene) else {
            return;
        };

        if let Err(error) = opened.keeps_the_definitions_of(&Game::default().scripting()) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the definitions beside the project's scripts are left as they were"
            );
        }
    }

    fn print_times(spent: &Spent) {
        let Spent {
            timed,
            processor,
            sent,
            culled,
            rays,
            lamps,
            particles,
            decals,
            account: _,
            frames: _,
            grain: _,
        } = spent;
        let whole = timed.iter().map(|one| one.took).sum::<Duration>();

        for Timed { pass, took } in timed {
            println!("{pass:>12} {:7.3} ms", took.as_secs_f64() * 1e3);
        }

        println!("{:>12} {:7.3} ms", "together", whole.as_secs_f64() * 1e3);
        println!(
            "{:>12} {:7.3} ms",
            "processor",
            processor.as_secs_f64() * 1e3
        );
        println!("{:>12} {sent:>7} placings a frame", "sent");

        if let Some(Culled {
            drawn,
            outside,
            hidden,
            clusters,
        }) = culled
        {
            println!(
                "{:>12} {drawn:>7} and not {outside} outside the view and {hidden} hidden",
                "drawn"
            );

            if *clusters != CulledClusters::default() {
                println!(
                    "{:>12} {:>7} of {} triangles and not {} outside the view and {} hidden",
                    "clusters",
                    clusters.drawn,
                    clusters.triangles,
                    clusters.outside,
                    clusters.hidden
                );
            }
        }

        if let Some(lamps) = lamps {
            println!(
                "{:>12} {:>7} lit, {} by maps, {} without room for one, {} waiting and {} left out, {} maps drawn in the last frame",
                "lamps",
                lamps.lit,
                lamps.with_maps,
                lamps.without_room,
                lamps.waiting,
                lamps.left_out,
                lamps.maps_drawn
            );
        }

        if particles.particles > 0 {
            println!(
                "{:>12} {:>7} of {} emitters and {} left out",
                "particles", particles.particles, particles.emitters, particles.left_out
            );
        }

        if decals.drawn > 0 {
            println!(
                "{:>12} {:>7} and {} left out",
                "decals", decals.drawn, decals.left_out
            );
        }

        if let Some(rays) = rays {
            println!(
                "{:>12} {:.1} a pixel on average, {} at most, {} together",
                "rays",
                rays.mean(),
                rays.most,
                rays.total
            );
        }
    }

    fn print_scores(scored: &Scored) {
        let row = |named: &str, score: &Score| {
            println!(
                "{named:>12} {:9.5} {:+8.4} {:9.5}",
                score.error, score.bias, score.flicker
            );
        };

        println!(
            "{:>12} {:>9} {:>8} {:>9}  against the truth of {FRAMES_THE_TRUTH_SETTLES_OVER} frames",
            "frame", "error", "bias", "flicker"
        );

        for score in &scored.scores {
            row(&score.frame.to_string(), score);
        }

        if let Some(mean) = scored.mean() {
            row("mean", &mean);
        }
    }

    fn print_lags(lags: &Lags) {
        let in_milliseconds = |share| lags.at_the_share(share).map(|lag| lag.as_secs_f64() * 1e3);

        if let (Some(middle), Some(late)) = (
            in_milliseconds(HALF_OF_THEM),
            in_milliseconds(ALL_BUT_THE_LATEST),
        ) {
            println!(
                "{} pictures seen {middle:.1} ms after their frame was begun in the middle, {late:.1} ms at the 95th hundredth",
                lags.count()
            );
        }
    }

    fn print_memory(gpu: &Gpu) {
        let Room { most, used } = gpu.room();

        println!("{:>12} {:>7} MB of {} MB", "memory", used >> 20, most >> 20);

        for (name, what) in [
            ("meshes", HeldFor::Meshes),
            ("structures", HeldFor::Structures),
        ] {
            let held: u64 = gpu
                .memory_held()
                .into_iter()
                .filter(|(held, _)| *held == what)
                .map(|(_, bytes)| bytes)
                .sum();

            println!("{name:>12} {:>7} MB", held >> 20);
        }
    }

    fn print_streaming(streaming: Streaming) {
        let Streaming {
            textures,
            shapes,
            room,
            levels_coarser,
            ..
        } = streaming;

        for (kind, of_it) in [("textures", textures), ("meshes", shapes)] {
            if of_it.count > 0 {
                println!(
                    "{:>12} {:>7} MB of {} {kind}, {} MB wanted",
                    "streamed",
                    of_it.held >> 20,
                    of_it.count,
                    of_it.wanted >> 20
                );
            }
        }

        if levels_coarser > 0 {
            println!(
                "{:>12} {levels_coarser} levels coarser, all of them, to keep within {} MB",
                "",
                room >> 20
            );
        }
    }

    fn tell_costs(report: &Report, told: Option<&Told>) -> Result<()> {
        match told {
            Some(Told::Written(into)) => {
                report.writes(into)?;
                println!("{}: what the frames cost", into.display());
            }

            Some(Told::Printed) | None => print!("{report}"),
        }

        Ok(())
    }

    pub fn done(asked: Asked) -> Result<()> {
        match asked {
            Asked::Help | Asked::Version => {}

            Asked::Aspects => {
                for shown in OnShow::all() {
                    println!("{:>15}  {}", shown.name(), shown.said());
                }
            }

            Asked::Bindings { scene } => {
                let game = match asked_for(scene)? {
                    Some(scene) => {
                        Scenario::open(&scene, &Folders::of_this_person()?, Game::default())?.game
                    }

                    None => Game::default(),
                };

                print!("{}", game.world.resource::<Bound>().0.written());
            }

            Asked::Scripting {
                reference,
                definitions,
            } => {
                let scripting = Game::default().scripting();

                if reference.is_none() && definitions.is_none() {
                    print!("{scripting}");
                }

                if let Some(folder) = reference {
                    for written in reference_written(&scripting, &folder)? {
                        println!("{}", written.display());
                    }
                }

                if let Some(folder) = definitions {
                    println!("{}", definitions_written(&scripting, &folder)?.display());
                }
            }

            Asked::TakeIn { brand, from } => {
                let folder = upscaler_taken_in(brand, &from, &Folders::of_this_person()?)?;

                println!("{}", folder.display());
            }

            Asked::New { folder, template } => {
                let name = folder
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();

                let begun = Opened::begun(&folder, &name, template)?;

                println!(
                    "{} opens {}",
                    folder.display(),
                    begun.first_scene()?.display()
                );
            }

            Asked::Entry { installs } => {
                let program = env::current_exe().map_err(|source| Error::NotKnown { source })?;
                let data_home = data_home_of_this_person()?;

                if installs {
                    for path in entry_installed(&program, &data_home)? {
                        println!("wrote {}", path.display());
                    }
                } else {
                    let removed = entry_removed(&program, &data_home)?;

                    if removed.is_empty() {
                        println!("nothing of this game was in the menu");
                    }

                    for path in removed {
                        println!("removed {}", path.display());
                    }
                }
            }

            Asked::NewMod { folder, game } => {
                let name = folder
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .or_else(|| {
                        path::absolute(&folder)
                            .ok()?
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                    })
                    .unwrap_or_default();
                let found = GameToMod::at(&game)?;

                found.begins_a_mod(&folder, &name)?;

                println!("{} is a mod of {}", folder.display(), found.name());
            }

            Asked::Export {
                project,
                into,
                program,
                sizes,
                from_scratch,
                anyway,
                one_file,
            } => {
                let plain = env::current_exe().map_err(|source| Error::NotKnown { source })?;

                let exported = exported_with(
                    &project,
                    &into,
                    &Folders::of_this_person()?,
                    (&plain, program.as_deref()),
                    Shipping {
                        layout: if from_scratch {
                            Layout::Anew
                        } else {
                            Layout::Kept
                        },
                        anyway,
                        one_file,
                    },
                    &mut |line| eprintln!("{line}"),
                )
                .inspect_err(tells_what_is_broken)?;

                print!("{}", told_of_an_export(&exported));

                if let Some(sizes) = sizes {
                    exported.sizes.written(&sizes)?;
                }
            }

            Asked::Check { what, json } => checked(&what, json.as_ref())?,
            Asked::CheckOver { mods, game, json } => checked_over(&mods, &game, json.as_ref())?,
            Asked::Cook { project, json } => cooked(&project, json.as_ref())?,
            Asked::Words {
                at,
                language,
                from,
                into,
                gathering,
                json,
            } => worded(
                &at,
                &Translating {
                    gathering,
                    language,
                    from,
                    into,
                    json,
                },
            )?,
            Asked::Test {
                words,
                reached,
                threads,
                json,
            } => tested(&words, reached.as_ref(), threads, json.as_ref())?,

            Asked::Mcp { project, over } => {
                becomes_the_editor_that_answers(&project, over.as_deref())?;
            }

            Asked::Pack { folder, name, into } => {
                let made = pack_made(
                    &folder,
                    name.as_deref(),
                    into.as_deref(),
                    &Folders::of_this_person()?,
                )?;

                println!(
                    "{}: {} of {} files in {} MB",
                    made.path.display(),
                    made.manifest.name,
                    made.manifest.files.len(),
                    made.bytes >> 20
                );

                let is_a_mod = made.manifest.modifies.is_some();

                for file in &made.missing {
                    if is_a_mod {
                        println!(
                            "{file} is asked for and is not in the mod: the game has to have it"
                        );
                    } else {
                        println!("{file} is asked for and was not found");
                    }
                }

                if is_a_mod
                    && made
                        .manifest
                        .files
                        .keys()
                        .any(|file| file.ends_with(".slang"))
                {
                    println!("a game does not let in the code a mod brings for the graphics card");
                }
            }

            Asked::Sweep {
                unused_for,
                removes,
            } => swept(unused_for, removes)?,

            Asked::Hills {
                into,
                samples,
                number,
            } => {
                hills_into(&into, samples, number)?;
                println!("{}", into.display());
            }

            Asked::Plant {
                plant,
                into,
                number,
            } => {
                plant_into(&into, plant, number)?;
                println!("{}", into.display());
            }

            Asked::Plain { plain, into } => {
                plain_into(&into, plain)?;
                println!("{}", into.display());
            }

            Asked::Block { block, into } => {
                block_into(&into, &block)?;
                println!("{}", into.display());
            }

            Asked::Samples { named } => {
                let folders = Folders::of_this_person()?;

                for sample in named {
                    let into = sample_pictured(sample, Path::new(SCENES), &folders)?;

                    println!("{}", into.display());
                }
            }

            Asked::Views { scene } => {
                let (_, mut stage) = staged(&scene, None, (None, None), None)?;

                for named in stage.views() {
                    println!("{}", named.name);
                }
            }

            Asked::Serve {
                scene,
                port,
                conditions,
                tries,
            } => {
                if let Some(pack) = &tries {
                    tries_the_mod(pack);
                }

                let scene = scene_asked_for(&scene)?;
                let folders = Folders::of_this_person()?;

                let conditions =
                    network_played_over(Role::Hosts { port }, &scene, conditions, &folders)?;

                let mut server = Server::open(&scene, port, &folders)?.over(conditions);
                let mut players = 0;

                println!(
                    "serving {} at {} as {}",
                    scene.display(),
                    server.address(),
                    server.key()
                );

                loop {
                    server.steps();

                    if server.players() != players {
                        players = server.players();
                        println!("{players} playing");
                    }
                }
            }

            Asked::Rendezvous { port } => {
                let mut place = MeetingPlace::open(port, &Folders::of_this_person()?)?;

                println!("meeting at {} as {}", place.address()?, place.key());

                loop {
                    place.turns()?;
                }
            }

            Asked::Window {
                frames,
                is_unpaced,
                network,
                conditions,
                rendezvous,
                scene,
                view,
                shows,
                upscaler,
                latency,
                language,
                voices,
                tape,
                tries,
            } => {
                if let Some(pack) = &tries {
                    tries_the_mod(pack);
                }

                let scene = asked_for(scene)?;

                if (frames.is_some() || tape.is_some()) && scene.is_none() {
                    return Err(Error::NoScene);
                }

                let folders = Folders::of_this_person()?;
                let role = network
                    .map(|wants| {
                        wants.role(rendezvous.or_else(|| rendezvous_of_this_person(&folders)))
                    })
                    .transpose()?;

                let asked_conditions = conditions;
                let conditions = match (role, scene.as_deref()) {
                    (Some(role), Some(scene)) => {
                        network_played_over(role, scene, conditions, &folders)?
                    }

                    _ => NetworkConditions::NONE,
                };
                let request = window_for(scene.as_deref(), &folders);
                let deck = Deck::default();

                let mut session = Session::open(&request, Validation::of_this_build(), &folders)?
                    .upscaled_by(upscaler, &folders)?
                    .with_latency(latency)
                    .with_sound(&request.title)
                    .told_to_a_screen_reader(&request.title);

                if is_unpaced {
                    session = session.unpaced();
                }

                session = session.reaching(Reaches {
                    rendezvous,
                    conditions: asked_conditions,
                });

                if let Some(scene) = scene {
                    if let Some(role) = role {
                        let net = Net::of(role, key_of_this_person(&folders)?)?
                            .over(conditions)
                            .says_its_code(|code| println!("others join this game by {code}"));

                        session = session.begins_with(net);
                    }

                    definitions_kept_around(&scene);

                    let taped_on = tape.is_some().then(|| deck.clone());

                    session.play(&scene, view.as_deref(), folders, move || {
                        let mut game = Game::default();

                        if let Some(deck) = &taped_on {
                            game.is_taped_on(deck);
                        }

                        game.shows_sketches(shows == Some(OnShow::Sketches));
                        game.shows_solids(shows == Some(OnShow::Solids));
                        game.shows_sounds(shows == Some(OnShow::Sounds));

                        if let Some(language) = language {
                            game.world.insert_resource(SpokenIn::This(language));
                        }

                        if let Some(voices) = voices {
                            game.world.insert_resource(VoicedIn::This(voices));
                        }

                        Ok(game)
                    })?;
                }

                let mut looking = Looking::at(shows);

                if let Some(frames) = frames {
                    let mut left = frames;
                    let mut began = Instant::now();

                    while left > 0 {
                        match session.frame_under(&mut looking)? {
                            Step::Closed => return Err(Error::ClosedEarly { left }),
                            Step::Drew(Drawn::Presented) if session.is_playing() => left -= 1,
                            Step::Drew(_) => {}
                        }

                        if left == frames {
                            began = Instant::now();
                            session.forgets_lags();
                        }
                    }

                    if is_unpaced {
                        let took = began.elapsed();

                        println!(
                            "{frames} frames in {:.2} s, {:.2} ms each",
                            took.as_secs_f64(),
                            took.as_secs_f64() * 1e3 / f64::from(frames)
                        );
                    } else {
                        print_lags(session.lags());
                    }
                } else {
                    session.run_under(&mut looking)?;
                }

                if let Some(tape) = tape {
                    deck.tape().write(&tape)?;

                    if deck.has_left_out_a_secret() {
                        println!(
                            "what was typed into a field that hides its letters is not on the tape"
                        );
                    }
                }
            }

            Asked::Film(film) => shot(&film)?,

            Asked::Capture {
                scene,
                view,
                frames,
                pace,
                traced,
                size: [width, height],
                hdr,
                times,
                scored,
                after,
                shows,
                memory,
                upscaler,
                lighting,
                language,
                voices,
                graph,
                costs,
                lasts,
                into,
            } => {
                let started = Instant::now();
                let (gpu, mut stage) = staged(&scene, memory, (language, voices), shows)?;
                let staged = started.elapsed();
                let upscalers = upscalers_for(upscaler, gpu.vendor(), &Folders::of_this_person()?)?;

                stage.play_for(OnShow::played_for(shows, after));
                stage.reveals(shows.and_then(OnShow::reveal));
                stage.shows_where_one_walks(shows == Some(OnShow::Navigation))?;
                stage.lit_by(lighting);

                if let Some(lasts) = lasts {
                    let report =
                        costs_of_a_stage_played(&gpu, &mut stage, Size { width, height }, lasts)?;

                    return tell_costs(&report, costs.as_ref());
                }

                let pace = pace.or(scored.then_some(0.0));
                let (filming, frames) = filming_of(filming::Asked {
                    pace,
                    traced,
                    frames,
                    shows,
                });

                let capture = Capture {
                    view: view.as_deref(),
                    size: Size { width, height },
                    frames,
                    filming,
                    hdr,
                    upscalers: pace.is_some().then_some(&upscalers),
                    accounts: graph.is_some(),
                    counts_rays: false,
                    peeks_at: None,
                    into: &into,
                };

                if scored {
                    let scores = scored_against_the_truth(&gpu, &mut stage, &capture)?;

                    print_scores(&scores);

                    if times {
                        print_times(&scores.spent);
                    }

                    return Ok(());
                }

                let metering = costs
                    .is_some()
                    .then(|| Rc::new(RefCell::new(Metering::begins())));

                let spent = match &metering {
                    Some(metering) => {
                        captured_metered(&gpu, &mut stage, &capture, Rc::clone(metering))?
                    }

                    None => captured(&gpu, &mut stage, &capture)?,
                };

                println!(
                    "{}: {} frames in {:.1} s, the scene brought in in {:.1} s",
                    into.display(),
                    spent.frames,
                    (started.elapsed() - staged).as_secs_f32(),
                    staged.as_secs_f32()
                );

                if let Some(grain) = spent.grain {
                    println!("{}", grain_told(grain, filming));
                }

                if let Some((graph, account)) = graph.zip(spent.account.as_ref()) {
                    account_into(&graph, account)?;
                    println!("{}: the graph of the last frame", graph.display());
                }

                if times {
                    print_times(&spent);
                    print_memory(&gpu);
                    print_streaming(stage.streaming());
                }

                if let Some(metering) = metering {
                    let report = metering.borrow().report_of_a_capture(
                        &gpu,
                        &mut stage,
                        capture.size,
                        &spent,
                    );

                    tell_costs(&report, costs.as_ref())?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod here {
    use crate::{
        asked::Asked,
        error::{Error, Result},
    };

    pub fn done(asked: Asked) -> Result<()> {
        match asked {
            Asked::Help | Asked::Version => Ok(()),
            _ => Err(Error::NotOnThisSystem),
        }
    }
}

fn print_causes(error: &dyn Failure) {
    let mut cause = error.source();

    while let Some(because) = cause {
        eprintln!("  because {because}");
        cause = because.source();
    }
}

#[inline(never)]
fn run() -> Result<()> {
    log::heard()?;

    let asked = Asked::by(env::args().skip(1))?;

    match asked {
        Asked::Help => println!("{HELP}"),
        Asked::Version => println!("laurus {}", env!("CARGO_PKG_VERSION")),
        _ => {}
    }

    here::done(asked)
}

fn main() -> ExitCode {
    if let Some(refused) = laurus_runtime::refused_by_the_processor("laurus") {
        return refused;
    }

    let Err(error) = run() else {
        return ExitCode::SUCCESS;
    };

    eprintln!("laurus: {error}");
    print_causes(&error);

    ExitCode::FAILURE
}
