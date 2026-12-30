import package::flora_boughs::leads;
import package::flora_continuation::taper;
// Growth paths keep their original stations. Render detail samples these
// stations, without moving the attachment used by a child or its leaf spray.
import package::flora_common::{skin_tag,tag,bone,ring_sides,curve_segments,p,axes,vertices,Point,UP,PI,RISING,FALLING,unit,emit,reserve,trunk_samples,rng,SHOOT_SPRIGS};
import package::flora_socket::{COLLAR,FOOT,fin_at,fin_column,sample_path,trunk_cols,trunk_row_at,trunk_rows,trunk_share,junction,collar,roots,reserve_roots,quad};
import package::flora_saw::{CUT_END,Grid,close_cut,column_end,read_rings,sawn_point};
import package::flora_trim::{SAWN,is_gone,wood_end};
import package::texture_bark::relief;
import package::flora_form::curve;
import package::flora_tree_ferns::bole;
import package::flora_scaffold::bole_radius;
import package::flora_paint_common::noise;

fn safe(v:vec3f,fallback:vec3f)->vec3f {
    return select(fallback,unit(v),dot(v,v)>1e-12);
}
struct Ring {
    center:vec3f, axis:vec3f, other:vec3f, dir:vec3f,
    t:f32, radius:f32, flare:f32, distance:f32,
}

// Height of one repeat of the bark along an axis, in metres.
fn bark_tile(id:u32) -> f32 {
    let around=2.0*PI*axes[id].radius;
    let height=min(1.14*p.bark_scale,max(around*1.6,0.15));
    if p.ringed!=0u {return 2.8*p.bark_scale;}
    return height*select(1.0,p.s.bark_tile,axes[id].level==0u);
}

fn fluting(a:f32,t:f32,phase:f32) -> f32 {
    return 0.029*sin(13.0*a+5.0*t+phase)+0.019*sin(9.0*a-6.0*t+phase);
}

fn profile(a:f32,t:f32) -> f32 {
    return 1.0+0.056*sin(5.0*a+3.0*t)+0.035*cos(3.0*a-2.0*t);
}

