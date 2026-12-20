//! A portable page renders the same vector artwork as SVG. The optional edit hints
//! include only drawing fields, never project history, bindings, URLs or interactions.
use micron_document::document::Layer;
use std::fmt::Write;
pub mod code;
pub mod motion;

pub fn page(svg: &str) -> Vec<u8> {
    let mut page = String::with_capacity(svg.len() + 512);
    page.push_str(r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; media-src data:; style-src 'unsafe-inline'"><title>Micron</title><style>body{margin:0}svg{display:block;max-width:100%;height:auto}</style></head><body data-micron="1">"#);
    page.push_str(svg);
    page.push_str("</body></html>");
    page.into_bytes()
}

// Serialize borrowed tuples to avoid copying paths and keep the allowlist identical
// on read and write. Bitmaps are read from the visible SVG image, never duplicated.
fn escape_data(data: &str) -> String {
    data.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace(char::from(39), "&#39;")
}
macro_rules! drawing_fields {
    ($( [$($field:ident),*] )+ ; $( [$($paint:ident),*] )+) => {
        pub fn begin(out:&mut String,id:usize,l:&Layer)->Result<(),String>{
            let data=serde_json::to_string(&(
                $(($(&l.$field,)*),)+ $(($(&l.style.$paint,)*),)+
            )).map_err(|e|e.to_string())?;
            let escaped=escape_data(&data);
            let _=write!(out,"<g data-index='{id}' data-drawing='{escaped}'");
            let style=&l.style;
            if style.typography!=Default::default(){
                let value=serde_json::to_string(&style.typography).map_err(|e|e.to_string())?;
                let _=write!(out," data-typography='{}'",escape_data(&value));
            }
            if !style.keys.is_empty() || style.motion_origin!=[50,50]{
                let motion=serde_json::to_string(&(style.motion_origin,&style.keys)).map_err(|e|e.to_string())?;
                let _=write!(out," data-motion='{motion}'");
            }
            if style.trim_start!=0 || style.trim_end!=100 {
                let _=write!(out," data-trim='[{},{}]'",style.trim_start,style.trim_end);
            }
            if style.gradient_space.is_some() || !style.stop_alpha.is_empty() {
                let gradient=serde_json::to_string(&(style.gradient_space,&style.stop_alpha)).map_err(|e|e.to_string())?;
                let _=write!(out," data-gradient='{gradient}'");
            }
            if style.explicit_contours || style.stroke_dash.is_some() || style.miter_angle.is_some() || style.endpoints.is_some() {
                let data=serde_json::to_string(&(style.explicit_contours,&style.stroke_dash,style.miter_angle,style.endpoints)).map_err(|e|e.to_string())?;
                let _=write!(out," data-path-style='{data}'");
            }
            if let Some(width)=style.stroke_milli {
                let _=write!(out," data-stroke-milli='{width}'");
            }
            if style.lock_ratio { out.push_str(" data-lock-ratio='true'"); }
            if style.text_baseline || style.include_strokes || style.first_on_top.is_some() || !style.regions.is_empty() {
                let extra=serde_json::to_string(&(style.text_baseline,style.include_strokes,style.first_on_top,&style.regions)).map_err(|e|e.to_string())?;
                let _=write!(out," data-geometry='{extra}'");
            }
            out.push('>');
            Ok(())
        }

        pub(crate) fn drawing(data:&str)->Option<Layer>{
            let mut l=Layer::new("",0);
            ($(($(l.$field,)*),)+ $(( $(l.style.$paint,)* ),)+)=serde_json::from_str(data).ok()?;
            if l.angle.unsigned_abs()>36000 || !(0..=100000).contains(&l.radius){return None}
            Some(l)
        }
    };
}
drawing_fields!(
    [name,kind,parent,component,x,y,w,h,angle,clip,flip_x,flip_y]
    [flow,gap]
    [opacity,radius,fill,filled,stroke,points,font_size,bold,content,shadow];
    [container,insets,padding,alignment,wrap,distribute,columns,tracks,rank,absolute,gap_y,sizing,span]
    [alpha,subpixels,corners,contours,curves,weight,stroke_color,stroke_position,stroke_alpha]
    [gradient,gradient_angle,end_color,stops,image_mode,crop_zoom,crop_position]
    [family,font_weight,text_align,line_height,tracking,runs,decoration,paragraph,max_lines]
    [effect,offset_x,offset_y,blur,spread,tint,strength]
    [effect_options,extra_effects,muted,paints,corner_smoothing,minimum,maximum]
    [cap,stroke_join,stroke_side,width_profile,width_reversed,width_samples,blend]);

pub mod import;
