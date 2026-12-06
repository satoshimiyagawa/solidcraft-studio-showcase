//! Streaming GIF. Full-resolution PNGs remain the masters.
use std::{borrow::Cow,cell::Cell,io::{self,Cursor,Write}};
use super::FILE_LIMIT;
#[cfg(not(test))]
use super::{cancel_check,gif_budget_ok};

pub(super) fn quality_edge(q:&str)->Option<u32>{match q{"compact"=>Some(480),"standard"=>Some(640),"high"=>Some(960),"maximum"=>Some(1280),_=>None}}
fn dims(w:u32,h:u32,edge:u32)->(u16,u16){let m=w.max(h);if m<=edge{(w as u16,h as u16)}else{(((w*edge)/m).max(1)as u16,((h*edge)/m).max(1)as u16)}}
struct Image {w:u16,rgb:Vec<u8>}
// Fractional area averaging, always resample the original RGB, never indexed pixels.
fn decode(bytes:&[u8],width:u32,height:u32,edge:u32)->Result<Image,String>{
    if bytes.len()>FILE_LIMIT{return Err("PNG exceeds SDK read limit".into());}
    let mut d=png::Decoder::new(Cursor::new(bytes));d.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
    let mut r=d.read_info().map_err(|e|format!("PNG header: {e}"))?;
    if r.info().width!=width||r.info().height!=height{return Err("PNG dimensions differ from request".into());}
    if r.output_buffer_size()>1920*1920*4{return Err("PNG decode exceeds pixel budget".into());}
    let mut buf=vec![0;r.output_buffer_size()];let info=r.next_frame(&mut buf).map_err(|e|format!("PNG decode: {e}"))?;
    let channels=match info.color_type{png::ColorType::Rgb=>3,png::ColorType::Rgba=>4,png::ColorType::Grayscale=>1,png::ColorType::GrayscaleAlpha=>2,_=>return Err("Unsupported PNG color type".into())};
    let (w,h)=dims(width,height,edge);
    if u32::from(w)==width && u32::from(h)==height && channels==3 {
        buf.truncate(info.buffer_size());return Ok(Image{w,rgb:buf});
    }
    let (dw,dh)=(u32::from(w),u32::from(h));let mut rgb=Vec::with_capacity(dw as usize*dh as usize*3);
    for y in 0..dh {for x in 0..dw {
        let (left,right,top,bottom)=(x*width,(x+1)*width,y*height,(y+1)*height);
        let mut sum=[0u64;3];let mut weight=0u64;
        for sy in top/dh..((bottom+dh-1)/dh).min(height){
            let wy=((sy+1)*dh).min(bottom)- (sy*dh).max(top);
            for sx in left/dw..((right+dw-1)/dw).min(width){
                let wx=((sx+1)*dw).min(right)-(sx*dw).max(left);let a=u64::from(wx)*u64::from(wy);
                let i=((sy*width+sx)as usize)*channels;
                for k in 0..3{sum[k]+=a*u64::from(buf[i+if channels<3{0}else{k}]);}weight+=a;
            }
        }
        for v in sum{rgb.push(((v+weight/2)/weight)as u8);}
    }}
    Ok(Image{w,rgb})
}
const BINS:usize=32*32*32;
fn bin(p:&[u8])->usize{((p[0] as usize>>3)<<10)|((p[1] as usize>>3)<<5)|(p[2] as usize>>3)}
#[derive(Clone,Copy,Default)]
struct Stat{n:u64,s:[u64;3]}
#[derive(Clone)]
struct Color{n:u64,rgb:[u8;3]}
fn box_stats(a:&[Color])->(usize,u64){
    let mut lo=[255u8;3];let mut hi=[0u8;3];let mut n=0u64;
    for c in a{n+=c.n;for k in 0..3{lo[k]=lo[k].min(c.rgb[k]);hi[k]=hi[k].max(c.rgb[k]);}}
    let axis=(0..3).max_by_key(|&k|hi[k]-lo[k]).unwrap();
    (axis,if a.len()>1{n*u64::from(hi[axis]-lo[axis])}else{0})
}
fn palette(hist:&[Stat],table:usize)->Vec<u8>{
    debug_assert!(matches!(table,32|64|128|256));
    let opaque=table-1;
    let colors:Vec<Color>=hist.iter().filter(|s|s.n!=0).map(|s|Color{n:s.n,rgb:std::array::from_fn(|k|((s.s[k]+s.n/2)/s.n)as u8)}).collect();
    let mut boxes=vec![colors];
    while boxes.len()<opaque{
        let Some((i,(axis,score)))=boxes.iter().enumerate().map(|(i,a)|(i,box_stats(a))).filter(|(_,(_,s))|*s>0).max_by_key(|(_,(_,s))|*s) else{break;};
        if score==0{break;}
        let mut a=boxes.swap_remove(i);a.sort_unstable_by_key(|c|c.rgb[axis]);let half=a.iter().map(|c|c.n).sum::<u64>()/2;
        let mut acc=0;let mut split=1;for (j,c) in a.iter().take(a.len()-1).enumerate(){acc+=c.n;split=j+1;if acc>=half{break;}}
        let b=a.split_off(split);boxes.push(a);boxes.push(b);
    }
    let mut p=Vec::with_capacity(table*3);
    for a in boxes{let n=a.iter().map(|c|c.n).sum::<u64>();if n==0{continue;}
        for k in 0..3{let s=a.iter().map(|c|c.n*u64::from(c.rgb[k])).sum::<u64>();p.push(((s+n/2)/n)as u8);}}
    if p.is_empty(){p.extend_from_slice(&[0,0,0]);}
    // GIF palette must hold at least two colors; duplicate the last color to fill.
    while p.len()<table*3{let v=[p[p.len()-3],p[p.len()-2],p[p.len()-1]];p.extend_from_slice(&v);}p
}
fn err(a:[u8;3],b:&[u8])->u32{(0..3).map(|k|{let d=i32::from(a[k])-i32::from(b[k]);(d*d)as u32*[2,3,1][k]}).sum()}
fn lookup(p:&[u8])->Vec<[u8;4]>{
    (0..BINS).map(|i|{
        let c=[((i>>10)*8+4)as u8,(((i>>5)&31)*8+4)as u8,((i&31)*8+4)as u8];
        let mut best=[(u32::MAX,0u8);4];
        for (j,b) in p.chunks_exact(3).take(p.len()/3-1).enumerate(){let e=err(c,b);if e<best[3].0{let mut k=3;while k>0&&e<best[k-1].0{best[k]=best[k-1];k-=1;}best[k]=(e,j as u8);}}
        best.map(|b|b.1)
    }).collect()
}
fn indexed(f:&Image,p:&[u8],lut:&[[u8;4]],dither:bool)->Vec<u8>{
    const BAYER:[i32;16]=[0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5];
    f.rgb.chunks_exact(3).enumerate().map(|(i,c)|{
        let x=i%f.w as usize;let y=i/f.w as usize;
        let d=if dither{(BAYER[(y%4)*4+x%4]-8)/2}else{0};
        let q=std::array::from_fn(|k|(i32::from(c[k])+d).clamp(0,255)as u8);
        *lut[bin(&q)].iter().min_by_key(|&&j|err(q,&p[j as usize*3..j as usize*3+3])).unwrap()
    }).collect()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Rect { x:u16,y:u16,w:u16,h:u16 }
fn changed_rect(previous:&[u8],current:&[u8],w:u16,h:u16,channels:usize)->Rect {
    let full=Rect{x:0,y:0,w,h};
    if previous.len()!=current.len(){return full;}
    let (mut x0,mut y0,mut x1,mut y1)=(w,h,0u16,0u16);
    for (i,(a,b)) in previous.chunks_exact(channels).zip(current.chunks_exact(channels)).enumerate(){
        if a!=b {let x=(i%usize::from(w))as u16;let y=(i/usize::from(w))as u16;
            x0=x0.min(x);y0=y0.min(y);x1=x1.max(x);y1=y1.max(y);}
    }
    if x0==w {return Rect{x:0,y:0,w:1,h:1};}
    Rect{x:x0,y:y0,w:x1-x0+1,h:y1-y0+1}
}
fn crop(data:&[u8],width:u16,r:Rect,channels:usize)->Vec<u8>{
    let stride=usize::from(width)*channels;let size=usize::from(r.w)*channels;
    let mut out=Vec::with_capacity(size*usize::from(r.h));
    for y in r.y..r.y+r.h{let i=usize::from(y)*stride+usize::from(r.x)*channels;out.extend_from_slice(&data[i..i+size]);}out
}
fn gif_delta(previous:&[u8],current:&[u8],width:u16,r:Rect,transparent:u8)->Vec<u8>{
    let mut out=crop(current,width,r,1);
    if previous.len()==current.len(){
        let old=crop(previous,width,r,1);
        for (a,b) in out.iter_mut().zip(old){if *a==b{*a=transparent;}}
    }out
}
fn delay(i:usize,fps:u32)->u16{let round=|n:usize|((n as u64*100+fps as u64/2)/fps as u64)as u16;round(i+1)-round(i)}
// Never buffer a file larger than the host write limit. The flag distinguishes a
// deliberate overflow from a codec error, and the caller retries a smaller edge.
struct Capped<'a>{bytes:Vec<u8>,overflow:&'a Cell<bool>}
impl Write for Capped<'_>{
    fn write(&mut self,b:&[u8])->io::Result<usize>{if b.len()>FILE_LIMIT-self.bytes.len(){self.overflow.set(true);return Err(io::Error::new(io::ErrorKind::Other,"animation exceeds SDK write limit"));}self.bytes.extend_from_slice(b);Ok(b.len())}
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
#[cfg(not(test))]
fn guard()->Result<bool,String>{cancel_check().map_err(|_|"Cancelled".to_owned())?;Ok(gif_budget_ok())}