fn sample_ring(id:u32,r:Ring,f:f32)->Point {
    let level=axes[id].level;
    let stem=level==0u;
    let phase=axes[id].phase;
    let t=r.t;
    let landing=axes[id].landing;
    let planks=stem && p.s.plank>0.0 && t<FOOT;
    var a=f*2.0*PI;
    if planks {a=fin_column(a,t);}
    let n=r.axis*cos(a)+r.other*sin(a);
    var ripple=0.0;
    if stem {
        ripple=0.012*sin(23.0*a+2.0*sin(9.0*t+phase)+sin(41.0*t))
            +0.007*sin(29.0*a+t*25.0+phase)+0.003*cos(a*44.0+12.0*t);
    }
    var k=select(1.0,0.31,p.bands!=0u && stem)*(ripple+fluting(a,t,phase))+profile(a,t)
        +r.flare*(1.0+p.s.lobes*cos(9.0*a+2.0*t));
    if landing==RISING {
        // A root parts into a few uneven ridges where it enters the soil.
        k+=(0.24*cos(3.0*a+phase)+0.15*cos(5.0*a-2.0*phase))*exp(-9.0*t);
    }
    if stem {
        let w=p.s;
        if w.olive+w.cork+w.bristle+w.andean+w.argan>0u {
            k+=0.16*sin(6.0*a+12.0*t)+0.083*cos(4.0*a-7.0*t);
        }
        if planks {
            // A low `plank` gives rounded flutes instead of thin fins.
            let fin=fin_at(a,t,phase);
            let ridge=w.plank*fin.y*pow(fin.x,3.0+8.0*w.plank);
            let height=select(1.6+2.25*p.flare,2.6,w.fig!=0u);
            k+=ridge*height*pow(1.0-t/FOOT,2.6);
        }
        if w.tingle!=0u {
            let ridge=pow(0.5+0.5*cos(6.0*a+0.48*sin(10.0*t)),3.0);
            k+=p.flare*(0.53+ridge)*pow(max(0.0,1.0-t*3.5),2.0);
        }
        if w.yew+w.coast+w.cypress>0u {
            k+=select(0.064,0.149,w.yew!=0u)*sin(8.0*a+1.57*t+0.31*sin(13.0*t))*(1.0-0.6*t);
        }
    }
    let circumference=2.0*PI*axes[id].radius*select(1.0,p.s.bole_girth,stem);
    let loops=max(1.0,floor(circumference/(0.91*p.bark_scale)+0.5));
    let tile=bark_tile(id);
    var uv=vec2f(f*loops,r.distance/tile)+phase;
    // The scars of a ringed stem would crowd on the thin roots that it stands on.
    if landing==FALLING && p.ringed!=0u {uv.y=0.03+r.distance/(15.0*tile);}
    // A crownshaft shows long fibres and no leaf scars.
    if on_shaft(level,t) {uv.y=floor(uv.y)+0.5+0.1*t;}
    var stain=0.0;
    var displacement=0.0;
    if stem {
        let drift=noise(vec2f(f,t),5u,11u)-0.5;
        let warp=select(p.s.bark_drift,0.18,p.s.continuation!=0u);
        uv.x+=warp*(0.12*drift+0.14*sin(9.0*t+phase));
        // Smooth gum bark turns a little with height, so that its patches do not stack up.
        if p.s.mottled!=0u {uv.x+=0.27*r.distance/tile+0.11*sin(23.0*t+2.0*phase);}
        // On a slender stem the same drift is a large part of the girth, and would fold the
        // grain into chevrons.
        let wander=select(0.78*min(1.0,1.35*axes[id].radius/tile),0.055,p.s.girdled!=0u);
        uv.y+=warp*wander*(0.16*drift+0.073*cos(3.0*a+4.0*t));
        stain=noise(vec2f(f,t),8u,6u)-0.5;
        displacement=min(0.019*p.bark_scale,r.radius*0.065)*relief(uv);
    }
    let upper=select(smoothstep(p.bark_transition-0.052,p.bark_transition+0.074,r.center.y/p.height+0.062*stain),0.0,p.bark_transition>=1.0);
    let age=max(upper,min(1.0,(f32(level)+t)*0.44)*p.twig_smooth);
    // Trace the lightning scar down the bole, including both sides of the UV seam.
    var split=0.0;
    if stem && p.s.habit==3u {
        let scar=a+1.27+0.28*sin(t*13.0)+0.13*sin(t*59.0);
        split=max(0.0,1.0-abs(atan2(sin(scar),cos(scar)))/0.24);
    }
    var pos=r.center+n*((k-0.42*split)*r.radius+displacement*(1.0-age));
    if stem && t<FOOT {
        // The foot of a leaning stem stays level, and its buttresses run along the ground.
        pos.y-=n.y*r.radius*(max(0.0,k-1.0)+min(k,1.0)*(1.0-smoothstep(0.0,0.12,t)));
    }
    if p.s.habit!=9u {
        pos.y=select(max(0.0,pos.y),0.0,stem && t==0.0 && p.grounded!=0u);
    }
    // Bottle trunks grow in dry, sunny places and stay clean.
    let moss=p.weathering*select(1.0,0.25,p.s.bottle!=0u)*max(0.0,1.0-pos.y/(p.height*0.21))*(0.6+0.4*sin(4.0*a+phase+t*15.0));
    let ao=(0.6+0.4*min(t*7.0,1.0))*(0.68+0.32*min(1.0,pos.y/(0.06*p.height)));
    var colour=(1.0+vec3f(-0.52,0.09,-0.45)*moss)*ao*(1.0+stain*0.49)*(1.0+(p.young-1.0)*age*select(0.38,1.0,upper>0.001));
    if p.s.babul!=0u && level==3u && axes[id].segments==2u {colour=vec3f(8.6,9.1,9.0)*(0.56+0.44*t);}
    if split>0.04 {colour=vec3f(1.64,1.24,0.56)*select(1.0,0.096,split>0.76);}
    if p.s.habit==2u {colour*=0.59+0.31*cos(a*8.0+t*7.0)+0.18*sin(t*93.0);}
    if stem && p.s.royal!=0u && t>0.86 {colour*=vec3f(0.37,0.73,0.23);}
    if landing==FALLING {
        // Stilt roots are browner than the ringed stem that they carry.
        if p.ringed!=0u {colour*=vec3f(0.72,0.56,0.45);}
        if p.s.stilt!=0u {colour*=vec3f(0.5,0.42,0.38);}
    }
    colour*=mix(axes[id].tint_foot,axes[id].tint_tip,t);
    if on_shaft(level,t) {
        // The overlapping sheaths show as faint slanting seams.
        let u=(t-p.s.shaft.start)/(1.0-p.s.shaft.start);
        let seam=1.0-0.13*pow(max(0.0,sin(3.0*a+7.0*u)),9.0);
        colour=vec3f(p.s.shaft.red,p.s.shaft.green,p.s.shaft.blue)*(max(colour.g,0.55)*seam);
    }
    let slope=0.12*sin(5.0*a+3.0*t)+0.1*cos(13.0*a+5.0*t+phase)+r.flare*0.39*sin(9.0*a+2.0*t);
    let normal=unit(n+r.axis*(-slope*sin(a))+r.other*(slope*cos(a))+r.dir*select(0.05,0.065+r.flare*0.38,stem));
    return Point(pos,normal,colour,uv,1u);
}

