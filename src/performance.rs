//! HD-only, short presentation recipes. Historical checkpoints use their own recipe.
use super::{invalid,num,studio,validate,Options,PluginError,SHOWCASE_MAX_FRAMES};
use serde_json::{json,Value};
use std::f64::consts::TAU;

pub(super) fn configure_new(o:&mut Options,preview:bool,raw:&Value)->Result<(),PluginError>{
    // Reject explicit obsolete resolution settings rather than silently changing them.
    if raw.get("resolution").is_some() && o.resolution!="hd" || raw.get("aspect").is_some() && o.aspect!="16:9" || raw.get("width").is_some() && o.width!=1280 || raw.get("height").is_some() && o.height!=720 {
        return Err(invalid("resolution","New runs are fixed at HD 1280x720 (16:9)"));
    }
    o.aspect="16:9".into();o.resolution="hd".into();o.width=1280;o.height=720;
    // Historical API callers can still supply the old combined motion IDs.
    // New invocations translate them into a spin + independent color.
    if !preview && matches!(o.performance.as_str(),"neon_pulse"|"warm_cool") {
        if raw.get("lighting_color").is_none(){o.lighting_color=o.performance.clone();}
        o.performance="hero_spin".into();
    }
    if preview {o.frames=1;o.output="png".into();o.performance="hero_spin".into();}
    else {
        if !(4..=SHOWCASE_MAX_FRAMES).contains(&o.frames){return Err(invalid("frames","Animation requires 4-48 frames"));}
        if raw.get("fps").is_none(){o.fps=8;}
        if o.performance=="catalog_turn"{o.background="white".into();}
    }
    validate_new(o)
}
pub(super) fn validate_new(o:&Options)->Result<(),PluginError>{
    validate(o)?;
    if o.width!=1280 || o.height!=720 || o.aspect!="16:9" || o.resolution!="hd" {return Err(invalid("resolution","Expected HD 1280x720"));}
    if o.frames>SHOWCASE_MAX_FRAMES{return Err(invalid("frames","New runs support up to 48 frames"));}
    if o.frames>1 && o.frames<4{return Err(invalid("frames","Animation requires 4-48 frames"));}
    if o.frames>1 && (!(1..=24).contains(&o.fps) || o.zoom_percent>100.0){return Err(invalid("animation","Animation uses 1-24 fps and zoom at most 100%"));}
    if o.frames>1 && (o.lighting=="gpu_path" || o.lighting=="raster" || o.quality!="draft" || o.rotation!="turntable") {return Err(invalid("animation","Use CPU Draft + fixed studio for animation"));}
    if o.lighting=="gpu_path" && !matches!(o.quality.as_str(),"draft"|"standard") {return Err(invalid("quality","GPU stills support Preview or Standard"));}
    if o.lighting!="gpu_path" && o.quality=="hero" {return Err(invalid("quality","Hero quality is disabled"));}
    if o.performance=="catalog_turn" && o.background!="white" {return Err(invalid("background","Catalog Turn uses white background"));}
    Ok(())
}
// Cosine envelope: loop closure matches frame zero; no duplicate 360-degree frame.
fn motion(preset:&str,i:usize,n:usize)->(f64,f64){
    if n<=1{return (1.0,0.0);}
    let phase=TAU*i as f64/n as f64;
    let ease=(1.0-phase.cos())*0.5;
    match preset {
        "dramatic_reveal"=>(1.0,-1.8*(1.0-ease)),
        "zoom_spin"=>(1.30-0.30*ease,0.0),
        _=>(1.0,0.0),
    }
}
// New effects do not change the existing four motion recipes. A complete loop
// has no duplicate endpoint. Pitch stays in the SDK's supported range.
pub(super) fn pose(o:&Options,i:usize)->(f64,f64){
    let sign=if o.direction=="clockwise"{1.0}else{-1.0};
    let phase=TAU*i as f64/o.frames as f64;
    let ease=(1.0-phase.cos())*0.5;
    let offset=if o.performance=="swing_view" && o.frames>1 {sign*45.0_f64.to_radians()*phase.sin()}else{sign*phase};
    let pitch=if o.performance=="tilt_spin" && o.frames>1 {(o.pitch_deg+15.0*ease).min(75.0)}else{o.pitch_deg};
    (offset,pitch.to_radians())
}
pub(super) fn valid_color(preset:&str)->bool{matches!(preset,"neutral"|"warm"|"cool"|"neon_pulse"|"warm_cool"|"red_blue"|"purple_gold")}
// Smooth color loops. Modify only the render request, never CAD appearances.
fn color_rig(request:&mut Value,preset:&str,i:usize,n:usize){
    if preset=="neutral" || !valid_color(preset){return;}
    let phase=TAU*i as f64/n as f64;
    let mix=|a:[f64;3],b:[f64;3],t:f64|-> [f64;3]{std::array::from_fn(|k|a[k]+(b[k]-a[k])*t)};
    for key in ["punctual_lights","area_lights"]{
        if let Some(lights)=request["raytrace"][key].as_array_mut(){
            for (j,l) in lights.iter_mut().enumerate(){
                let t=(1.0-(phase+j as f64*TAU/3.0).cos())*0.5;
                let c=match preset {
                    "neon_pulse"=>if j==0{mix([0.35,0.75,1.0],[1.0,0.32,0.65],t)}else{mix([1.0,0.24,0.58],[0.18,0.72,1.0],t)},
                    "warm_cool"=>mix([1.0,0.62,0.35],[0.42,0.72,1.0],t),
                    "warm"=>if j==0{[1.0,0.64,0.36]}else{[1.0,0.84,0.65]},
                    "cool"=>if j==0{[0.42,0.70,1.0]}else{[0.70,0.85,1.0]},
                    "red_blue"=>if j%2==0{[1.0,0.18,0.22]}else{[0.25,0.46,1.0]},
                    "purple_gold"=>if j%2==0{[0.65,0.30,1.0]}else{[1.0,0.75,0.32]},
                    _=>continue,
                };
                l["color"]=json!(c);
            }
        }
    }
}
pub(super) fn frame(base:&Value,stage:&[Value],o:&Options,i:usize,scene:&Value)->Result<(Value,f64,Value),PluginError>{
    if i>=o.frames{return Err(invalid("frame","Index out of range"));}
    let (offset,pitch)=pose(o,i);
    let (distance_factor,ev)=motion(&o.performance,i,o.frames);
    let mut rig_cam=base.clone();rig_cam["yaw"]=json!(num(base,"yaw")?+offset);
    let mut cam=rig_cam.clone();cam["distance"]=json!(num(base,"distance")?*distance_factor);
    if o.performance=="tilt_spin"{cam["pitch"]=json!(pitch);}
    let mut frame_o=o.clone();frame_o.light_ev=(o.light_ev+ev).clamp(-2.0,2.0);
    // CPU light placement depends on camera distance. Construct with the base distance
    // and replace only the camera, so the zoom effect never moves the lights.
    let mut request=studio::request_v9(&rig_cam,stage,&frame_o,offset,scene)?;
    request["settings"]["camera"]=cam.clone();
    // Old combined motion IDs still render identically when resuming a v0.1.6 checkpoint.
    let color=if matches!(o.performance.as_str(),"neon_pulse"|"warm_cool") {o.performance.as_str()}else{o.lighting_color.as_str()};
    if o.frames>1 {color_rig(&mut request,color,i,o.frames);}
    // New resolved profile is per-request. Empty legacy options retain their original recipe.
    if request["raytrace"].is_object() && matches!(o.cpu_profile.as_str(),"compact"|"studio"|"workstation") {request["raytrace"]["budget"]=json!(o.cpu_profile);}
    Ok((cam,offset,request))
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn color_motion_preserves_geometry_and_closes_loop(){
        for preset in ["neon_pulse","warm_cool"]{for lighting in ["spot","three_point","softbox"]{
            let mut o=Options::default();o.frames=48;o.performance=preset.into();o.lighting=lighting.into();o.rotation="turntable".into();
            let base=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0,"pitch":0.3});
            let (_,_,mut a)=frame(&base,&[],&o,0,&Value::Null).unwrap();let mut end=a.clone();color_rig(&mut end,preset,48,48);
            let key=if lighting=="softbox"{"area_lights"}else{"punctual_lights"};
            for (x,y) in a["raytrace"][key].as_array().unwrap().iter().zip(end["raytrace"][key].as_array().unwrap()) {for k in 0..3{assert!((x["color"][k].as_f64().unwrap()-y["color"][k].as_f64().unwrap()).abs()<1e-12);}}
            let original=a.clone();color_rig(&mut a,preset,24,48);assert_ne!(original["raytrace"][key][0]["color"],a["raytrace"][key][0]["color"]);
            for (x,y) in original["raytrace"][key].as_array().unwrap().iter().zip(a["raytrace"][key].as_array().unwrap()) {let mut x=x.clone();let mut y=y.clone();x.as_object_mut().unwrap().remove("color");y.as_object_mut().unwrap().remove("color");assert_eq!(x,y);}
        }}
    }
    #[test] fn independent_color_preserves_pose_and_legacy_neon(){
        let mut o=Options::default();o.frames=48;o.lighting="three_point".into();o.rotation="turntable".into();
        let base=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0,"pitch":0.3});
        o.performance="neon_pulse".into();let (_,_,legacy)=frame(&base,&[],&o,17,&Value::Null).unwrap();
        o.performance="hero_spin".into();o.lighting_color="neon_pulse".into();let (_,_,new)=frame(&base,&[],&o,17,&Value::Null).unwrap();assert_eq!(legacy,new);
        o.performance="tilt_spin".into();let (a,_,r)=frame(&base,&[],&o,17,&Value::Null).unwrap();o.lighting_color="neutral".into();let (b,_,s)=frame(&base,&[],&o,17,&Value::Null).unwrap();assert_eq!(a,b);assert_ne!(r["raytrace"],s["raytrace"]);
    }
    #[test] fn new_motion_pose_and_fixed_rig(){
        let mut o=Options::default();o.frames=48;o.pitch_deg=20.0;o.performance="tilt_spin".into();o.lighting="three_point".into();o.rotation="turntable".into();
        assert!((pose(&o,24).1.to_degrees()-35.0).abs()<1e-10);
        let base=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0,"pitch":20.0_f64.to_radians()});
        let (_,_,a)=frame(&base,&[],&o,24,&Value::Null).unwrap();o.performance="hero_spin".into();let (_,_,b)=frame(&base,&[],&o,24,&Value::Null).unwrap();assert_eq!(a["raytrace"],b["raytrace"]);
        o.performance="swing_view".into();assert!((pose(&o,12).0.to_degrees()-45.0).abs()<1e-10);assert!((pose(&o,36).0.to_degrees()+45.0).abs()<1e-10);
    }
    #[test] fn loop_envelopes(){for n in 4..=SHOWCASE_MAX_FRAMES{for p in ["hero_spin","dramatic_reveal","zoom_spin","catalog_turn"]{let (d0,e0)=motion(p,0,n);let (d1,e1)=motion(p,n,n);assert!((d0-d1).abs()<1e-12 && (e0-e1).abs()<1e-12);for i in 0..n{let (d,e)=motion(p,i,n);assert!((1.0..=1.30).contains(&d));assert!((-1.8..=0.0).contains(&e));}}}}
    #[test] fn hd_only_and_catalog(){let mut o=Options::default();o.performance="catalog_turn".into();o.rotation="turntable".into();configure_new(&mut o,false,&json!({})).unwrap();assert_eq!((o.width,o.height,o.fps),(1280,720,8));assert_eq!(o.background,"white");o.resolution="fhd".into();assert!(configure_new(&mut o,false,&json!({"resolution":"fhd"})).is_err());}
    #[test] fn zoom_does_not_move_lights(){let mut o=Options::default();o.performance="zoom_spin".into();o.lighting="three_point".into();o.rotation="turntable".into();let base=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});let (_,_,zoom)=frame(&base,&[],&o,0,&Value::Null).unwrap();o.performance="hero_spin".into();let (_,_,spin)=frame(&base,&[],&o,0,&Value::Null).unwrap();assert_eq!(zoom["raytrace"],spin["raytrace"]);assert_eq!(zoom["settings"]["camera"]["distance"],json!(130.0));}
}