#[cfg(test)]
fn guard() -> Result<bool, String> { Ok(true) }
pub(super) fn valid_priority(p:&str)->bool{matches!(p,"balanced"|"resolution"|"color"|"compact")}
// Table size includes the reserved transparent delta index. All opaque pixels
// use indices below that index. Preserve all playback frames at every attempt.
// Tolerance is in 8-bit RGB palette values, not raw PNG values. Compare
// against the displayed previous index, never against an unsaved candidate.
// Therefore accumulated error relative to the current quantized frame is bounded.
fn hold_nearby(previous:&[u8],current:&mut [u8],p:&[u8],tolerance:u8)->u64{
    if tolerance==0 || previous.len()!=current.len(){return 0;}
    let mut held=0u64;
    for (&old,new) in previous.iter().zip(current.iter_mut()){
        if old==*new{continue;}
        let a=usize::from(old)*3;let b=usize::from(*new)*3;
        if (0..3).all(|k|p[a+k].abs_diff(p[b+k])<=tolerance){*new=old;held+=1;}
    }held
}
fn attempt_plan(edge:u32,priority:&str,prefer_dither:bool,n:usize)->Vec<(u32,usize,bool,u8)>{
    let first=if priority=="compact"{edge.min(480)}else{edge};
    let mut edges=vec![first];for e in [1280,960,800,720,640,560,480,400,320,240,160,120,80]{if e<first{edges.push(e);}}
    let tables:&[usize]=match priority{"resolution"=>&[256,128,64,32],"balanced"=>&[256,128],"compact"=>&[64,32],_=>&[256]};
    let mut attempts=Vec::new();
    for e in edges{for &table in tables{
        if table==256 && prefer_dither && n<=24 && priority!="resolution" {attempts.push((e,table,true,0));}
        attempts.push((e,table,false,0));
        // Exact attempts remain first; try one bounded temporal approximation
        // per edge before dropping resolution. Color mode never uses it.
        if table==128 && priority=="balanced" {attempts.push((e,table,false,4));}
        if table==128 && priority=="resolution" {attempts.push((e,table,false,8));}
    }}attempts
}
#[derive(Debug)]
pub(super) struct Encoded{pub bytes:Vec<u8>,pub w:u16,pub h:u16,pub attempts:u32,pub dither:bool,pub delta_pixels:u64,pub mode:&'static str,pub palette_sample_frames:usize,pub palette_table_size:usize,pub tolerance:u8,pub held_pixels:u64}
pub(super) fn encode<'a, F, N>(n:usize,width:u32,height:u32,fps:u32,quality:&str,priority:&str,mut load:F,name:N)->Result<Option<Encoded>,String>
where F:FnMut(usize)->Result<Vec<u8>,String>, N:Fn(usize)->&'a str{
    let edge=quality_edge(quality).ok_or("Unknown animation quality")?;
    if !valid_priority(priority){return Err("Unknown GIF priority".into());}
    if n==0||!(1..=30).contains(&fps){return Err("Invalid animation inputs".into());}
    let prefer_dither=matches!(quality,"high"|"maximum");
    let sample_count=n.min(24);
    let mut hist=vec![Stat::default();BINS];
    let mut load_image = |i, limit| {
        decode(&load(i)?, width, height, limit).map_err(|error| format!("{}: {error}", name(i)))
    };
    // Evenly sample the complete loop for long sequences; all frames are encoded.
    for j in 0..sample_count{let i=j*n/sample_count;if !guard()?{return Ok(None);}let f=load_image(i,320)?;
        for c in f.rgb.chunks_exact(3){let b=&mut hist[bin(c)];b.n+=1;for k in 0..3{b.s[k]+=u64::from(c[k]);}}}
    let mut palettes=std::collections::BTreeMap::<usize,(Vec<u8>,Vec<[u8;4]>)>::new();
    let attempts=attempt_plan(edge.min(width.max(height)),priority,prefer_dither,n);
    for (attempt,(e,table,dither,tolerance)) in attempts.into_iter().enumerate(){
        if !guard()?{return Ok(None);}
        let (p,lut)=palettes.entry(table).or_insert_with(||{let p=palette(&hist,table);let lut=lookup(&p);(p,lut)});
        let transparent=(table-1) as u8;
        let (w,h)=dims(width,height,e);let overflow=Cell::new(false);let mut out=Capped{bytes:Vec::new(),overflow:&overflow};let mut delta_pixels=0u64;let mut held_pixels=0u64;
        let result=(||->Result<bool,String>{
                let mut enc=gif::Encoder::new(&mut out,w,h,p).map_err(|e|e.to_string())?;
                enc.set_repeat(gif::Repeat::Infinite).map_err(|e|e.to_string())?;
                let mut previous=Vec::new();
                for i in 0..n{if !guard()?{return Ok(false);}let f=load_image(i,e)?;
                    let mut current=indexed(&f,p,lut,dither);
                    held_pixels+=hold_nearby(&previous,&mut current,p,tolerance);
                    let rect=changed_rect(&previous,&current,w,h,1);
                    let buffer=gif_delta(&previous,&current,w,rect,transparent);
                    delta_pixels+=u64::from(rect.w)*u64::from(rect.h);
                    let frame=gif::Frame{left:rect.x,top:rect.y,width:rect.w,height:rect.h,delay:delay(i,fps),dispose:gif::DisposalMethod::Keep,transparent:if i==0{None}else{Some(transparent)},buffer:Cow::Owned(buffer),..Default::default()};
                    enc.write_frame(&frame).map_err(|e|e.to_string())?;previous=current;}
                enc.into_inner().map_err(|e|e.to_string())?;
            Ok(true)
        })();
        if overflow.get(){continue;}
        match result{Ok(true)=>return Ok(Some(Encoded{bytes:out.bytes,w,h,attempts:(attempt+1)as u32,dither,delta_pixels,mode:if tolerance==0{"gif_delta"}else{"gif_temporal_delta"},palette_sample_frames:sample_count,palette_table_size:table,tolerance,held_pixels})),Ok(false)=>return Ok(None),Err(e)=>return Err(e)}
    }
    Err("GIF exceeds SDK 1 MiB write limit; PNG sequence retained".into())
}
#[cfg(test)] mod tests{use super::*;
    #[test]
    fn encodes_all_48_pngs_at_24_fps() {
        let mut pngs = Vec::new();
        for index in 0..48 {
            let mut bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, 64, 64);
                encoder.set_color(png::ColorType::Rgb);
                let rgb = [index * 4, 255 - index * 4, 100].repeat(64 * 64);
                let mut writer = encoder.write_header().unwrap();
                writer.write_image_data(&rgb).unwrap();
            }
            pngs.push(bytes);
        }
        let encoded = encode(48, 64, 64, 24, "high", "balanced", |index| Ok(pngs[index].clone()), |_| "frame.png").unwrap().unwrap();
        assert!(encoded.bytes.len() <= FILE_LIMIT);
        let mut decoder = gif::DecodeOptions::new().read_info(Cursor::new(encoded.bytes)).unwrap();
        let mut count = 0;
        let mut duration = 0;
        while let Some(frame) = decoder.read_next_frame().unwrap() {
            count += 1;
            duration += frame.delay;
        }
        assert_eq!((count, duration), (48, 200));
    }

    #[test]
    fn reports_the_filename_of_invalid_png() {
        let result = encode(2, 64, 64, 24, "high", "balanced", |_| Ok(vec![1, 2]), |_| "frame_0000_recovered_1.png");
        let reason = result.unwrap_err();
        assert!(reason.starts_with("frame_0000_recovered_1.png: PNG header:"), "{reason}");
    }
    #[test]fn timing_and_sizes(){assert_eq!((0..24).map(|i|delay(i,12)as u32).sum::<u32>(),200);assert_eq!(dims(1280,720,960),(960,540));}
    #[test]fn adaptive_palette(){let mut h=vec![Stat::default();BINS];for c in [[10,20,30],[200,210,220]]{let b=&mut h[bin(&c)];b.n=1;b.s=c.map(u64::from);}let p=palette(&h,256);assert_eq!(p.len(),768);assert!(p.chunks_exact(3).any(|x|x==[10,20,30]));assert!(p.chunks_exact(3).any(|x|x==[200,210,220]));}
    #[test]fn exact_delta(){let a=vec![1;12];let mut b=a.clone();b[5]=7;b[6]=8;let r=changed_rect(&a,&b,4,3,1);assert_eq!(r,Rect{x:1,y:1,w:2,h:1});assert_eq!(gif_delta(&a,&b,4,r,255),vec![7,8]);assert_eq!(changed_rect(&a,&a,4,3,1),Rect{x:0,y:0,w:1,h:1});assert_eq!(gif_delta(&a,&a,4,Rect{x:0,y:0,w:1,h:1},255),vec![255]);}
    #[test]fn variable_tables_and_plan(){
        let mut h=vec![Stat::default();BINS];for c in [[10,20,30],[200,210,220]]{let b=&mut h[bin(&c)];b.n=1;b.s=c.map(u64::from);}
        for table in [32,64,128,256]{let p=palette(&h,table);assert_eq!(p.len(),table*3);let lut=lookup(&p);assert!(lut.iter().flatten().all(|&i|usize::from(i)<table-1));let r=Rect{x:0,y:0,w:1,h:1};assert_eq!(gif_delta(&[1],&[1],1,r,(table-1)as u8),vec![(table-1)as u8]);}
        assert_eq!(&attempt_plan(960,"resolution",true,48)[..5],&[(960,256,false,0),(960,128,false,0),(960,128,false,8),(960,64,false,0),(960,32,false,0)]);
        assert_eq!(attempt_plan(960,"compact",true,48)[0],(480,64,false,0));assert!(attempt_plan(960,"color",true,12).iter().all(|x|x.1==256 && x.3==0));
    }
    #[test]fn bounded_temporal_hold(){
        let p=[0,0,0,4,4,4,8,8,8,12,12,12,255,255,255];
        let mut previous=vec![0,0];
        for i in 1..4u8{let mut current=vec![i,4];hold_nearby(&previous,&mut current,&p,4);
            assert!((0..3).all(|k|p[usize::from(current[0])*3+k].abs_diff(p[usize::from(i)*3+k])<=4));
            assert_eq!(current[1],4);previous=current;}
        assert_eq!(previous[0],2);
    }
    #[test]fn writer_limit(){let flag=Cell::new(false);let mut w=Capped{bytes:vec![0;FILE_LIMIT-1],overflow:&flag};assert!(w.write_all(&[1]).is_ok());assert!(w.write_all(&[2]).is_err());assert!(flag.get());assert_eq!(w.bytes.len(),FILE_LIMIT);}
}