// Whether height `t` along an axis of that level is on a palm's crownshaft.
fn on_shaft(level:u32,t:f32)->bool {
    return level==0u && p.s.shaft.start>0.0 && t>p.s.shaft.start;
}

// Radius of a palm trunk that ends in a crownshaft. The shaft bulges just above the last leaf
// scar, and narrows to the foot of the fronds.
fn shaft_radius(t:f32)->f32 {
    let trunk=0.86+0.3*pow(1.0-t,9.0);
    if !on_shaft(0u,t) {return trunk;}
    let u=(t-p.s.shaft.start)/(1.0-p.s.shaft.start);
    let body=p.s.shaft.swell+(p.s.shaft.top-p.s.shaft.swell)*pow(u,1.5);
    return mix(trunk,body,smoothstep(0.0,0.2,u));
}

// Independent trunk profiles from grow.js. Non-circular fluting and
// the displacement texture are evaluated on top of this radius.
fn stem_radius(t:f32,end:f32)->f32 {
    let w=p.s;
    let u=1.0-t;
    var r=0.027+0.973*pow(u,select(0.76,0.89,w.oak!=0u));
    if w.palm!=0u {r=0.93-0.29*t+0.13*cos(t*8.0)+0.038*sin(t*80.0);}
    if w.arms!=0u {r=bole_radius(t);}
    r=mix(r,1.0,end);
    if w.date!=0u {r=1.07-0.23*t+0.35*pow(t,10.0)+0.172*pow(u,9.0);}
    if w.desert_date!=0u {r=0.924-0.13*t+0.147*pow(t,8.0)+0.18*pow(u,8.0);}
    if w.tree_fern!=0u {r=0.91+0.36*pow(u,5.0)+select(0.57,0.34,w.silver_fern!=0u)*pow(t,8.0);}
    if w.fern.grows!=0u {r=bole(t);}
    if w.shaft.start>0.0 {r=shaft_radius(t);}
    if w.fan!=0u && w.windmill==0u {r=1.04-0.28*t+0.149*pow(t,7.0)+0.18*pow(u,8.0);}
    if w.traveller!=0u {r=0.98-0.16*t+0.35*pow(t,5.0);}
    if w.coconut!=0u {r=0.87-0.22*t+0.36*pow(u,8.0)+0.178*pow(t,9.0);}
    if w.wine!=0u {r=1.17-0.21*t-0.37*pow(t,5.0);}
    if w.wax!=0u {r=1.0-0.34*t+0.14*pow(u,9.0)+0.12*pow(t,12.0);}
    if w.bristle!=0u {r=1.0-0.79*t-0.18*pow(t,5.0);}
    if w.kauri!=0u {r=(1.28-0.17*t)*(1.0-pow(t,9.0));}
    if w.royal!=0u {r=0.83+0.24*sin(1.23*PI*t)+0.21*pow(u,8.0)-0.168*smoothstep(0.74,0.84,t);}
    if w.quiver!=0u {r=1.18-0.62*t+0.23*pow(u,5.0);}
    if w.joshua!=0u {r=1.02-0.58*t+0.18*pow(u,5.0);}
    if w.yew!=0u {r=1.11-0.95*pow(t,0.81);}
    if w.bottle!=0u {r=curve(w.bole,t)*(1.0-0.98*pow(t,16.0));}
    if w.grandidier!=0u {r=(1.58-0.34*t)*(1.0-0.97*pow(t,18.0));}
    if w.windmill!=0u {r=0.76+0.29*t+0.04*cos(76.0*t);}
    if w.boab!=0u {r=(1.24+0.61*sin(PI*t*1.34))*(1.0-0.98*pow(t,8.0));}
    if w.baobab!=0u {r=(1.75-0.76*t+0.13*sin(PI*t*1.9))*(1.0-0.98*pow(t,10.0));}
    if w.floss!=0u {r=(1.0+0.54*sin(PI*min(1.0,t*1.8)))*(1.0-pow(t,1.56));}
    if w.dragon!=0u {r=(1.0-0.39*t)*(1.0-0.97*pow(t,12.0));}
    if w.giant!=0u {r=1.0-0.97*pow(t,1.9);}
    if w.redwood!=0u {r=1.0-0.97*pow(t,1.35);}
    r*=1.0+w.girth*exp(-pow(t/w.girth_reach,1.6));
    if w.stilt!=0u {
        // The stem fades out inside its cone of roots.
        r*=0.3+0.7*smoothstep(0.01,0.16,t);
        if w.iriartea!=0u {
            let q=(t-0.56)/0.17;
            r*=1.0+0.42*exp(-q*q);
        }
    }
    return r;
}

