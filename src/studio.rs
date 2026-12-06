//! Render-only stage panels; no modelling commands and no saved setup changes.
use super::{invalid,num,xyz,Options,PluginError};
use serde_json::{json,Value};

fn panel(id:&str,c:[f64;3],u:[f64;3],v:[f64;3],r:[f64;3])->Value{
    json!({"id":id,"center_mm":c,"half_u_mm":u,"half_v_mm":v,"reflectance_linear":r})
}
pub(super) fn prepare(mut cam:Value,min:[f64;3],max:[f64;3],o:&Options)->Result<(Value,Vec<Value>),PluginError>{
    let size=[max[0]-min[0],max[1]-min[1],max[2]-min[2]];
    if size.iter().any(|x|!x.is_finite()||*x<0.0){return Err(invalid("bounds","Invalid product bounds"));}
    let extent=size.iter().copied().fold(0.0,f64::max);
    if !(0.001..=100_000.0).contains(&extent){return Err(invalid("bounds","Subject extent must be 0.001-100000 mm"));}
    let mut center=[(min[0]+max[0])*0.5,(min[1]+max[1])*0.5,(min[2]+max[2])*0.5];
    let mut half=[size[0]*0.5,size[1]*0.5,size[2]*0.5];
    let gap=(extent*0.0001).max(0.0001);
    let mut stage=Vec::new();
    if o.rotation=="turntable" {cam["up"]=json!("z");cam["frame"]=Value::Null;}
    if o.stage!="none"{
        // The SDK's passive stage uses orthogonal rectangles only; model remains unchanged.
        cam["up"]=json!("z");cam["frame"]=Value::Null;
        let side=(size[0].hypot(size[1])*0.58).max(extent*0.35).max(0.001);
        let top=min[2]-gap;
        let shade=if o.background=="white"{[0.55;3]}else{[0.085,0.09,0.10]};
        if o.stage=="pedestal"{
            let h=(extent*0.12).max(0.001);let bottom=top-h;let mid=(top+bottom)*0.5;let x=center[0];let y=center[1];
            stage.push(panel("pedestal_top",[x,y,top],[side,0.,0.],[0.,side,0.],shade));
            stage.push(panel("pedestal_front",[x,y-side,mid],[side,0.,0.],[0.,0.,h*0.5],shade));
            stage.push(panel("pedestal_back",[x,y+side,mid],[-side,0.,0.],[0.,0.,h*0.5],shade));
            stage.push(panel("pedestal_right",[x+side,y,mid],[0.,side,0.],[0.,0.,h*0.5],shade));
            stage.push(panel("pedestal_left",[x-side,y,mid],[0.,-side,0.],[0.,0.,h*0.5],shade));
            stage.push(panel("floor",[x,y,bottom-gap],[side*3.,0.,0.],[0.,side*3.,0.],if o.background=="white"{[0.65;3]}else{[0.035;3]}));
            center[2]=(max[2]+bottom)*0.5;half=[side.max(half[0]),side.max(half[1]),(max[2]-bottom)*0.5];
        }else{
            stage.push(panel("floor",[center[0],center[1],top],[side*3.,0.,0.],[0.,side*3.,0.],shade));
        }
    }
    cam["target"]=json!(center);cam["pitch"]=json!(o.pitch_deg.to_radians());cam["roll"]=json!(0.0);
    // Orbit framing for every yaw, rather than fitting only the initial side.
    let radius=(half.iter().map(|v|v*v).sum::<f64>()).sqrt().max(0.001);
    let aspect=o.width as f64/o.height as f64;let fov=num(&cam,"fov")?;
    let required=if fov==0.0{2.0*radius/(0.8*aspect.min(1.0))}else{let a=(fov*0.5).min(((fov*0.5).tan()*aspect).atan());radius/a.sin()};
    let distance=num(&cam,"distance")?.max(required*1.08)*100.0/o.zoom_percent;
    if !distance.is_finite()||distance<=0.0||distance>1e9{return Err(invalid("camera.distance","Invalid framed distance"));}
    cam["distance"]=json!(distance);
    Ok((cam,stage))
}
fn light(target:[f64;3],d:f64,offset:[f64;3],rgb:[f64;3],power:f64,inner:f64,outer:f64)->Value{
    let p=[target[0]+d*offset[0],target[1]+d*offset[1],target[2]+d*offset[2]];
    let axis=[target[0]-p[0],target[1]-p[1],target[2]-p[2]];
    let norm=axis.iter().map(|v|v*v).sum::<f64>().sqrt();
    json!({"position_mm":p,"color":rgb,"intensity":power,"reference_distance_mm":norm,"minimum_distance_mm":(norm*0.01).max(0.001),"cone":{"emitted_axis":[axis[0]/norm,axis[1]/norm,axis[2]/norm],"inner_half_angle_radians":inner,"outer_half_angle_radians":outer}})
}
// SolidCraft yaw rotates the camera clockwise about +Z (Rz(-yaw)).
// Apply the same inverse rotation to the virtual studio while leaving the CAD
// model untouched: in the fixed camera/studio frame only the subject rotates.
fn rot(v:[f64;3],angle:f64)->[f64;3]{let (s,c)=angle.sin_cos();[c*v[0]-s*v[1],s*v[0]+c*v[1],v[2]]}
fn rot_point(p:[f64;3],pivot:[f64;3],angle:f64)->[f64;3]{let v=rot([p[0]-pivot[0],p[1]-pivot[1],p[2]-pivot[2]],angle);[pivot[0]+v[0],pivot[1]+v[1],pivot[2]+v[2]]}
fn rotate_stage(stage:&[Value],pivot:[f64;3],angle:f64)->Result<Vec<Value>,PluginError>{
    stage.iter().map(|p|{let mut q=p.clone();q["center_mm"]=json!(rot_point(xyz(p,"center_mm")?,pivot,angle));q["half_u_mm"]=json!(rot(xyz(p,"half_u_mm")?,angle));q["half_v_mm"]=json!(rot(xyz(p,"half_v_mm")?,angle));Ok(q)}).collect()
}
fn area(t:[f64;3],d:f64,offset:[f64;3],size:f64,rgb:[f64;3],intensity:f64,angle:f64)->Value{
    let a=rot(offset,angle);let center=[t[0]+a[0]*d,t[1]+a[1]*d,t[2]+a[2]*d];
    let norm=(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]).sqrt();let n=[-a[0]/norm,-a[1]/norm,-a[2]/norm];
    let xy=n[0].hypot(n[1]);let u=[-n[1]/xy,n[0]/xy,0.0];
    let v=[n[1]*u[2]-n[2]*u[1],n[2]*u[0]-n[0]*u[2],n[0]*u[1]-n[1]*u[0]];
    json!({"center_mm":center,"edge_u_mm":u.map(|x|x*d*size),"edge_v_mm":v.map(|x|x*d*size),"color":rgb,"intensity":intensity})
}
// GPU uses half edges and RGB radiance, unlike the CPU full edges/color/intensity.
fn gpu_area(t:[f64;3],d:f64,offset:[f64;3],size:f64,rgb:[f64;3],intensity:f64,angle:f64)->Result<Value,PluginError>{
    let a=area(t,d,offset,size,rgb,intensity,angle);
    let u=xyz(&a,"edge_u_mm")?.map(|x|x*0.5);
    let v=xyz(&a,"edge_v_mm")?.map(|x|x*0.5);
    Ok(json!({"center":a["center_mm"],"u":u,"v":v,"radiance":rgb.map(|x|x*intensity)}))
}
pub(super) fn request_at(cam:&Value,stage:&[Value],o:&Options,offset:f64)->Result<Value,PluginError>{
    let bg=match o.background.as_str(){"white"=>[235,238,242],"blue"=>[20,32,54],_=>[24,26,30]};
    let mut settings=json!({"camera":cam,"width":o.width,"height":o.height,"background":bg});
    if o.lighting=="raster"{return Ok(json!({"settings":settings,"integrator":"raster","studio_weights":[1.0,0.15,0.35]}));}
    let t=xyz(cam,"target")?;let d=num(cam,"distance")?;if d<=0.0{return Err(invalid("camera.distance","Must be positive"));}
    let gain=2.0_f64.powf(o.light_ev);
    let turn=o.rotation=="turntable";
    let angle=if turn {-num(cam,"yaw")?}else{0.0};
    let mut lights=vec![light(t,d,rot([0.45,-0.55,0.8],angle),[1.0,0.93,0.83],3.0*gain,0.35,0.7)];
    if o.lighting=="three_point"{
        lights.push(light(t,d,rot([-0.65,-0.25,0.42],angle),[0.82,0.90,1.0],1.35*gain,0.4,0.85));
        lights.push(light(t,d,rot([0.15,0.65,0.65],angle),[0.92,0.96,1.0],2.5*gain,0.35,0.8));
    }
    settings["exposure_ev"]=json!(0.0);
    if !stage.is_empty(){settings["stage"]=if turn {json!(rotate_stage(stage,t,-offset)?)}else{json!(stage)};}
    if o.lighting=="gpu_path" {
        let (samples,depth)=match o.quality.as_str(){"standard"=>(64,8),"high"=>(256,12),_=>(16,4)};
        // Constant environment avoids an external HDR asset and is rotationally invariant.
        // Place large emitters off the optical axis, beyond the subject, to reduce visible cards.
        let rig=vec![
            gpu_area(t,d,[0.90,-0.75,1.05],0.75,[1.0,0.95,0.88],8.0*gain,angle)?,
            gpu_area(t,d,[-0.95,-0.45,0.75],0.65,[0.88,0.94,1.0],4.0*gain,angle)?,
            gpu_area(t,d,[0.25,0.95,0.95],0.65,[0.95,0.97,1.0],6.0*gain,angle)?,
        ];
        return Ok(json!({"settings":settings,"progressive":true,"samples":samples,"max_depth":depth,
            "seed":0,"tone_map":"aces_fitted","denoise":true,
            "lighting":{"environment":[0.16*gain,0.16*gain,0.16*gain],"area_lights":rig}}));
    }
    let spp=match o.quality.as_str(){"standard"=>4,"high"=>16,_=>1};
    let mut raytrace=json!({"lights":[],"punctual_lights":lights});
    // Preserve legacy draft + orbit request exactly for older checkpoints.
    if o.quality!="draft" {raytrace["primary_samples"]=json!(spp);raytrace["budget"]=json!("studio");}
    if o.lighting=="softbox"{
        raytrace["punctual_lights"]=json!([]);
        raytrace["area_lights"]=json!([
            area(t,d,[0.45,-0.55,0.8],0.75,[1.0,0.95,0.88],7.0*gain,angle),
            area(t,d,[-0.65,-0.25,0.42],0.65,[0.88,0.94,1.0],3.0*gain,angle),
            area(t,d,[0.15,0.65,0.65],0.65,[0.95,0.97,1.0],5.0*gain,angle)
        ]);
        raytrace["area_samples"]=json!(if o.quality=="high"{16}else if o.quality=="standard"{4}else{1});
        raytrace["budget"]=json!("studio");
    }
    Ok(json!({"settings":settings,"integrator":"raytrace","raytrace":raytrace}))
}
// V0.0.8: tighter projected framing. Preserve the v0.0.7 recipe above for
// existing checkpoints; the floor is never part of the composition bounds.
fn corners(lo:[f64;3],hi:[f64;3])->Vec<[f64;3]>{
    let mut points=Vec::with_capacity(8);
    for x in [lo[0],hi[0]] {for y in [lo[1],hi[1]] {for z in [lo[2],hi[2]] {points.push([x,y,z]);}}}
    points
}
fn dot(a:[f64;3],b:[f64;3])->f64{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn distance_for(points:&[[f64;3]],target:[f64;3],yaw:f64,pitch:f64,fov:f64,aspect:f64)->f64{
    let (sy,cy)=yaw.sin_cos();let (sp,cp)=pitch.sin_cos();
    let right=[cy,-sy,0.0];let up=[sp*sy,sp*cy,cp];let back=[-cp*sy,-cp*cy,sp];
    let mut required=0.001_f64;
    for p in points {let q=[p[0]-target[0],p[1]-target[1],p[2]-target[2]];
        let span=(dot(q,right).abs()/aspect).max(dot(q,up).abs())*1.12;
        let d=if fov==0.0{(span/0.4).max(dot(q,back)+0.001)}else{dot(q,back)+span/(fov*0.5).tan()};
        required=required.max(d);
    }
    required
}
pub(super) fn prepare_v8(mut cam:Value,min:[f64;3],max:[f64;3],o:&Options)->Result<(Value,Vec<Value>),PluginError>{
    let size=[max[0]-min[0],max[1]-min[1],max[2]-min[2]];
    if size.iter().any(|x|!x.is_finite()||*x<0.0){return Err(invalid("bounds","Invalid product bounds"));}
    let extent=size.iter().copied().fold(0.0,f64::max);
    if !(0.001..=100_000.0).contains(&extent){return Err(invalid("bounds","Subject extent must be 0.001-100000 mm"));}
    // Non-Z design frames in the old orbit-only/no-stage mode keep the legacy fit.
    if o.rotation=="orbit" && o.stage=="none" && (cam["frame"].is_object() || cam["up"].as_str()==Some("y")) {return prepare(cam,min,max,o);}
    cam["up"]=json!("z");cam["frame"]=Value::Null;
    let x=(min[0]+max[0])*0.5;let y=(min[1]+max[1])*0.5;
    let gap=(extent*0.0001).max(0.0001);let top=min[2]-gap;
    let mut bottom=min[2];let mut stage=Vec::new();let mut plinth=Vec::new();
    let white=o.background=="white";
    let shade=if white{[0.52,0.52,0.52]}else{[0.055,0.06,0.07]};
    let floor=if white{[0.65;3]}else if o.background=="blue"{[0.026,0.038,0.06]}else{[0.025,0.027,0.031]};
    if matches!(o.stage.as_str(),"pedestal"|"slim_pedestal"|"tall_pedestal"|"round_steps") {
        // A still uses the longest XY side; an animation needs diagonal clearance
        // so the stationary square supports the entire rotating model footprint.
        let span=if o.frames==1 {size[0].max(size[1])}else{size[0].hypot(size[1])};
        let side=(span*0.56).max(extent*0.17).max(0.001);
        let height_ratio=match o.stage.as_str(){"slim_pedestal"=>0.025,"tall_pedestal"=>0.16,_=>0.065};
        let h=(extent*height_ratio).max(0.001);bottom=top-h;let mid=(top+bottom)*0.5;
        if o.stage=="round_steps" {
            // Six adjacent top strips approximate a disc using only the SDK's
            // rectangular panels. Side faces close the stepped perimeter.
            // Radius margin keeps the rotating XY bounding circle supported.
            let r=(side*1.18).max(size[0].hypot(size[1])*0.65).max(0.002);let dy=r/3.0;
            let widths=[0.58*r,0.87*r,0.99*r,0.99*r,0.87*r,0.58*r];
            for (j,&w) in widths.iter().enumerate(){
                let yc=y-r+(j as f64+0.5)*dy;
                stage.push(panel(&format!("round_top_{j}"),[x,yc,top],[w,0.,0.],[0.,dy*0.5,0.],shade));
                for sign in [-1.0_f64,1.0]{
                    let suffix=if sign<0.0{"l"}else{"r"};
                    stage.push(panel(&format!("round_side_{j}_{suffix}"),[x+sign*w,yc,mid],[0.,sign*dy*0.5,0.],[0.,0.,h*0.5],shade));
                }
            }
            for j in 0..=6 {
                let a=if j==0{0.0}else{widths[j-1]};let b=if j==6{0.0}else{widths[j]};
                let lo=a.min(b);let hi=a.max(b);let half=(hi-lo)*0.5;
                if half<1e-4{continue;}
                let yc=y-r+j as f64*dy;
                let normal=if b>a{1.0}else{-1.0};
                for sign in [-1.0_f64,1.0]{let suffix=if sign<0.0{"l"}else{"r"};
                    stage.push(panel(&format!("round_step_{j}_{suffix}"),[x+sign*(hi+lo)*0.5,yc,mid],[normal*half,0.,0.],[0.,0.,h*0.5],shade));
                }
            }
            // Conservative box for all camera elevations; no floor in the fit.
            plinth=corners([x-r,y-r,bottom],[x+r,y+r,top]);
        }else{
        stage.push(panel("pedestal_top",[x,y,top],[side,0.,0.],[0.,side,0.],shade));
        stage.push(panel("pedestal_front",[x,y-side,mid],[side,0.,0.],[0.,0.,h*0.5],shade));
        stage.push(panel("pedestal_back",[x,y+side,mid],[-side,0.,0.],[0.,0.,h*0.5],shade));
        stage.push(panel("pedestal_right",[x+side,y,mid],[0.,side,0.],[0.,0.,h*0.5],shade));
        stage.push(panel("pedestal_left",[x-side,y,mid],[0.,-side,0.],[0.,0.,h*0.5],shade));
        plinth=corners([x-side,y-side,bottom],[x+side,y+side,top]);
        }
    }
    if o.stage!="none" {
        // Extend the floor well outside the composition (finite SDK rectangle).
        let side=(extent*32.0).clamp(0.001,1e6);
        stage.push(panel("floor",[x,y,if matches!(o.stage.as_str(),"pedestal"|"slim_pedestal"|"tall_pedestal"|"round_steps"){bottom-gap}else{top}],[side,0.,0.],[0.,side,0.],floor));
    }
    let target=[x,y,(max[2]+bottom)*0.5];let pitch=o.pitch_deg.to_radians();let yaw=num(&cam,"yaw")?;
    let fov=num(&cam,"fov")?;let aspect=o.width as f64/o.height as f64;
    if !(0.0..std::f64::consts::PI).contains(&fov){return Err(invalid("camera.fov","Invalid field of view"));}
    let points=corners(min,max);let mut required=0.001_f64;
    for i in 0..o.frames {
        let (offset,frame_pitch)=super::performance::pose(o,i);
        required=required.max(distance_for(&points,target,yaw+offset,frame_pitch,fov,aspect));
        let plinth_yaw=if o.rotation=="turntable"{yaw}else{yaw+offset};
        required=required.max(distance_for(&plinth,target,plinth_yaw,frame_pitch,fov,aspect));
    }
    let distance=required*100.0/o.zoom_percent;
    if !distance.is_finite()||distance<=0.0||distance>1e9{return Err(invalid("camera.distance","Invalid framed distance"));}
    cam["target"]=json!(target);cam["pitch"]=json!(pitch);cam["roll"]=json!(0.0);cam["distance"]=json!(distance);
    Ok((cam,stage))
}
fn gpu_quality(q:&str)->(u32,u32){match q{"standard"=>(128,8),"high"=>(256,10),"hero"=>(512,12),_=>(32,6)}}
pub(super) fn request_v8(cam:&Value,stage:&[Value],o:&Options,offset:f64,scene:&Value)->Result<Value,PluginError>{
    if o.lighting!="gpu_path" {return request_at(cam,stage,o,offset);}
    let lo=xyz(&scene["bounds"],"min")?;let hi=xyz(&scene["bounds"],"max")?;
    let scale=(0..3).map(|i|hi[i]-lo[i]).fold(0.0_f64,f64::max);
    if !(0.001..=100_000.0).contains(&scale){return Err(invalid("bounds","Invalid studio scale"));}
    let target=xyz(cam,"target")?;let turn=o.rotation=="turntable";
    // Align every new rig with the initial camera, then keep it fixed in the
    // virtual studio (or fixed in model space for Camera Orbit).
    let angle=-num(cam,"yaw")?+if turn{0.0}else{offset};
    let gain=2.0_f64.powf(o.light_ev);
    let (powers,env,sizes)=match o.studio_style.as_str(){
        "softbox"=>([13.,7.,10.],0.30,[1.20,1.10,1.05]),
        "dark_product"=>([12.,3.,18.],0.10,[0.80,0.75,0.80]),
        "white_catalog"=>([14.,10.,9.],0.55,[1.20,1.20,1.10]),
        _=>([16.,5.,15.],0.26,[1.05,0.90,0.85]),
    };
    let rig=vec![
        gpu_area(target,scale,[1.30,-1.05,1.60],sizes[0],[1.0,0.97,0.94],powers[0]*gain,angle)?,
        gpu_area(target,scale,[-1.55,-0.45,1.0],sizes[1],[0.94,0.97,1.0],powers[1]*gain,angle)?,
        gpu_area(target,scale,[0.65,1.45,1.35],sizes[2],[0.97,0.99,1.0],powers[2]*gain,angle)?,
    ];
    let bg=match o.background.as_str(){"white"=>[242,244,247],"blue"=>[18,29,49],_=>[23,25,29]};
    let (samples,depth)=gpu_quality(&o.quality);
    let panels=if turn {rotate_stage(stage,target,-offset)?}else{stage.to_vec()};
    Ok(json!({"settings":{"camera":cam,"width":o.width,"height":o.height,"background":bg,"exposure_ev":o.exposure_ev,"stage":panels},
        "progressive":true,"samples":samples,"max_depth":depth,"seed":0,"tone_map":"aces_fitted","denoise":true,
        "lighting":{"environment":[env*gain,env*gain,env*gain],"area_lights":rig}}))
}
// v9 changes only the GPU sample/depth recipe. Keep v8 intact for old checkpoints.
fn gpu_quality_v9(o:&Options)->(u32,u32){
    if o.width.max(o.height)>=1920 {
        match o.quality.as_str(){"high"=>(160,8),"hero"=>(256,10),_=>gpu_quality(&o.quality)}
    } else {gpu_quality(&o.quality)}
}
pub(super) fn request_v9(cam:&Value,stage:&[Value],o:&Options,offset:f64,scene:&Value)->Result<Value,PluginError>{
    let mut r=request_v8(cam,stage,o,offset,scene)?;
    if o.lighting=="gpu_path" {
        let (samples,depth)=gpu_quality_v9(o);
        r["samples"]=json!(samples);r["max_depth"]=json!(depth);
    }
    Ok(r)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn new_stages_are_bounded_and_below_model(){
        let mut o=Options::default();o.width=1280;o.height=720;o.frames=48;o.rotation="turntable".into();
        let c=json!({"target":[0,0,0],"yaw":0.7,"pitch":0.3,"fov":0.0,"distance":1000.0});
        for (stage,count) in [("slim_pedestal",6),("tall_pedestal",6),("round_steps",31)] {
            o.stage=stage.into();let (_,panels)=prepare_v8(c.clone(),[-20.,-10.,0.],[20.,10.,15.],&o).unwrap();
            assert_eq!(panels.len(),count);assert!(panels.len()<=32);
            let mut ids=std::collections::BTreeSet::new();
            for p in panels {let c=xyz(&p,"center_mm").unwrap();let u=xyz(&p,"half_u_mm").unwrap();let v=xyz(&p,"half_v_mm").unwrap();assert!(ids.insert(p["id"].as_str().unwrap().to_owned()));assert!(c[2]+u[2].abs()+v[2].abs()<0.0);assert!(dot(u,v).abs()<1e-9);}
        }
    }
    #[test] fn v9_gpu_quality_by_resolution(){
        let mut o=Options::default();o.lighting="gpu_path".into();o.frames=1;o.output="png".into();
        let cam=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});
        let scene=json!({"bounds":{"min":[-20,-10,0],"max":[20,10,15]}});
        for (w,h,expected) in [(1280,720,[(32,6),(128,8),(256,10),(512,12)]),(1920,1080,[(32,6),(128,8),(160,8),(256,10)]),(1080,1920,[(32,6),(128,8),(160,8),(256,10)]),(1920,1920,[(32,6),(128,8),(160,8),(256,10)])] {
            o.width=w;o.height=h;
            for (q,(samples,depth)) in ["draft","standard","high","hero"].into_iter().zip(expected) {
                o.quality=q.into();let r=request_v9(&cam,&[],&o,0.0,&scene).unwrap();
                assert_eq!(r["samples"],json!(samples));assert_eq!(r["max_depth"],json!(depth));
                assert_eq!(r["settings"]["width"],json!(w));assert_eq!(r["settings"]["height"],json!(h));
                let mut old=request_v8(&cam,&[],&o,0.0,&scene).unwrap();old["samples"]=json!(samples);old["max_depth"]=json!(depth);assert_eq!(r,old);
            }
        }
        o.lighting="softbox".into();o.quality="high".into();
        assert_eq!(request_v9(&cam,&[],&o,0.0,&scene).unwrap(),request_v8(&cam,&[],&o,0.0,&scene).unwrap());
    }
    #[test] fn pedestal_is_below_model(){let o=Options::default();let c=json!({"target":[0,0,0],"yaw":0.0,"pitch":0.3,"fov":0.0,"distance":100.0});let (cam,s)=prepare(c,[-10.,-20.,0.],[10.,20.,15.],&o).unwrap();assert_eq!(s.len(),6);for p in s{let z=p["center_mm"][2].as_f64().unwrap();let u=p["half_u_mm"][2].as_f64().unwrap().abs();let v=p["half_v_mm"][2].as_f64().unwrap().abs();assert!(z+u+v<0.0);}assert!(cam["distance"].as_f64().unwrap()>0.0);}
    #[test] fn fixed_studio_rotation(){let mut o=Options::default();o.rotation="turntable".into();let c=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});let mut c2=c.clone();c2["yaw"]=json!(std::f64::consts::FRAC_PI_2);let a=request_at(&c,&[],&o,0.0).unwrap();let b=request_at(&c2,&[],&o,std::f64::consts::FRAC_PI_2).unwrap();let p=xyz(&a["raytrace"]["punctual_lights"][0],"position_mm").unwrap();let q=xyz(&b["raytrace"]["punctual_lights"][0],"position_mm").unwrap();let e=rot(p,-std::f64::consts::FRAC_PI_2);for i in 0..3{assert!((q[i]-e[i]).abs()<1e-8);}}
    #[test] fn rotated_stage_is_fixed_relative_to_camera(){let p=panel("test",[12.,20.,-2.],[3.,0.,0.],[0.,4.,0.],[0.1;3]);let pivot=[10.,20.,0.];let r=rotate_stage(&[p],pivot,-std::f64::consts::FRAC_PI_2).unwrap();let q=xyz(&r[0],"center_mm").unwrap();assert!((q[0]-10.).abs()<1e-8 && (q[1]-18.).abs()<1e-8 && (q[2]+2.).abs()<1e-8);let u=xyz(&r[0],"half_u_mm").unwrap();assert!(u[0].abs()<1e-8&&(u[1]+3.).abs()<1e-8);}
    #[test] fn quality_recipe(){let mut o=Options::default();o.quality="high".into();o.lighting="softbox".into();let c=json!({"target":[0,0,0],"distance":100.0});let r=request_at(&c,&[],&o,0.0).unwrap();assert_eq!(r["raytrace"]["primary_samples"],json!(16));assert_eq!(r["raytrace"]["area_samples"],json!(16));assert_eq!(r["raytrace"]["budget"],json!("studio"));assert_eq!(r["raytrace"]["area_lights"].as_array().unwrap().len(),3);}
    #[test] fn gpu_recipe_and_half_edges(){
        let mut o=Options::default();o.lighting="gpu_path".into();o.quality="high".into();
        let c=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});
        let r=request_at(&c,&[],&o,0.0).unwrap();
        assert_eq!(r["progressive"],json!(true));assert_eq!(r["samples"],json!(256));assert_eq!(r["max_depth"],json!(12));
        assert_eq!(r["denoise"],json!(true));assert_eq!(r["tone_map"],json!("aces_fitted"));assert!(r.get("raytrace").is_none());
        let l=&r["lighting"]["area_lights"][0];let u=xyz(l,"u").unwrap();let v=xyz(l,"v").unwrap();
        let length=|x:[f64;3]|x.iter().map(|a|a*a).sum::<f64>().sqrt();
        assert!((length(u)-37.5).abs()<1e-8);assert!((length(v)-37.5).abs()<1e-8);
        assert!((u.iter().zip(v).map(|(a,b)|a*b).sum::<f64>()).abs()<1e-8);
        assert_eq!(l["radiance"][0],json!(8.0));
    }
    #[test] fn gpu_fixed_studio(){
        let mut o=Options::default();o.lighting="gpu_path".into();o.rotation="turntable".into();
        let c=json!({"target":[5.,8.,2.],"distance":100.0,"yaw":0.0});let mut c2=c.clone();c2["yaw"]=json!(std::f64::consts::FRAC_PI_2);
        let a=request_at(&c,&[],&o,0.0).unwrap();let b=request_at(&c2,&[],&o,std::f64::consts::FRAC_PI_2).unwrap();
        let p=xyz(&a["lighting"]["area_lights"][0],"center").unwrap();let q=xyz(&b["lighting"]["area_lights"][0],"center").unwrap();
        let e=rot_point(p,[5.,8.,2.],-std::f64::consts::FRAC_PI_2);for i in 0..3{assert!((q[i]-e[i]).abs()<1e-8);}
    }
    #[test] fn three_point_recipe(){let mut o=Options::default();o.lighting="three_point".into();let c=json!({"target":[0,0,0],"distance":100.0});let r=request_at(&c,&[],&o,0.0).unwrap();assert_eq!(r["raytrace"]["punctual_lights"].as_array().unwrap().len(),3);}
    #[test] fn v8_quality_presets_and_exposure(){
        let mut o=Options::default();o.lighting="gpu_path".into();o.frames=1;o.output="png".into();o.exposure_ev=0.5;
        let cam=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});
        let scene=json!({"bounds":{"min":[-20,-10,0],"max":[20,10,15]}});
        for (q,spp,depth) in [("draft",32,6),("standard",128,8),("high",256,10),("hero",512,12)] {
            o.quality=q.into();let r=request_v8(&cam,&[],&o,0.0,&scene).unwrap();
            assert_eq!(r["samples"],json!(spp));assert_eq!(r["max_depth"],json!(depth));assert_eq!(r["settings"]["exposure_ev"],json!(0.5));
            assert_eq!(r["denoise"],json!(true));assert_eq!(r["lighting"]["area_lights"].as_array().unwrap().len(),3);
        }
    }
    #[test] fn v8_tighter_fit_and_stage(){
        let mut o=Options::default();o.frames=1;o.rotation="turntable".into();o.width=1280;o.height=720;
        let c=json!({"target":[0,0,0],"yaw":0.7,"pitch":0.3,"fov":0.0,"distance":1000.0});
        let (cam,s)=prepare_v8(c,[-20.,-10.,0.],[20.,10.,15.],&o).unwrap();
        assert_eq!(s.len(),6);assert!(num(&cam,"distance").unwrap()<150.0);
        let top=&s[0];assert!((xyz(top,"half_u_mm").unwrap()[0]*2.0-44.8).abs()<1e-8);
        for p in &s {let c=xyz(p,"center_mm").unwrap();let u=xyz(p,"half_u_mm").unwrap();let v=xyz(p,"half_v_mm").unwrap();assert!(c[2]+u[2].abs()+v[2].abs()<0.0);}
    }
    #[test] fn v8_projection_fits_every_frame(){
        let lo=[-20.,-10.,0.];let hi=[20.,10.,15.];let points=corners(lo,hi);
        let mut o=Options::default();o.stage="none".into();o.rotation="turntable".into();o.frames=64;
        for (w,h) in [(1280,720),(720,1280),(1280,1280)] {for fov in [0.0,0.6] {
            o.width=w;o.height=h;
            let c=json!({"target":[0,0,0],"yaw":0.4,"pitch":0.3,"fov":fov,"distance":500.0});
            let (cam,_)=prepare_v8(c,lo,hi,&o).unwrap();let d=num(&cam,"distance").unwrap();let target=xyz(&cam,"target").unwrap();
            for i in 0..o.frames {let yaw=0.4+std::f64::consts::TAU*i as f64/o.frames as f64;
                assert!(d+1e-8>=distance_for(&points,target,yaw,o.pitch_deg.to_radians(),fov,w as f64/h as f64));}
        }}
    }
    #[test] fn v8_rig_does_not_change_with_zoom(){
        let mut o=Options::default();o.lighting="gpu_path".into();o.rotation="turntable".into();
        let c=json!({"target":[0,0,0],"distance":100.0,"yaw":0.0});let mut c2=c.clone();c2["distance"]=json!(50.0);
        let scene=json!({"bounds":{"min":[-20,-10,0],"max":[20,10,15]}});
        assert_eq!(request_v8(&c,&[],&o,0.0,&scene).unwrap()["lighting"],request_v8(&c2,&[],&o,0.0,&scene).unwrap()["lighting"]);
    }

}
