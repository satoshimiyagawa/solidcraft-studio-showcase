wit_bindgen::generate!({ path: "wit", world: "command-plugin", generate_all });
mod animation;
mod studio;
mod performance;
use craft::plugin::{clock, commands, control, files, log};
use craft::host::limits;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::TAU;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PREVIOUS_PREVIEW_VERSION: &str = "0.2.2";
const PREVIOUS_UNIFIED_VERSION: &str = "0.2.1";
const PREVIOUS_UI_VERSION: &str = "0.2.0";
const PREVIOUS_RELEASE_VERSION: &str = "0.1.7";
const PREVIOUS_COLOR_VERSION: &str = "0.1.6";
const PREVIOUS_STAGE_VERSION: &str = "0.1.5";
const PREVIOUS_HIGH_FRAME_VERSION: &str = "0.1.4";
const PREVIOUS_PROFILE_VERSION: &str = "0.1.3";
const PREVIOUS_DELTA_VERSION: &str = "0.1.2";
const PREVIOUS_ENCODER_VERSION: &str = "0.1.1";
const PREVIOUS_MOTION_VERSION: &str = "0.1.0";
const SHOWCASE_MAX_FRAMES: usize = 48;
const FILE_LIMIT: usize = 1024 * 1024; // craft-plugin::MAX_JSON_BYTES (v0.55.0)
const MAX_FRAMES: usize = 120;
// Long Job grants at least 1,048,576 calls with the default 256-call manifest.
// Reserve the remaining calls for cancellation, limits queries, progress and I/O.
const POLL_BUDGET: u32 = 900_000;
const FRAME_RESERVE: u32 = 100_000;
const FUEL_RESERVE: u64 = 50_000_000_000;
const TIME_RESERVE_MS: u64 = 15_000;
const GIF_FUEL_RESERVE: u64 = 300_000_000_000;
const GIF_TIME_RESERVE_MS: u64 = 60_000;
fn gif_budget_ok() -> bool {
    let b=limits::get();
    b.fuel_left>GIF_FUEL_RESERVE && b.deadline_ms>GIF_TIME_RESERVE_MS
}
fn frame_reserve(last: u32) -> u32 { FRAME_RESERVE.max(last.saturating_mul(2)).min(POLL_BUDGET) }
fn next_frame_budget_ok(fuel:u64,time:u64,last_fuel:u64,last_time:u64)->bool{
    fuel>FUEL_RESERVE.saturating_add(last_fuel.saturating_mul(3)/2)
        && time>TIME_RESERVE_MS.saturating_add(last_time.saturating_mul(3)/2)
}

struct Plugin;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    lighting: String, stage: String, background: String,
    frames: usize, width: u32, height: u32, fps: u32,
    aspect: String, resolution: String, quality: String, rotation: String,
    pitch_deg: f64, zoom_percent: f64, direction: String, light_ev: f64,
    output: String, prefix: String,
    animation_quality: String,
    gif_priority: String,
    studio_style: String, exposure_ev: f64,
    performance: String,
    lighting_color: String,
    cpu_profile: String, // empty only in legacy checkpoints
    #[serde(rename="apng_mode", skip_serializing)]
    _legacy_apng_mode: String,
}
impl Default for Options {
    fn default() -> Self { Self {
        lighting: "spot".into(), stage: "pedestal".into(), background: "dark".into(),
        frames: 12, width: 640, height: 480, fps: 12,
        aspect: "".into(), resolution: "".into(), quality: "draft".into(), rotation: "orbit".into(),
        pitch_deg: 20.0, zoom_percent: 100.0, direction: "clockwise".into(), light_ev: 0.0,
        output: "png_gif".into(), prefix: "showcase".into(), animation_quality: "high".into(), gif_priority: "balanced".into(),
        studio_style: "".into(), exposure_ev: 0.0,
        performance: "hero_spin".into(), lighting_color: "neutral".into(),
        cpu_profile: String::new(), _legacy_apng_mode: "exact".into(),
    } }
}
fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.into() })
}
fn call(name: &str, args: Value) -> Result<Value, PluginError> {
    serde_json::from_str(&commands::run(name, &args.to_string())?).map_err(|e| invalid(name, e.to_string()))
}