// Advance the radial basis through every station, even when the output
// grid drops a ring. The bark seam then stays fixed as detail changes.
fn transport(id:u32,row:u32,rows:u32,previous:Ring) -> Ring {
    let level=axes[id].level;
    let stem=level==0u;
    let tip=select(clamp(p.tip_radius,0.01,0.5),0.027,stem);
    let gum=select(select(1.45,1.28,level==2u),1.12,level==1u);
    let exponent=select(0.86,gum,p.s.gum_crown!=0u);
    let reach=axes[id].reach;
    let t=f32(row)/f32(rows)*reach;
    let center=sample_path(id,t);
    let before=sample_path(id,f32(max(row,1u)-1u)/f32(rows)*reach);
    let after=sample_path(id,f32(min(rows,row+1u))/f32(rows)*reach);
    let dir=safe(after-before,UP);
    var axis=select(previous.axis,vec3f(1,0,0),row==0u);
    if abs(dot(axis,dir))>0.98 {axis=UP;}
    axis=safe(axis-dir*dot(axis,dir),vec3f(1,0,0));
    let other=safe(cross(dir,axis),vec3f(0,0,1));
    // A leader is as thick as the end of its parent and has no collar.
    let swelling=select(1.0,1.0+0.28*exp(-15.0*t),(level==1u || level==2u) && !leads(id));
    var scale=mix(swelling*(tip+(1.0-tip)*pow(1.0-t,exponent)),1.0,axes[id].end);
    if stem {scale=stem_radius(t,axes[id].end);}
    if p.s.continuation!=0u && (id==0u || id>=10u) {
        scale=max(0.005,taper(level,t));
    }
    // A root spreads into the soil where it lands.
    if axes[id].landing==RISING {scale*=1.0+0.3*exp(-15.0*t);}
    let radius=axes[id].radius*scale;
    let flare=p.flare*select(1.0,0.6,p.s.palm!=0u);
    return Ring(center,axis,other,dir,t,radius,select(0.0,flare*exp(-select(20.0,11.0,p.s.bald!=0u)*t),stem),
        previous.distance+distance(before,center));
}

fn prepare_trunk(lane:u32) {
    let rows=trunk_rows();
    let cols=trunk_cols();
    var ring:Ring;
    for(var row=0u;row<=rows;row++){
        ring=transport(0u,row,rows,ring);
        for(var col=lane;col<=cols;col+=32u){
            trunk_samples[row*(cols+1u)+col]=sample_ring(0u,ring,f32(col)/f32(cols));
        }
    }
    storageBarrier();
    shade_foot(lane,rows,cols);
    if lane==0u && p.s.plank>0.0 {chart_foot(rows,cols);}
}

// Takes the normals of the flutes and fins at the foot of the trunk from their actual faces,
// and fades back into the round bole above.
fn shade_foot(lane:u32,rows:u32,cols:u32) {
    let foot=trunk_row_at(0.31);
    let last=min(rows-1u,foot);
    if last<4u || cols<8u {return;}
    // Smooth bark is stretched tight. Read it over a wider span to lose the ripples.
    let soft=p.s.tight!=0u && p.s.plank==0.0;
    let span=select(1u,max(1u,u32(floor(f32(cols)/26.0+0.5))),soft);
    let stride=cols+1u;
    for(var row=0u;row<=last;row++){
        let weight=select(1.0,0.7,soft)*(1.0-smoothstep(0.55,1.0,f32(row)/f32(foot)));
        for(var col=lane;col<=cols;col+=32u){
            let id=row*stride+col;
            let around=trunk_samples[row*stride+(col+span)%cols].p-trunk_samples[row*stride+(col+cols-span)%cols].p;
            let along=trunk_samples[(row+1u)*stride+col%cols].p-trunk_samples[(max(row,1u)-1u)*stride+col%cols].p;
            var n=cross(along,around);
            if dot(n,n)<1e-18 {continue;}
            n=unit(n);
            let old=trunk_samples[id].n;
            if dot(n,old)<0.0 {n=-n;}
            trunk_samples[id].n=unit(mix(old,n,weight));
        }
    }
}

// Length of a trunk edge that runs around the stem.
fn edge_width(row:u32,col:u32,cols:u32) -> f32 {
    let i=row*(cols+1u)+col;
    return distance(trunk_samples[i].p,trunk_samples[i+1u].p);
}

// The outline of a row of the trunk, compared with that of a round stem.
fn outline(row:u32,cols:u32) -> f32 {
    var sum=0.0;
    for(var col=0u;col<cols;col++){sum+=edge_width(row,col,cols);}
    return sum/(2.0*PI*axes[0].radius);
}

// Planks have up to seven times the outline of the stem above them, which would smear the
// bark sideways. This gives the foot bark coordinates of its own, measured on the surface.
// They are stored after the last row of the trunk, and the first of them holds the number of
// rows that use them.
fn chart_foot(rows:u32,cols:u32) {
    let stride=cols+1u;
    let first=(rows+1u)*stride;
    trunk_samples[first].material=0u;
    let foot=trunk_row_at(0.31);
    let last=min(rows-1u,foot);
    if last<4u || cols<8u || outline(1u,cols)<2.3 {return;}

    // Change over where the trunk's own bark is stretched to between 1.5 and 2.4 times its
    // size.
    var top=1u;
    while top<last && outline(top,cols)>1.55 {top++;}
    var end=0u;
    while end<top && outline(end,cols)>2.35 {end++;}
    end=min(end,max(top,2u)-2u);
    if end<1u {return;}
    let seam=min(top,end+(top-end)/2u);

    // A column keeps one position around the stem, so the fibres run down each fin.
    var total=0.0;
    for(var col=0u;col<cols;col++){
        var width=0.0;
        for(var row=0u;row<=end;row++){width+=edge_width(row,col,cols)/f32(end+1u);}
        trunk_samples[first+col+1u].uv.x=width;
        total+=width;
    }
    let loops=max(1.0,floor(total/(0.91*p.bark_scale)+0.5));
    let tile=bark_tile(0u);
    var u=trunk_samples[0].uv.x;
    for(var col=0u;col<=cols;col++){
        if col>0u {u+=trunk_samples[first+col].uv.x/total*loops;}
        var v=trunk_samples[seam*stride+col].uv.y;
        for(var row=seam+1u;row>0u;row--){
            let id=(row-1u)*stride+col;
            if row<=seam {v-=distance(trunk_samples[id+stride].p,trunk_samples[id].p)/tile;}
            // The widths of the first row are still needed for the next columns.
            if row>1u {trunk_samples[first+id].uv=vec2f(u,v);}
            else {trunk_samples[first+id].uv.y=v;trunk_samples[first+id].p.x=u;}
        }
    }
    for(var col=0u;col<=cols;col++){
        trunk_samples[first+col].uv.x=trunk_samples[first+col].p.x;
    }
    trunk_samples[first].material=seam;
}

// The last row of the trunk that uses the coordinates from `chart_foot`, or 0 for none.
fn foot_seam() -> u32 {
    if p.s.plank==0.0 {return 0u;}
    return trunk_samples[(trunk_rows()+1u)*(trunk_cols()+1u)].material;
}

fn grid_point(id:u32,ring:Ring,row:u32,col:u32,cols:u32) -> Point {
    if id==0u {return trunk_samples[row*(cols+1u)+col];}
    return sample_ring(id,ring,f32(col)/f32(cols));
}

fn station(i:u32,total:u32,steps:u32) -> u32 {
    return (2u*i*total+steps)/(2u*steps);
}

var<workgroup> strip_start:u32;

// Values of `Wood::peel_kind`, which `peels` in `flora/woody.rs` picks.
const PAPER=1u;
const SHAG=2u;
const FIBRE=3u;
const RIBBON=4u;
const HICKORY=5u;
const TATTERS=6u;

// A point on a row of the trunk, at a share of the way from column `side` to the one `cols`
// further on.
fn strip_edge(row:u32,side:u32,cols:u32,stride:u32,share:f32) -> vec3f {
    let i=row*stride+side;
    return mix(trunk_samples[i].p,trunk_samples[i+cols].p,share);
}