fn is_performance_recipe(version: &str) -> bool {
    matches!(version, VERSION | PREVIOUS_PREVIEW_VERSION | PREVIOUS_UNIFIED_VERSION | PREVIOUS_UI_VERSION | PREVIOUS_RELEASE_VERSION |
        PREVIOUS_COLOR_VERSION | PREVIOUS_STAGE_VERSION | PREVIOUS_HIGH_FRAME_VERSION |
        PREVIOUS_PROFILE_VERSION | PREVIOUS_DELTA_VERSION | PREVIOUS_ENCODER_VERSION | PREVIOUS_MOTION_VERSION)
}
fn cancel_check() -> Result<(), PluginError> { if control::cancelled() { Err(PluginError::Cancelled) } else { Ok(()) } }
fn num(v: &Value, key: &str) -> Result<f64, PluginError> { v[key].as_f64().filter(|x| x.is_finite()).ok_or_else(|| invalid(key, "Missing finite number")) }
fn xyz(v: &Value, key: &str) -> Result<[f64;3], PluginError> {
    let a=v[key].as_array().filter(|a|a.len()==3).ok_or_else(||invalid(key,"Expected XYZ array"))?;
    let mut out=[0.0;3]; for i in 0..3 { out[i]=a[i].as_f64().filter(|v|v.is_finite()).ok_or_else(||invalid(key,"Nonfinite XYZ"))?; } Ok(out)
}
fn camera(v: &Value) -> Result<Value, PluginError> { let c=&v["camera"]; if c.is_object(){Ok(c.clone())}else{Err(invalid("camera","Camera not available"))} }
// Legacy checkpoints have explicit dimensions and no preset fields. New UI requests
// always supply both presets. Persist resolved dimensions so resume is deterministic.
fn dimensions(aspect: &str, resolution: &str) -> Option<(u32,u32)> {
    let (w,h) = match aspect { "16:9" => (16,9), "4:3" => (4,3), "1:1" => (1,1), "9:16" => (9,16), "3:2" => (3,2), _ => return None };
    let long = match resolution { "draft" => 640, "hd" => 1280, "fhd" => 1920, _ => return None };
    let unit = long / w.max(h);
    Some((w*unit,h*unit))
}
fn resolve_dimensions(o: &mut Options) -> Result<(),PluginError> {
    if o.aspect.is_empty() && o.resolution.is_empty() { return Ok(()); }
    let (w,h)=dimensions(&o.aspect,&o.resolution).ok_or_else(||invalid("resolution","Unknown aspect or resolution preset"))?;
    o.width=w; o.height=h; Ok(())
}
fn validate(o: &Options) -> Result<(), PluginError> {
    if !matches!(o.cpu_profile.as_str(),""|"auto"|"compact"|"studio"|"workstation") {return Err(invalid("cpu_profile","Unknown CPU profile"));}
    if !matches!(o.performance.as_str(),"hero_spin"|"dramatic_reveal"|"zoom_spin"|"catalog_turn"|"tilt_spin"|"swing_view"|"neon_pulse"|"warm_cool") {return Err(invalid("performance","Unknown performance preset"));}
    if !performance::valid_color(&o.lighting_color) {return Err(invalid("lighting_color","Unknown lighting color"));}
    if !(1..=MAX_FRAMES).contains(&o.frames) || !(64..=1920).contains(&o.width) || !(64..=1920).contains(&o.height) || u64::from(o.width)*u64::from(o.height)>3_686_400 {return Err(invalid("dimensions","1-120 frames; sides 64-1920 px"));}
    if o.lighting=="gpu_path" && (o.frames!=1 || o.output!="png") {return Err(invalid("lighting","GPU experimental mode is limited to a single PNG preview"));}
    if !(1..=30).contains(&o.fps) {return Err(invalid("fps","1-30 fps"));}
    if !matches!(o.lighting.as_str(),"spot"|"raster"|"three_point"|"softbox"|"gpu_path") || !matches!(o.stage.as_str(),"none"|"floor"|"pedestal"|"slim_pedestal"|"tall_pedestal"|"round_steps") || !matches!(o.background.as_str(),"dark"|"white"|"blue") || !matches!(o.output.as_str(),"png"|"png_gif") || !matches!(o.direction.as_str(),"clockwise"|"counterclockwise") {return Err(invalid("preset","Unknown preset"));}
    if !animation::valid_priority(&o.gif_priority){return Err(invalid("gif_priority","Unknown GIF priority"));}
    if animation::quality_edge(&o.animation_quality).is_none(){return Err(invalid("animation_quality","Unknown animation quality"));}
    if !matches!(o.quality.as_str(),"draft"|"standard"|"high"|"hero") || !matches!(o.rotation.as_str(),"orbit"|"turntable") {return Err(invalid("quality/rotation","Unknown quality or rotation mode"));}
    if o.quality=="hero" && o.lighting!="gpu_path" {return Err(invalid("quality","Hero requires GPU Path Tracing"));}
    if !matches!(o.studio_style.as_str(),""|"softbox"|"three_point"|"dark_product"|"white_catalog") || !(-2.0..=2.0).contains(&o.exposure_ev) {return Err(invalid("studio","Unknown studio style or exposure outside -2 to +2 EV"));}
    if !o.aspect.is_empty() || !o.resolution.is_empty() {if dimensions(&o.aspect,&o.resolution)!=Some((o.width,o.height)){return Err(invalid("resolution","Dimensions do not match preset"));}}
    if o.lighting=="raster" && (o.rotation!="orbit" || o.quality!="draft") {return Err(invalid("lighting","Raster supports Camera orbit + Draft only; select CPU or GPU lighting for fixed-studio rotation or antialiasing"));}
    if o.lighting=="raster" && o.stage!="none" {return Err(invalid("stage","Raster requires Stage = None; CPU and GPU lighting support the render-only stage"));}
    if !(5.0..=75.0).contains(&o.pitch_deg) || !(50.0..=150.0).contains(&o.zoom_percent) || !(-2.0..=2.0).contains(&o.light_ev) {return Err(invalid("camera/light","Elevation 5-75 deg; zoom 50-150%; light EV -2 to +2"));}
    if o.prefix.is_empty() || o.prefix.len()>32 || !o.prefix.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){return Err(invalid("prefix","1-32 ASCII letters, digits, underscores or hyphens"));}
    Ok(())
}
// Borrow only the phase while a job is running. Ignore unrelated fields instead of
// allocating a full JSON tree on every poll. The full reply is decoded once on completion.
#[derive(Deserialize)]
struct PollStatus<'a> { #[serde(borrow)] progress: PollProgress<'a> }
#[derive(Deserialize)]
struct PollProgress<'a> { #[serde(borrow)] phase: &'a str }
enum WaitOutcome { Complete(Value), Paused(&'static str) }
// The SDK has no sleep. Bounded guest-side pacing trades some guest fuel/CPU
// for far fewer status calls, with a coarse clock-based feedback loop.
struct PollPacer { spin:u32, epoch:u64, count:u32 }
impl PollPacer {
    fn new()->Self{Self{spin:65_536,epoch:clock::now(),count:0}}
    fn tick(&mut self){
        let mut x=0u32;
        for i in 0..self.spin{x=std::hint::black_box(x.wrapping_add(i)^0x9e3779b9);}
        std::hint::black_box(x);
        self.count+=1;
        if self.count%32==0{
            let now=clock::now();let elapsed=now.saturating_sub(self.epoch);
            if elapsed>0{
                let rate=u64::from(self.count)/elapsed;
                if rate>256{self.spin=self.spin.saturating_mul(2).min(1_048_576);}
                else if rate<96{self.spin=(self.spin/2).max(4096);}
                self.epoch=now;self.count=0;
            }
        }
    }
}
fn wait(job: &Value, polls_left: &mut u32, pacer:&mut PollPacer) -> Result<WaitOutcome, PluginError> {
    // No sleep import in this SDK. Keep polling bounded, paced, and cancellation responsive.
    let args = json!({"job":job}).to_string();
    pacer.epoch=clock::now();pacer.count=0;
    for i in 0..POLL_BUDGET {
        if i%32==0 {cancel_check()?;}
        if i%32==0 {
            let b=limits::get();
            if b.fuel_left<=FUEL_RESERVE{return Ok(WaitOutcome::Paused("WASM fuel reserve reached"));}
            if b.deadline_ms<=TIME_RESERVE_MS{return Ok(WaitOutcome::Paused("Execution time reserve reached"));}
        }
        if *polls_left==0{break;}
        *polls_left-=1;
        let raw=commands::run("render.status",&args)?;
        let status:PollStatus<'_>=serde_json::from_str(&raw).map_err(|e|invalid("render.status",e.to_string()))?;
        match status.progress.phase {
            "completed"=>return serde_json::from_str(&raw).map(WaitOutcome::Complete).map_err(|e|invalid("render.status",e.to_string())),
            "cancelled"=>return Err(PluginError::Cancelled),
            "failed"=>{
                let response: Value = serde_json::from_str(&raw).map_err(|e| invalid("render.status", e.to_string()))?;
                let detail = response["error"]["message"].as_str().unwrap_or_default();
                let summary = "Rendering failed";
                let detail: String = detail.chars().take(400).collect();
                return Err(invalid("render.status", if detail.is_empty() { summary.to_owned() } else { format!("{summary} ({detail})") }));
            }
            "queued"|"preparing"|"running"|"encoding"|"cancelling"=>{},
            _=>return Err(invalid("render.status",format!("Unknown phase: {}",status.progress.phase))),
        }
        pacer.tick();
    }
    Ok(WaitOutcome::Paused("Render status polling budget reached"))
}
fn write_json(path: &str, data: &Value)->Result<(),PluginError>{
    let bytes=serde_json::to_vec_pretty(data).map_err(|e|invalid("report",e.to_string()))?;
    if bytes.len()>FILE_LIMIT{return Err(invalid("report","SDK file limit exceeded"));}
    files::write_file("exports",path,&bytes)
}
#[derive(Serialize, Deserialize)]
struct Checkpoint {
    version: String, options: Options, camera: Value, stage: Vec<Value>,
    scene: Value, records: Vec<Value>, total_status_polls: u64,
    finished: bool,
    #[serde(default)]
    animations: std::collections::BTreeMap<String,Value>,
}
fn safe_folder(s:&str)->bool {
    !s.is_empty() && s.len()<=64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b==b'_' || b==b'-')
}
fn missing_file(error: &PluginError) -> bool {
    matches!(error, PluginError::InvalidInput(e) if e.reason == "no such file")
}

// Keep checkpoint paths relative to the approved run folder. Earlier versions
// have no explicit filename and always used the canonical frame name.
fn frame_filename(index: usize, record: &Value) -> Result<String, String> {
    let stem = format!("frame_{index:04}");
    let original = format!("{stem}.png");
    let Some(value) = record.get("filename") else { return Ok(original); };
    let name = value.as_str().ok_or_else(|| format!("{original}: invalid filename in checkpoint"))?;
    if name == original || name.strip_prefix(&format!("{stem}_recovered_"))
        .and_then(|suffix| suffix.strip_suffix(".png"))
        .and_then(|attempt| attempt.parse::<u8>().ok().filter(|n| attempt == n.to_string()))
        .is_some_and(|attempt| (1..=32).contains(&attempt))
    {
        return Ok(name.to_owned());
    }
    Err(format!("{original}: invalid filename in checkpoint"))
}

fn resume_frame_filename(index: usize, mut probe: impl FnMut(&str) -> Result<(), PluginError>) -> Result<String, PluginError> {
    let original = format!("frame_{index:04}.png");
    // Only absence authorizes using a name. In particular an oversized export
    // may already occupy it even though the SDK cannot read the file back.
    for attempt in 0..=32 {
        let name = if attempt == 0 { original.clone() } else { format!("frame_{index:04}_recovered_{attempt}.png") };
        match probe(&name) {
            Err(error) if missing_file(&error) => return Ok(name),
            Err(error @ (PluginError::PermissionDenied(_) | PluginError::Cancelled)) => return Err(error),
            _ => {}
        }
    }
    Err(invalid("frame", format!("No free recovery filename for {original}. Check the export folder.")))
}
fn checkpoint(folder:&str,c:&Checkpoint)->Result<(),PluginError>{
    write_json(&format!("{folder}/checkpoint.json"),&serde_json::to_value(c).map_err(|e|invalid("checkpoint",e.to_string()))?)
}
// Triangle count is an estimate from the captured scene, including two triangles per stage panel.
// The native preflight remains authoritative for all other admission limits.
fn choose_cpu_profile(requested:&str,lighting:&str,quality:&str,triangles:Option<u64>,bodies:Option<usize>)->Result<&'static str,PluginError>{
    let t=triangles.unwrap_or(0);let b=bodies.unwrap_or(0);
    let profile=match requested {
        "auto"=>if t>2_000_000 || b>65_536 {"workstation"}else if t>262_144 || b>16_384 || lighting=="softbox" || quality!="draft" {"studio"}else{"compact"},
        "compact"=>"compact", "studio"=>"studio", "workstation"=>"workstation",
        _=>return Err(invalid("cpu_profile","Unknown CPU resource profile")),
    };
    let (max_t,max_b)=match profile{"compact"=>(262_144,16_384),"studio"=>(2_000_000,65_536),_=>(8_000_000,262_144)};
    if t>max_t || b>max_b{return Err(invalid("cpu_profile",format!("Scene has approximately {t} triangles / {b} bodies; {profile} allows {max_t} triangles / {max_b} bodies. Choose a larger profile or reduce visible geometry. No model changes made.")));}
    Ok(profile)
}
fn scene_counts(scene:&Value,stage:&[Value])->(Option<u64>,Option<usize>){
    let Some(bodies)=scene["bodies"].as_array() else{return (None,None);};
    let triangles=bodies.iter().try_fold(stage.len() as u64*2,|sum,b|sum.checked_add(b["triangles"].as_u64()?));
    (triangles,Some(bodies.len()))
}
fn new_run(mut o:Options)->Result<(String,Checkpoint),PluginError>{
    resolve_dimensions(&mut o)?; validate(&o)?;cancel_check()?;
    let original=call("render.camera.get",json!({}))?;
    let fitted=camera(&call("render.camera.fit",json!({"aspect":o.width as f64/o.height as f64}))?)?;
    let start_yaw=num(&fitted,"yaw")?;
    let mut probe=fitted.clone();probe["yaw"]=json!(start_yaw+0.3);
    call("render.camera.set",json!({"camera":probe}))?;
    let actual=camera(&call("render.camera.get",json!({}))?)?;
    if (num(&actual,"yaw")?-num(&probe,"yaw")?).abs()>1e-7{return Err(invalid("camera","Camera round-trip mismatch"));}
    let restore=if original["camera"].is_object(){original["camera"].clone()}else{fitted.clone()};
    call("render.camera.set",json!({"camera":restore}))?;
    let scene=call("render.scene",json!({}))?;
    let min=xyz(&scene["bounds"],"min")?;let max=xyz(&scene["bounds"],"max")?;
    let (base,stage)=studio::prepare_v8(fitted,min,max,&o)?;
    let (triangle_estimate,body_estimate)=scene_counts(&scene,&stage);
    let requested_profile=o.cpu_profile.clone();
    if o.lighting!="gpu_path" && o.lighting!="raster" {
        o.cpu_profile=choose_cpu_profile(&requested_profile,&o.lighting,&o.quality,triangle_estimate,body_estimate)?.into();
        let msg=format!("CPU profile: {} (requested {}); triangle estimate {:?}; body count {:?}. Native preflight checks available RAM and remaining limits.",o.cpu_profile,requested_profile,triangle_estimate,body_estimate);
        log::log(log::Level::Info,&msg);
        if o.cpu_profile!="compact" {log::log(log::Level::Warn,"Large CPU scene: rendering may take longer; resume if the plugin pauses. Original geometry and global preferences unchanged.");}
    }else{o.cpu_profile.clear();}
    let (_,_,request)=performance::frame(&base,&stage,&o,0,&scene)?;
    if o.lighting=="gpu_path" {
        let msg=format!("GPU {}x{} | {} | {} spp | depth {}",o.width,o.height,o.quality,request["samples"],request["max_depth"]);
        log::log(log::Level::Info,&msg);
        if o.quality=="standard" {
            log::log(log::Level::Warn,"GPU Standard can still exceed the SDK polling budget. If paused without a PNG, try GPU Preview or CPU Draft.");
        }
    }
    let preflight=call("render.preflight",request.clone())?;
    let stamp=clock::now();if stamp==0{return Err(invalid("clock","Clock permission unavailable"));}
    let folder=format!("{}_{stamp}",o.prefix);
    // Do not reuse existing run folders. Only a missing file is expected here.
    match files::read_file("exports",&format!("{folder}/request.json")) {
        Ok(_)=>return Err(invalid("prefix","Run folder already exists; choose another prefix")),
        Err(e) if missing_file(&e)=>{},
        Err(e)=>return Err(e),
    }
    let c=Checkpoint{version:VERSION.into(),options:o,camera:base,stage,scene,records:vec![],total_status_polls:0,finished:false,animations:Default::default()};
    write_json(&format!("{folder}/request.json"),&json!({"version":VERSION,"options":c.options,"camera":c.camera,"stage":c.stage,"first_frame_request":request,"preflight":preflight,"requested_cpu_profile":requested_profile,"resolved_cpu_profile":c.options.cpu_profile,"triangle_estimate":triangle_estimate,"body_estimate":body_estimate}))?;
    checkpoint(&folder,&c)?;
    Ok((folder,c))
}
// Resume/rebuild old runs without changing their geometry, camera, or light recipe.
fn migrate_animation_output(c:&mut Checkpoint){
    match c.options.output.as_str(){
        "png_both"=>{c.options.output="png_gif".into();log::log(log::Level::Info,"Legacy GIF + APNG run: continue with GIF only; existing APNG left untouched.");},
        "png_apng"=>{c.options.output="png".into();log::log(log::Level::Warn,"Legacy APNG-only run: continue PNG sequence only; existing APNG left untouched.");},
        _=>{},
    }
    c.animations.remove("apng");
}
fn read_checkpoint(folder: &str) -> Result<Checkpoint, PluginError> {
    let bytes = match files::read_file("exports", &format!("{folder}/checkpoint.json")) {
        Err(error) if missing_file(&error) => {
            return Err(invalid("folder", "Checkpoint not found. Check the approved export folder and run folder name. If the first batch was interrupted before a checkpoint was saved, start a new run."));
        }
        result => result?,
    };
    serde_json::from_slice(&bytes).map_err(|error| {
        let message = "Cannot read the checkpoint";
        invalid("checkpoint", format!("{message} ({error})"))
    })
}
fn resume(folder:&str)->Result<Checkpoint,PluginError>{
    if !safe_folder(folder){return Err(invalid("folder","Enter the run folder name only (e.g. showcase_1796458530)"));}
    let mut c = read_checkpoint(folder)?;
    migrate_animation_output(&mut c);
    validate(&c.options)?;
    let performance_recipe = is_performance_recipe(&c.version);
    if !(performance_recipe || matches!(c.version.as_str(), "0.0.4" | "0.0.5" | "0.0.6" | "0.0.7" | "0.0.8" | "0.0.9")) || c.finished || c.records.len()>c.options.frames || c.records.iter().enumerate().any(|(i,r)|r["index"].as_u64()!=Some(i as u64)){
        return Err(invalid("checkpoint","Invalid, completed or incompatible run"));
    }
    if performance_recipe {performance::validate_new(&c.options)?;}
    if c.scene!=call("render.scene",json!({}))? {return Err(invalid("scene","Model scene differs; start a new run with the original model"));}
    // Keep the original recipe version: mixing lighting across frames would corrupt an animation.
    Ok(c)
}
fn absolute(folder:&str,c:&Checkpoint)->String{
    c.records.first().and_then(|r|r["path"].as_str()).and_then(|s|s.rsplit_once(['/', '\\'])).map(|(parent,_)|parent.to_owned()).unwrap_or_else(||folder.to_owned())
}
fn pause(folder:&str,c:&Checkpoint,reason:&str)->Result<Value,PluginError>{
    checkpoint(folder,c)?;
    let budget=limits::get();
    let saved = c.records.len();
    let total = c.options.frames;
    let guidance = "Paused. In Studio Showcase, choose Resume paused run and enter the folder name.";
    let msg = format!("{guidance} PNG {saved}/{total} ({folder}). {reason}");
    write_json(&format!("{folder}/status.json"),&json!({"status":"paused","reason":reason,"resume_folder":folder,"frame_count":c.records.len(),"target_frames":c.options.frames,"total_status_polls":c.total_status_polls,"fuel_left":budget.fuel_left,"guest_deadline_ms_left":budget.deadline_ms,"animations":c.animations}))?;
    log::log(log::Level::Info,&msg);control::progress(c.records.len() as f32/c.options.frames as f32,&msg);
    Ok(json!({"status":"paused","reason":reason,"folder":absolute(folder,c),"resume_folder":folder,"frame_count":c.records.len(),"target_frames":c.options.frames}))
}
fn render_chunk(folder:String,mut c:Checkpoint,resuming:bool)->Result<Value,PluginError>{
    let o=c.options.clone();let start_yaw=num(&c.camera,"yaw")?;
    let sign=if o.direction=="clockwise"{1.0}else{-1.0};
    let mut polls_left=POLL_BUDGET;
    let mut pacer=PollPacer::new();
    let start=c.records.len();
    if start==o.frames {return finish(folder,c);}
    let mut last_polls=c.records.last().and_then(|r|r["status_polls"].as_u64()).unwrap_or(0).min(u32::MAX as u64) as u32;
    let started_at=clock::now();
    let mut last_fuel=0u64;let mut last_time=0u64;
    for i in start..o.frames {
        let before_budget=limits::get();
        if i>start && (polls_left<frame_reserve(last_polls) || !next_frame_budget_ok(before_budget.fuel_left,before_budget.deadline_ms as u64,last_fuel,last_time)) {
            return pause(&folder,&c,"The next frame may exceed the remaining execution budget. Completed PNGs are saved.");
        }
        cancel_check()?;
        let elapsed=clock::now().saturating_sub(started_at);
        let eta=if i>start {format!(" | ETA ~{}s",elapsed.saturating_mul((o.frames-i) as u64)/(i-start) as u64)}else{String::new()};
        control::progress(i as f32/o.frames as f32,&format!("Rendering {}/{}{}",i+1,o.frames,eta));
        let mut cam=c.camera.clone();let mut offset=sign*TAU*i as f64/o.frames as f64;cam["yaw"]=json!(start_yaw+offset);
        let frame_started_at=clock::now();
        let request=match c.version.as_str(){
            version if is_performance_recipe(version)=>{let (new_cam,new_offset,r)=performance::frame(&c.camera,&c.stage,&o,i,&c.scene)?;cam=new_cam;offset=new_offset;r},
            "0.0.9"=>studio::request_v9(&cam,&c.stage,&o,offset,&c.scene)?,
            "0.0.8"=>studio::request_v8(&cam,&c.stage,&o,offset,&c.scene)?,
            _=>studio::request_at(&cam,&c.stage,&o,offset)?,
        };
        let samples=request.get("samples").cloned();let max_depth=request.get("max_depth").cloned();let cpu_budget=request["raytrace"]["budget"].as_str().map(str::to_owned);
        let filename = if resuming {
            resume_frame_filename(i, |name| files::read_file("exports", &format!("{folder}/{name}")).map(|_| ()))?
        } else {
            format!("frame_{i:04}.png")
        };
        let started=call("render.start",request)?;
        let job=started["job"].clone();if !job.is_object(){return Err(invalid("render.start","Missing job ID"));}
        let before=polls_left;
        let waited=wait(&job,&mut polls_left,&mut pacer);last_polls=before-polls_left;c.total_status_polls+=u64::from(last_polls);
        let result=match waited {
            Ok(WaitOutcome::Complete(r))=>r,
            Ok(WaitOutcome::Paused(cause))=>{
                call("render.cancel",json!({"job":job}))?;
                let guidance=if o.lighting=="gpu_path" && c.records.is_empty(){
                    "Try a new still image with GPU Preview or CPU Draft."
                }else{"Resume retries the unfinished frame."};
                return pause(&folder,&c,&format!("{cause}. {guidance}"));
            },
            Err(e)=>{let _=call("render.cancel",json!({"job":job}));return Err(e);}
        };
        let name = format!("{folder}/{filename}");
        let out=call("render.export",json!({"job":job,"path":format!("grant:exports/{name}"),"format":"png","overwrite":false}))?;
        let hash=out["frame"]["png_sha256"].as_str().ok_or_else(||invalid("render.export","Missing PNG SHA-256"))?;
        let bytes=out["bytes"].as_u64().ok_or_else(||invalid("render.export","Missing byte count"))?;
        c.records.push(json!({"index":i,"angle_deg":offset.to_degrees(),"performance":is_performance_recipe(&c.version).then_some(o.performance.as_str()),"camera":cam,"rotation_mode":o.rotation,"job":job,"path":out["path"],"bytes":bytes,"sha256":hash,"executor":result["frame"]["executor"],"backend":result["frame"]["backend"],"elapsed_seconds":clock::now().saturating_sub(frame_started_at),"status_polls":before-polls_left,"gpu_samples":samples,"gpu_max_depth":max_depth,"cpu_profile":cpu_budget}));
        let after_budget=limits::get();
        last_fuel=before_budget.fuel_left.saturating_sub(after_budget.fuel_left);
        last_time=u64::from(before_budget.deadline_ms.saturating_sub(after_budget.deadline_ms));
        if let Some(record)=c.records.last_mut(){record["filename"]=json!(filename);record["guest_fuel_used"]=json!(last_fuel);record["guest_time_ms_used"]=json!(last_time);}
    }
    finish(folder,c)
}
// None means budget exhausted, not an encoder error. The caller can resume without rendering.
fn encode_one(folder:&str,c:&Checkpoint,quality:&str,stem:&str)->Result<Option<Value>,PluginError>{
    let o=&c.options;let key="gif";let requested_edge=animation::quality_edge(quality).ok_or_else(||invalid("animation_quality","Unknown animation quality"))?;
    let mut result=json!({"requested":true,"saved":false,"quality":quality,"requested_long_edge":requested_edge,"fps_requested":o.fps,"gif_priority":o.gif_priority});
    let inputs = c.records.iter().enumerate().map(|(index, record)| {
        let name = frame_filename(index, record)?;
        let size = record["bytes"].as_u64();
        if size.is_some_and(|n| n > FILE_LIMIT as u64) {
            return Err(format!("{name} exceeds the SDK's 1 MiB PNG read limit. A smaller GIF setting cannot make this PNG readable."));
        }
        Ok((name, size))
    }).collect::<Result<Vec<_>, String>>();
    let encoded = match inputs {
        Err(reason) => Err(reason),
        Ok(inputs) => {
            if !gif_budget_ok(){return Ok(None);}
            control::progress(0.96,&format!("Encoding GIF ({quality})"));
            animation::encode(o.frames,o.width,o.height,o.fps,quality,&o.gif_priority,|i|{
                let (name, size) = &inputs[i];
                let bytes = files::read_file("exports",&format!("{folder}/{name}")).map_err(|error| {
                    if missing_file(&error) { format!("{name} is missing from the run folder.") }
                    else { format!("Cannot read {name}: {error}") }
                })?;
                if size.is_some_and(|n| n != bytes.len() as u64) {
                    return Err(format!("{name} differs in size from the PNG recorded in the checkpoint."));
                }
                Ok(bytes)
            }, |i| inputs[i].0.as_str())
        }
    };
    cancel_check()?;
    match encoded{
        Ok(None)=>return Ok(None),
        Ok(Some(a))=>{
            let name=format!("{folder}/{stem}.{key}");
            // PNG masters are untouched. Only the animation file may be replaced on explicit rebuild.
            match files::write_file("exports",&name,&a.bytes){
                Ok(())=>{result["saved"]=json!(true);result["relative_path"]=json!(name);result["width"]=json!(a.w);result["height"]=json!(a.h);result["bytes"]=json!(a.bytes.len());result["encoding_attempts"]=json!(a.attempts);result["dither"]=json!(a.dither);result["compression_mode"]=json!(a.mode);result["palette_sample_frames"]=json!(a.palette_sample_frames);result["palette_table_size"]=json!(a.palette_table_size);result["max_opaque_colors"]=json!(a.palette_table_size-1);result["delta_pixels"]=json!(a.delta_pixels);result["temporal_rgb_tolerance"]=json!(a.tolerance);result["held_pixels"]=json!(a.held_pixels);result["full_frame_pixels"]=json!(u64::from(a.w)*u64::from(a.h)*o.frames as u64);result["file_limit_bytes"]=json!(FILE_LIMIT);result["downscaled"]=json!(u32::from(a.w.max(a.h))<requested_edge.min(o.width.max(o.height)));},
                Err(e)=>{cancel_check()?;result["reason"]=json!(format!("Write failed: {e:?}"));}
            }
        },
        Err(e)=>{result["reason"]=json!(e);}
    }
    if result["saved"]!=json!(true){
        let summary = "GIF generation failed. HD PNGs are still available.";
        log::log(log::Level::Warn,&format!("{summary} {}",result["reason"].as_str().unwrap_or_default()));
    }
    Ok(Some(result))
}
fn finish(folder:String,mut c:Checkpoint)->Result<Value,PluginError>{
    let o=c.options.clone();
    if o.output=="png_gif" && !c.animations.contains_key("gif"){
        match encode_one(&folder,&c,&o.animation_quality,"showcase")?{
            Some(info)=>{c.animations.insert("gif".into(),info);},
            None=>return pause(&folder,&c,"All PNGs are saved. Resume to generate the GIF."),
        }
    }
    let gif_info=c.animations.get("gif").cloned().unwrap_or(json!({"requested":false,"saved":false}));
    let path=absolute(&folder,&c);
    let unique=c.records.iter().filter_map(|r|r["sha256"].as_str()).collect::<std::collections::BTreeSet<_>>().len();
    let final_status=if c.animations.values().any(|v|v["saved"]!=json!(true)){"completed_with_warning"}else{"completed"};
    let report=json!({"version":VERSION,"recipe_version":c.version,"polling_strategy":"adaptive_guest_pacing","status":final_status,"options":o,"folder":path,"relative_folder":folder,"frame_count":c.records.len(),"duration_seconds":o.frames as f64/o.fps as f64,"frames":c.records,"distinct_png_hashes":unique,"total_status_polls":c.total_status_polls,"gif":gif_info});
    c.finished=true;checkpoint(&folder,&c)?;write_json(&format!("{folder}/render_log.json"),&report)?;
    write_json(&format!("{folder}/status.json"),&json!({"status":final_status,"frame_count":c.records.len(),"target_frames":o.frames,"gif":gif_info}))?;
    let msg = if final_status == "completed_with_warning" {
        format!("Saved {} PNG(s). GIF generation failed: {} ({path})", o.frames, gif_info["reason"].as_str().unwrap_or("See render_log.json."))
    } else {
        format!("Saved {} PNG(s){} ({path})", o.frames, if gif_info["saved"] == json!(true) { " + GIF" } else { "" })
    };
    log::log(log::Level::Info,&msg);control::progress(1.0,&msg);Ok(report)
}
fn rebuild(v:&Value)->Result<Value,PluginError>{
    let folder=v["folder"].as_str().filter(|s|safe_folder(s)).ok_or_else(||invalid("folder","Enter a safe run folder name only"))?;
    if let Some(output)=v["output"].as_str(){if output!="png_gif"{return Err(invalid("output","APNG retired; rebuild supports GIF only"));}}
    let quality=v["animation_quality"].as_str().unwrap_or("high");
    if animation::quality_edge(quality).is_none(){return Err(invalid("output","Unknown animation format or quality"));}
    let mut c = read_checkpoint(folder)?;
    migrate_animation_output(&mut c);
    if let Some(priority)=v["gif_priority"].as_str(){c.options.gif_priority=priority.into();}
    validate(&c.options)?;
    if c.options.frames<2||c.records.len()!=c.options.frames||c.records.iter().enumerate().any(|(i,r)|r["index"].as_u64()!=Some(i as u64)){return Err(invalid("checkpoint","All PNG frames must be present before rebuild"));}
    if let Some(fps)=v["fps"].as_u64(){
        if fps>24{return Err(invalid("fps","Choose 0 (original) or 1–24 FPS."));}
        if fps>0{c.options.fps=fps as u32;}
    }
    let mut results=serde_json::Map::new();
    let info = match encode_one(folder,&c,quality,"reencoded")? {
        Some(info) => info,
        None => {
            let reason = "GIF generation reached the execution budget. Try a smaller maximum size.";
            log::log(log::Level::Warn, reason);
            json!({"requested":true,"saved":false,"reason":reason})
        }
    };
    results.insert("gif".into(),info);
    let status=if results.values().all(|v|v["saved"]==json!(true)){"completed"}else{"completed_with_warning"};
    let report=json!({"version":VERSION,"status":status,"relative_folder":folder,"frame_count":c.options.frames,"animations":results,"fps":c.options.fps});
    write_json(&format!("{folder}/animation_log.json"),&report)?;
    let message = if status == "completed" {
        "GIF regenerated.".to_owned()
    } else {
        format!("GIF generation failed: {}", report["animations"]["gif"]["reason"].as_str().unwrap_or("See animation_log.json."))
    };
    control::progress(1.0,&message);
    Ok(report)
}
// The host strips hidden fields before dispatch. Strip form-only keys here,
// and keep the rendering/rebuild parameter names and checkpoint recipe intact.
fn route_ui(mut raw:Value)->Result<(&'static str,Value),PluginError>{
    let obj=raw.as_object_mut().ok_or_else(||invalid("params","Expected form object"))?;
    let mode=obj.remove("mode").and_then(|v|v.as_str().map(str::to_owned)).ok_or_else(||invalid("mode","Choose an operation"))?;
    obj.remove("advanced");
    let entry=match mode.as_str(){
        "animation"=>"render-showcase",
        "still"=>{if let Some(v)=obj.remove("still_zoom_percent"){obj.insert("zoom_percent".into(),v);} "render-preview"},
        "resume"=>"resume-showcase",
        "rebuild"=>{if let Some(v)=obj.remove("rebuild_fps"){obj.insert("fps".into(),v);} "rebuild-animation"},
        _=>return Err(invalid("mode","Unknown operation")),
    };
    Ok((entry,raw))
}
impl Guest for Plugin {
    fn execute(entry:String,params:String)->Result<String,PluginError>{
        let result=(||{
            if entry!="render-showcase"{return Err(invalid("entry","Unknown entry; use Studio Showcase"));}
            let input:Value=serde_json::from_str(&params).map_err(|e|invalid("params",e.to_string()))?;
            let (entry,raw)=route_ui(input)?;
            if entry=="rebuild-animation"{return rebuild(&raw);}
            if entry=="resume-showcase"{
                let folder=raw["folder"].as_str().ok_or_else(||invalid("folder","Run folder name is required"))?.to_owned();
                let c=resume(&folder)?;return render_chunk(folder,c,true);
            }
            let mut o:Options=serde_json::from_value(raw.clone()).map_err(|e|invalid("params",e.to_string()))?;
            // Defaults for new runs only; legacy checkpoint deserialization keeps its original recipe.
            if raw.get("aspect").is_none() && raw.get("resolution").is_none() && raw.get("width").is_none() && raw.get("height").is_none(){o.aspect="16:9".into();o.resolution="hd".into();}
            if raw.get("cpu_profile").is_none(){o.cpu_profile="auto".into();}
            if raw.get("quality").is_none(){o.quality="draft".into();}
            if raw.get("rotation").is_none(){o.rotation="turntable".into();}
            if raw.get("lighting").is_none(){o.lighting="three_point".into();}
            if raw.get("studio_style").is_none(){o.studio_style="three_point".into();}
            if raw.get("output").is_none(){o.output="png_gif".into();}
            if raw.get("frames").is_none()&&entry=="render-showcase"{o.frames=24;}
            if entry=="render-showcase" && o.lighting=="gpu_path" {return Err(invalid("lighting","GPU path tracing is available in Still image mode only."));}
            if entry=="render-preview"{o.frames=1;o.output="png".into();}
            performance::configure_new(&mut o,entry=="render-preview",&raw)?;
            let (folder,c)=new_run(o)?;render_chunk(folder,c,false)
        })();
        match &result {
            Err(PluginError::Cancelled) => log::log(log::Level::Info,"Studio Showcase cancelled."),
            Err(error) => {
                let message = "Studio Showcase stopped";
                log::log(log::Level::Error,&format!("{message} ({error})"));
            }
            Ok(_) => {}
        }
        result.map(|v|v.to_string())
    }
}
export!(Plugin);

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn unified_form_routes(){
        for (mode,expected) in [("animation","render-showcase"),("still","render-preview"),("resume","resume-showcase"),("rebuild","rebuild-animation")]{
            let (entry,raw)=route_ui(json!({"mode":mode,"advanced":false})).unwrap();assert_eq!(entry,expected);assert_eq!(raw,json!({}));
        }
        let (_,raw)=route_ui(json!({"mode":"still","still_zoom_percent":125})).unwrap();assert_eq!(raw,json!({"zoom_percent":125}));
        let (_,raw)=route_ui(json!({"mode":"rebuild","rebuild_fps":0,"folder":"showcase_123"})).unwrap();assert_eq!(raw,json!({"fps":0,"folder":"showcase_123"}));
        assert!(route_ui(json!({"mode":"unknown"})).is_err());assert!(route_ui(json!({})).is_err());
    }
    #[test] fn cpu_profiles(){for (t,p) in [(262_144,"compact"),(262_145,"studio"),(334_995,"studio"),(2_000_000,"studio"),(2_000_001,"workstation"),(8_000_000,"workstation")]{assert_eq!(choose_cpu_profile("auto","three_point","draft",Some(t),Some(1)).unwrap(),p);}assert!(choose_cpu_profile("compact","three_point","draft",Some(334_995),Some(1)).is_err());assert!(choose_cpu_profile("auto","three_point","draft",Some(8_000_001),Some(1)).is_err());assert_eq!(choose_cpu_profile("auto","softbox","draft",Some(100),Some(1)).unwrap(),"studio");assert_eq!(scene_counts(&json!({"bodies":[{"triangles":334983}]}),&vec![Value::Null;6]),(Some(334995),Some(1)));}
    #[test] fn poll_status_extracts_phase(){
        let raw=r#"{"job":{"session":1},"progress":{"phase":"running","done":1,"total":2},"options":{"nested":[1,2,3]}}"#;
        let p:PollStatus<'_>=serde_json::from_str(raw).unwrap();assert_eq!(p.progress.phase,"running");
        assert!(serde_json::from_str::<PollStatus<'_>>(r#"{"progress":{}}"#).is_err());
    }
    #[test] fn safe_resume_folder(){assert!(safe_folder("showcase_123456"));assert!(!safe_folder("../showcase"));assert!(!safe_folder("a/b"));assert!(!safe_folder(""));}
    #[test]
    fn unified_checkpoint_keeps_its_rendering_recipe() {
        assert!(is_performance_recipe("0.2.2"));
        assert!(is_performance_recipe("0.2.1"));
        assert!(is_performance_recipe(VERSION));
        assert!(!is_performance_recipe("0.0.9"));
        assert!(!is_performance_recipe("0.3.1"));
    }
    #[test]
    fn checkpoint_frame_names_are_confined_to_their_frame() {
        assert_eq!(frame_filename(7, &json!({})).unwrap(), "frame_0007.png");
        assert_eq!(frame_filename(7, &json!({"filename":"frame_0007_recovered_2.png"})).unwrap(), "frame_0007_recovered_2.png");
        assert!(frame_filename(7, &json!({"filename":"frame_0008.png"})).is_err());
        assert!(frame_filename(7, &json!({"filename":"../frame_0007.png"})).is_err());
    }
    #[test]
    fn resuming_preserves_existing_exports_and_uses_a_free_name() {
        let mut probed = Vec::new();
        let chosen = resume_frame_filename(7, |name| {
            probed.push(name.to_owned());
            match name {
                "frame_0007.png" => Ok(()),
                "frame_0007_recovered_1.png" => Err(PluginError::LimitExceeded("file too large".into())),
                _ => Err(invalid("path", "no such file")),
            }
        }).unwrap();
        assert_eq!(probed, ["frame_0007.png", "frame_0007_recovered_1.png", "frame_0007_recovered_2.png"]);
        assert_eq!(chosen, "frame_0007_recovered_2.png");
        assert!(resume_frame_filename(7, |_| Ok(())).is_err());
        assert!(matches!(resume_frame_filename(7, |_| Err(PluginError::Cancelled)), Err(PluginError::Cancelled)));
    }
    #[test] fn reserves_follow_measured_frame_cost(){assert_eq!(frame_reserve(10),100_000);assert_eq!(frame_reserve(80_000),160_000);assert_eq!(frame_reserve(u32::MAX),POLL_BUDGET);}
    #[test] fn aspect_presets(){assert_eq!(dimensions("16:9","fhd"),Some((1920,1080)));assert_eq!(dimensions("9:16","hd"),Some((720,1280)));assert_eq!(dimensions("4:3","draft"),Some((640,480)));assert_eq!(dimensions("1:1","hd"),Some((1280,1280)));assert_eq!(dimensions("3:2","fhd"),Some((1920,1280)));assert_eq!(dimensions("bad","hd"),None);}
    #[test] fn gpu_preview_only(){let mut o=Options::default();o.lighting="gpu_path".into();assert!(validate(&o).is_err());o.frames=1;o.output="png".into();assert!(validate(&o).is_ok());}
    #[test] fn animation_formats_and_legacy_defaults(){
        let mut o:Options=serde_json::from_value(json!({"frames":48,"output":"png_gif","apng_mode":"balanced"})).unwrap();
        assert_eq!(o.animation_quality,"high");assert!(validate(&o).is_ok());
        assert_eq!(o.output,"png_gif");
        o.animation_quality="invalid".into();assert!(validate(&o).is_err());
    }
    #[test] fn measured_budget_reserve(){assert!(next_frame_budget_ok(100_000_000_000,45_000,10_000_000_000,10_000));assert!(!next_frame_budget_ok(60_000_000_000,45_000,10_000_000_000,10_000));assert!(!next_frame_budget_ok(100_000_000_000,20_000,10_000_000_000,10_000));}
    #[test] fn default_valid(){assert!(validate(&Options::default()).is_ok());}
    #[test] fn raster_stage_refused(){let mut o=Options::default();o.lighting="raster".into();assert!(validate(&o).is_err());o.stage="none".into();assert!(validate(&o).is_ok());}
    #[test] fn bounds_enforced(){let mut o=Options::default();o.frames=121;assert!(validate(&o).is_err());o.frames=12;o.fps=0;assert!(validate(&o).is_err());}
}