// Peel strips begin on cached trunk edges. Keep them in the trunk joint
// so adding a strip never renumbers limbs or shifts their growth streams.
fn peel(lane:u32,segments:u32,sides:u32){
    if p.s.peels==0u || segments<10u {return;}
    let kind=p.s.peel_kind;
    let paper=kind==PAPER;
    let shag=kind==SHAG;
    let fibre=kind==FIBRE;
    let hickory=kind==HICKORY;
    let tatters=kind==TATTERS;
    let gum=p.s.eucalypt!=0u && (fibre || kind==RIBBON);
    let sheet=paper || tatters;
    let cols=select(select(3u,1u,fibre),4u,sheet);
    let rows=select(select(7u,5u,hickory),9u,sheet);
    if cols>=sides || p.factor<0.03 {return;}
    // At lower detail a strip only keeps some of its rows and columns.
    let step=sqrt(p.factor);
    let h=max(1u,u32(floor(f32(rows)*step+0.5)));
    let w=min(cols,max(3u,u32(floor(f32(cols)*step+0.5))));
    let stride=sides+1u;
    let draws=select(5u,6u,sheet || gum);
    for(var i=lane;i<p.s.peels;i+=32u){
        var state=p.seed+80731u+0x6d2b79f5u*i*draws;
        let pick=rng(&state);
        var t=select(0.12,0.03,hickory)+0.6*pick;
        if p.bark_transition<1.0 {
            t=p.bark_transition*select(0.5+0.54*pick,0.66+0.56*pick,gum);
        }
        let row=clamp(u32(floor(t/axes[0].reach*f32(segments)+0.5)),2u,segments-1u);
        // Strips hang from the bark below a cut.
        if axes[0].saw.state==SAWN && row+1u>axes[0].saw.base {continue;}
        let side=u32(rng(&state)*f32(sides-cols));
        let anchor=row*stride+side;
        let start=trunk_samples[anchor];

        // How tightly a strip curls, how long it is and how much of its width it keeps.
        var roll=0.47;
        var size=3.75;
        var share=0.66;
        if shag {roll=1.35;size=1.9;}
        if hickory {roll=0.8;size=0.95;}
        if fibre {size=select(1.5,0.8,gum);share=select(0.19,0.6,gum);}
        if paper {roll=0.9+1.9*rng(&state);size=0.62;share=0.89;}
        if tatters {
            let curl=rng(&state);
            roll=0.35+2.4*curl*curl;
            size=1.5;
        }
        let len=min(min(p.height*0.21,p.radius*(0.6+rng(&state))*size),p.height*t*0.86);
        let axis=unit(trunk_samples[anchor+stride].p-trunk_samples[anchor-stride].p);
        let part=rng(&state);
        let fraction=select(share*(0.69+0.3*part),0.2+0.45*part,tatters);
        var twist=0.0;
        if gum {twist=2.0*rng(&state)-1.0;}
        var colour=vec3f(1.16,0.95,0.73);
        if gum {colour=select(vec3f(1.08,0.96,0.82),vec3f(1.12,1.04,0.95),fibre);}
        colour*=select(0.72,0.8,hickory)+0.55*rng(&state);
        // Loose fibre stays matted against the bole.
        let lift=p.s.peel_lift*len*select(1.0,select(0.16,0.3,gum),fibre);
        let drop=len/distance(trunk_samples[anchor+stride].p,start.p);
        let first=reserve(h*w*6u);
        tag(2u,0u,1u,smoothstep(0.0,0.16,trunk_share(f32(row))));
        for(var k=0u;k<w;k++){
            var before:array<Point,2>;
            for(var y=0u;y<=h;y++){
                let j=station(y,rows,h);
                let q=f32(j)/f32(rows);
                var strip:array<Point,2>;
                for(var edge=0u;edge<2u;edge++){
                    let place=station(k+edge,cols,w);
                    let column=f32(place);
                    let to=trunk_samples[anchor+place];
                    let z=q*(0.93+0.07*sin(column*5.3+f32(i)));
                    let a=z*roll;
                    let width=fraction*(1.0-z*(0.23+0.1*sin(f32(j)*4.0+f32(i))));
                    let normal=unit(mix(start.n,to.n,width));
                    let uv=vec2f(mix(start.uv.x,to.uv.x,width),start.uv.y-len*z/p.bark_scale);
                    let across=column/f32(cols);
                    if gum {
                        // Gum ribbons hang from the upper edge of the old bark and follow the
                        // bole down, bowing out and curling.
                        let level=max(0.2,f32(row)-drop*z);
                        let low=u32(level);
                        let at=width*across;
                        let round=strip_edge(row,side,cols,stride,at)-strip_edge(row-1u,side,cols,stride,at);
                        let sideways=unit(cross(round,normal));
                        let bow=0.055*sin(PI*pow(z,0.8))+0.045*z+0.02*twist*z*(across-0.5);
                        let hang=mix(strip_edge(low,side,cols,stride,at),strip_edge(low+1u,side,cols,stride,at),level-f32(low))
                            +normal*(lift*bow+0.002*z)+sideways*(len*0.045*twist*sin(3.3*z)*z);
                        strip[edge]=Point(hang,normal,colour,uv,1u);
                        continue;
                    }
                    let offset=(1.0-cos(a))/roll*select(1.0,0.45,shag)+0.09*z+0.042*z*sin(PI*across);
                    var loc=mix(start.p,to.p,width)-axis*len*sin(a)/roll+normal*lift*offset;
                    if tatters {
                        // Thin sheets flutter, twist and tear to a ragged end.
                        let n=f32(i);
                        loc+=cross(axis,normal)*(len*z*(0.1*sin(5.0*z+n)+0.16*sin(2.3*n)*z));
                        loc+=normal*(len*z*(0.09*sin(7.0*z+1.7*n)+0.1*sin(1.9*n+4.0*z)*(across-0.5)));
                        if j==rows {loc+=axis*(len*0.03*sin(2.6*column+n));}
                    }
                    if p.s.habit!=9u {loc.y=max(0.001,loc.y);}
                    strip[edge]=Point(loc,unit(normal*cos(a)+axis*sin(a)),colour,uv,1u);
                }
                if y!=0u {
                    quad(first+6u*((y-1u)*w+k),0u,before[0],strip[0],strip[1],before[1]);
                }
                before=strip;
            }
        }
    }
}

fn wood(id:u32,lane:u32){
    let level=axes[id].level;
    let stem=level==0u;
    let distant=p.factor<0.03;
    let segments=axes[id].segments;
    // Skip the shoot's wood when the sprig already includes the twig.
    // Palms stand on a mat of fine roots, and mangroves and swamp cypresses on roots of their
    // own, so the usual ones only shape their growth.
    let spur=id>=1u && id<=9u && p.s.palm+p.s.mangrove+p.s.bald>0u && p.s.habit!=9u;
    let visible=segments>0u && !spur && !(distant && level>=3u) && !(p.sprigs==SHOOT_SPRIGS && level==3u) && !is_gone(id);
    let root=p.grounded!=0u && id>=1u && id<=9u;
    let sawn=axes[id].saw.state==SAWN;
    let cols=limb_cols(id);
    let rows=limb_rows(id);
    let joint=junction(id,rows);
    let extra=select(0u,COLLAR,joint.k!=0u);
    // A cut limb ends sooner.
    let last=select(rows+extra,axes[id].saw.top,sawn);
    let step=sqrt(p.factor);
    let min_h=select(select(1u,select(3u,2u,distant),level==1u),select(9u,5u,distant),stem);
    let min_w=select(select(3u,5u,!distant && level==1u),select(8u,5u,distant),stem);
    let h=min(last,max(min_h,u32(floor(f32(last)*step+0.5))));
    let w=min(cols,max(min_w,u32(floor(f32(cols)*step+0.5))));
    let cap=!stem && p.cap_tips!=0u && !sawn;
    let grid=Grid(id,rows,cols,extra,joint);
    let tile=bark_tile(id);
    // Reserve once per axis. This keeps the original grid order within each
    // stable instance, independent of lane scheduling and workgroup order.
    if lane==0u && visible {
        if root {
            strip_start=reserve_roots(id);
        } else {
            strip_start=reserve(6u*h*w+select(select(0u,3u*(w-2u),cap),3u*w,sawn));
        }
        if sawn {read_rings(grid);}
    }
    workgroupBarrier();
    if !visible {return;}
    if id==0u {peel(lane,rows,cols);}
    let start=strip_start;
    if root {
        roots(id,lane,start);
        return;
    }
    let ordinal=axes[id].ordinal;
    var kind=select(select(6u,5u,level==2u),4u,level==1u);
    let pinned=id>0u && id<10u+p.s.roots;
    if pinned {kind=1u;}
    if stem {kind=2u;}
    if !pinned && p.bush!=0u && level<=1u {kind=3u;}
    if lane==0u {
        var rest=0.0;
        for(var i=1u;i<=segments;i++){
            rest+=distance(axes[id].points[i-1u].xyz,axes[id].points[i].xyz);
        }
        // A stilt that was cut free of the stem stands on its own.
        let turned=sawn && axes[id].saw.turned!=0u;
        let alone=stem || pinned || turned;
        let parent=axes[id].parent;
        let foot=select(0u,segments,turned);
        bone(id+1u,select(parent+1u,0u,alone),kind,axes[id].points[foot].xyz,
             axes[id].points[select(1u,segments-1u,turned)].xyz,select(axes[parent].points[0].xyz,vec3f(0),alone),
             rest*wood_end(id),min(1.0,axes[id].t/wood_end(parent)));
    }
    let seam=foot_seam();
    for(var x=lane;x<w;x+=32u){
        let left=station(x,cols,w);
        let right=station(x+1u,cols,w);
        let cap_tri=cap && x>0u && x+1u<w;
        var a:Point;
        var b:Point;
        var ring:Ring;
        var row=0u;
        // Where these two columns meet the cut.
        var ends=vec2f(0);
        if sawn {ends=vec2f(column_end(grid,left).x,column_end(grid,right).x);}
        for(var y=0u;y<=h;y++){
            let index=station(y,last,h);
            var c:Point;
            var d:Point;
            if sawn {
                c=sawn_point(grid,index,right,ends.y,false);
                d=sawn_point(grid,index,left,ends.x,false);
            } else {
                let source=max(index,extra+joint.k)-extra;
                if id!=0u {
                    while row<=source {
                        ring=transport(id,row,rows,ring);
                        row++;
                    }
                }
                c=grid_point(id,ring,source,right,cols);
                d=grid_point(id,ring,source,left,cols);
                if index<extra+joint.k {
                    let t=f32(index)/f32(extra+joint.k);
                    c=collar(joint,c,ring.center,tile,t);
                    d=collar(joint,d,ring.center,tile,t);
                }
            }
            if y>0u {
                let first=start+6u*((y-1u)*w+x);
                let flare=stem && p.bush==0u && y==1u && p.flare>0.0;
                tag(select(kind,15u,flare),id,id+1u,1.0);
                var corners=array<Point,4>(a,b,c,d);
                if sawn {
                    if id==0u && index<=seam {
                        let low=station(y-1u,last,h);
                        corners[0].uv=sawn_point(grid,low,left,ends.x,true).uv;
                        corners[1].uv=sawn_point(grid,low,right,ends.y,true).uv;
                        corners[2].uv=sawn_point(grid,index,right,ends.y,true).uv;
                        corners[3].uv=sawn_point(grid,index,left,ends.x,true).uv;
                    }
                } else if stem && index<=seam {
                    let above=(rows+1u+index)*(cols+1u);
                    let below=(rows+1u+station(y-1u,rows+extra,h))*(cols+1u);
                    corners[0].uv=trunk_samples[below+left].uv;
                    corners[1].uv=trunk_samples[below+right].uv;
                    corners[2].uv=trunk_samples[above+right].uv;
                    corners[3].uv=trunk_samples[above+left].uv;
                }
                quad(first,ordinal,corners[0],corners[1],corners[2],corners[3]);
                // Both copies of a shared ring must use identical weights.
                for(var j=0u;j<6u;j++){
                    let row_id=select(y-1u,y,j==2u || j>=4u);
                    // Keep roots fixed in the ground as the tree sways.
                    let bend=select(smoothstep(0.0,select(0.35,0.16,stem),f32(row_id)/f32(h)*wood_end(id)),0.0,pinned);
                    tag(select(kind,15u,flare),id,id+1u,bend);
                    if first+j<arrayLength(&vertices){
                        vertices[first+j].padding=skin_tag;
                    }
                }
            }
            if y==h && cap_tri {
                let pts=array<Point,3>(sample_ring(id,ring,0.0),d,c);
                for(var j=0u;j<3u;j++){
                    var pt=pts[j];
                    pt.n=ring.dir;
                    pt.uv=vec2f(dot(pt.p-ring.center,ring.axis),dot(pt.p-ring.center,ring.other))/tile+axes[id].phase;
                    let dst=start+6u*h*w+3u*(x-1u)+j;
                    emit(dst,1u,ordinal,pt);
                    // Heartwood is tinted after the canopy pass.
                    if dst<arrayLength(&vertices) {vertices[dst].padding.x=0xffffffffu;}
                }
            }
            if y==h && sawn {
                // The end shows its wood, with the ring of the bark for its edge.
                let bend=select(smoothstep(0.0,select(0.35,0.16,stem),wood_end(id)),0.0,pinned);
                tag(CUT_END,id,id+1u,bend);
                close_cut(id,start+6u*h*w+3u*x,ordinal,d,c);
            }
            a=d;
            b=c;
        }
    }
}

// How many rings and sides limb `id` is drawn with at full detail. The rings of its collar are
// not counted.
fn limb_rows(id:u32) -> u32 {
    return select(curve_segments(axes[id].segments),trunk_rows(),id==0u);
}
fn limb_cols(id:u32) -> u32 {
    return select(ring_sides(axes[id].sides),trunk_cols(),id==0u);
}

// Use the actual mean of the original columns. With only three sides
// the asymmetric fluting can displace that mean from the growth path.
fn ring_mean(r:Ring, cols:u32, phase:f32) -> vec3f {
    var sum=vec3f(0);
    for(var col=0u;col<cols;col++){
        let a=2.0*PI*f32(col)/f32(cols);
        let k=fluting(a,r.t,phase)+profile(a,r.t);
        var pos=r.center+(r.axis*cos(a)+r.other*sin(a))*(k*r.radius);
        pos.y=max(0.0,pos.y);
        sum+=pos;
    }
    return sum/f32(cols);
}

// When a distant mesh omits the entire shoot, move the spray to its fork.
fn shoot_anchor(shoot:u32,t:f32) -> vec3f {
    let omitted=p.factor<0.03 && axes[shoot].level==3u;
    let id=select(shoot,axes[shoot].parent,omitted);
    let rows=limb_rows(id);
    let cols=ring_sides(axes[id].sides);
    let h=max(1u,u32(floor(f32(rows)*sqrt(p.factor)+0.5)));
    let x=min(1.0,select(t,axes[shoot].t,omitted)/axes[id].reach)*f32(h);
    let left=station(u32(floor(x)),rows,h);
    let right=station(u32(ceil(x)),rows,h);
    var ring:Ring;
    var first:Ring;
    for(var i=0u;i<=right;i++){
        ring=transport(id,i,rows,ring);
        if i==left {first=ring;}
    }
    let phase=axes[id].phase;
    return mix(ring_mean(first,cols,phase),ring_mean(ring,cols,phase),fract(x));
}
