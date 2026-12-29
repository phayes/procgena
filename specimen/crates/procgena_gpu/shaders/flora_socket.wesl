// The bark cache is indexed at the original resolution at every LOD.
// A collar and a root both interpolate the two triangles of each bark cell.
import package::flora_common::{tag,bone,ring_sides,curve_segments,p, axes, Point, UP, PI, unit, rng, reserve, emit, trunk_samples};
import package::flora_saw::crest_limit;
import package::flora_trim::is_cut;

// The share of a trunk's height that its buttresses reach.
const FOOT=0.29;
// How many buttresses stand around a trunk.
const FINS=7.0;

// Shape of the buttress at angle `a` and height `t`: from 0 between two fins to 1 on a crest,
// and how far that fin runs out compared with its neighbours.
fn fin_at(a:f32,t:f32,phase:f32) -> vec2f {
    let turn=FINS*a+0.55*sin(10.0*t);
    let index=floor(turn/(2.0*PI)+0.5);
    let fin=index-FINS*floor(index/FINS);
    return vec2f(0.5+0.5*cos(turn),1.0+0.27*sin(2.4*fin+3.0*phase));
}

// The angle at which a trunk column stands. Columns crowd onto the narrow crests.
fn fin_column(a:f32,t:f32) -> f32 {
    return a-0.62/FINS*smoothstep(0.0,0.17,FOOT-t)*sin(FINS*a+0.55*sin(10.0*t));
}

// The column that stands at an angle: the inverse of `fin_column`.
fn fin_angle(angle:f32,t:f32) -> f32 {
    var a=angle;
    for(var i=0u;i<9u;i++){a=angle+a-fin_column(a,t);}
    return a;
}

fn sample_path(id:u32,t:f32)->vec3f {
    let last=axes[id].segments;
    let x=clamp(t,0.0,1.0)*f32(last);
    let i=min(u32(x),last-1u);
    return mix(axes[id].points[i].xyz,axes[id].points[i+1u].xyz,x-f32(i));
}

fn trunk_cols() -> u32 {
    let n = select(select(64u,104u,p.close!=0u),select(16u,28u,p.close!=0u),p.bush!=0u);
    return ring_sides(n);
}

fn trunk_rows() -> u32 {
    return axes[0].rows;
}

// Spreads the rings of the trunk over its whole length, or over its lower part if the rest is
// sawn off. Call it once the trunk has grown.
fn plan_trunk_rows() {
    let rows = curve_segments(axes[0].segments);
    axes[0].rows = rows;
    if is_cut() && p.bush == 0u {
        let reach = saw_reach();
        axes[0].reach = reach;
        axes[0].rows = max(2u, u32(f32(rows) * min(1.0, max(1.5 * reach, 1.0 / 3.0)) + 0.5));
    }
}

// How far up the trunk its rings must go to clear the upper edge of the cut, from 0 to 1.
fn saw_reach() -> f32 {
    let last = axes[0].segments;
    let row = path_above(p.cut.height);
    if row > last {
        return 1.0;
    }
    let t = f32(row) / f32(last);
    let wide = p.radius
        * (2.0 + 3.0 * p.flare * exp(-20.0 * t) + 6.0 * p.s.plank * pow(max(0.0, 1.0 - t / FOOT), 2.6));
    let top = path_above(p.cut.height + wide * (0.3 + p.cut.slope));
    return min(1.0, f32(top + 1u) / f32(last));
}

// The first point of the trunk's path above a height, or one past the last point.
fn path_above(height: f32) -> u32 {
    var i = 0u;
    while i <= axes[0].segments && axes[0].points[i].y <= height {
        i++;
    }
    return i;
}

// Share of the trunk's whole length at a row of its rings, which may lie between two rings.
fn trunk_share(row: f32) -> f32 {
    return row / f32(trunk_rows()) * axes[0].reach;
}

// The first of the trunk's rings that reaches a share of its whole length. On a cut trunk it may
// lie past the last ring.
fn trunk_row_at(share: f32) -> u32 {
    return u32(ceil(share / axes[0].reach * f32(trunk_rows())));
}

fn surface(row:f32, angle:f32) -> Point {
    let cols = trunk_cols();
    let column = fract(angle / (2.0*PI)) * f32(cols);
    let stride = cols+1u;
    let a = u32(row)*stride + min(cols-1u,u32(column));
    let u = fract(column);
    let v = fract(row);
    let pa = trunk_samples[a];
    let pb = trunk_samples[a + select(stride,1u,u>v)];
    let pc = trunk_samples[a + stride + 1u];
    let wa = 1.0-max(u,v);
    let wb = abs(u-v);
    let wc = min(u,v);
    return Point(pa.p*wa+pb.p*wb+pc.p*wc, unit(pa.n*wa+pb.n*wb+pc.n*wc),
        pa.colour*wa+pb.colour*wb+pc.colour*wc,pa.uv*wa+pb.uv*wb+pc.uv*wc,1u);
}

// Rings that a collar adds at the foot of a limb.
const COLLAR=5u;

struct Joint {
    k:u32,
    direction:vec3f,
    tangent:vec3f,
    outward:vec3f,
    across:vec3f,
    radius:f32,
    rise:f32,
    pitch:f32,
    centre:f32,
    angle:f32,
}

fn junction(id:u32,rows:u32) -> Joint {
    let t = axes[id].t;
    if p.s.palm!=0u || axes[id].level!=1u || axes[id].parent!=0u || t<=0.05 || t>=0.97 {return Joint();}
    let last = f32(trunk_rows());
    let row = t*last/axes[0].reach;
    let i = clamp(floor(row+0.5),1.0,last-1.0);
    let chord = sample_path(0u,trunk_share(i+1.0))-sample_path(0u,trunk_share(i-1.0));
    if dot(chord,chord)<1e-12 {return Joint();}
    let tangent = unit(chord);
    let center = sample_path(0u,trunk_share(i));
    let cols = trunk_cols();
    let start = u32(i)*(cols+1u);
    var r = 0.0;
    for(var s=0u;s<4u;s++){
        r += distance(trunk_samples[start + (cols*s+2u)/4u].p,center)*0.25;
    }
    let radius = axes[id].radius;
    if radius>0.95*r || radius<0.06*r {return Joint();}
    let x = unit(trunk_samples[start].p-center);
    let y = unit(cross(tangent,x));
    for(var k=1u;5u*k<=3u*rows;k++){
        let d = sample_path(id,f32(k)/f32(rows))-axes[id].points[0].xyz;
        let out = d-tangent*dot(d,tangent);
        if length(out)<r+1.3*radius {continue;}
        let outward = unit(out);
        let dir = unit(d);
        let sine = dot(dir,outward);
        if sine<0.27 {return Joint();}
        let rise = dot(dir,tangent)/sine;
        let pitch = length(chord)*0.5;
        let centre = row + r*rise/pitch;
        if centre+1.7*radius/(pitch*sine)>=last {return Joint();}
        let angle = atan2(dot(outward,y),dot(outward,x));
        return Joint(k,dir,tangent,outward,cross(tangent,outward),r,rise,pitch,centre,angle);
    }
    return Joint();
}

// The inlet is buried just under the trunk. The distal ring and the
// outgoing tangent stay fixed as the intervening rows follow a cubic.
fn collar(j:Joint, tip:Point, center:vec3f, tile:f32, t:f32) -> Point {
    let offset = tip.p-center;
    let vertical = dot(offset,j.tangent)-j.rise*dot(offset,j.outward);
    let bend = asin(clamp(1.47*dot(offset,j.across)/j.radius,-0.96,0.96));
    let sag = j.rise*j.radius*(1.0-cos(bend));
    let row = j.centre+(vertical*select(1.38,1.68,vertical<0.0)-sag)/j.pitch;
    let base = surface(clamp(row,0.0,f32(trunk_rows())-0.001),j.angle+bend);
    let radius = length(offset);
    let root = base.p-base.n*(0.09*radius);
    let a0 = mix(base.p,tip.p,0.57);
    let a = a0+base.n*(0.09*radius-dot(a0-base.p,base.n));
    let len = distance(tip.p,root);
    let b = tip.p-j.direction*min(0.38*len,1.22*radius);
    let f = 1.0-t;
    let w = smoothstep(0.12,0.93,t);
    let pos = root*(f*f*f)+a*(3.0*t*f*f)+b*(3.0*t*t*f)+tip.p*(t*t*t);
    return Point(pos,unit(mix(base.n,tip.n,w)),mix(base.colour,tip.colour,w),
        tip.uv-vec2f(0.0,f*len/tile),1u);
}


struct Run {
    base:vec3f, dir:vec3f, span:f32, width:f32, foot:f32, low:bool,
    phase:f32, curve:f32, drift:f32, fork:bool, segments:u32, sides:u32,
    // Whether the root continues a plank buttress.
    fin:bool,
}
struct Section { center:vec3f, width:f32, height:f32 }

fn section(run:Run, i:u32) -> Section {
    let t = f32(i)/f32(run.segments);
    let toe = p.surface_roots==0.0;
    // A short root spends more of its rings on its rounded end.
    let d = run.span*select(t,sin(t*PI/2.0),toe);
    let bend = t*(run.curve*sin(7.0*t+run.phase)+run.drift*t+0.018*sin(14.0*t-run.phase));
    let center = run.base + run.dir*d + cross(run.dir,UP)*(run.span*bend);

    // A root sinks through the soil. The strip left above it narrows with the square root of
    // its height, which gives a short root a blunt, round end.
    let long = root_length(run.fork);
    let out = d/run.span;
    let sink = sqrt(max(0.0,1.0-out*out));
    let taper = mix(0.004+0.996*sink,0.008+0.992*(1.0-0.49*t)*sqrt(max(0.0,1.0-pow(t,5.0))),long);
    let rough = 0.25+0.75*long;
    let swell = 1.0+rough*(0.136*sin(11.0*t+run.phase)+0.064*sin(19.0*t-run.phase));
    let shoulder = select(1.0-smoothstep(0.0,run.foot+p.radius*1.2,d),0.0,run.fork);
    let inlet = select(1.0,select(select(0.51,0.3,run.fin),0.38,run.fork),i==0u);
    // On a plank it widens towards the tip, so that no edge breaks the thin fin.
    let spread = select(1.0,0.25+0.75*smoothstep(0.0,run.foot,d),run.fin);
    let width = run.width*taper*swell*(1.0+select(0.59,0.0,run.fin)*shoulder)*inlet*spread;
    let crest = select(0.94+0.16*sin(8.0*t+run.phase),0.25+0.065*sin(13.0*t+run.phase),run.low);

    // The root leaves the stem in a hollow curve that leans on the trunk wall.
    let fade = 1.0-0.99*smoothstep(0.54,1.0,t);
    let blunt = mix(select(0.62,0.44,p.s.sleek!=0u || run.fin)*sink,fade,long);
    let reach = max(0.0,1.0-d/(run.foot+0.9*p.radius));
    let lean = p.radius*select(1.0,0.2,run.low)*reach*reach;
    let rise = select(min(lean,0.8*wall_height(d)),0.0,run.fork);
    let height = width*crest*blunt+rise*select(1.0,0.38,run.fin)*fade+0.0004*p.radius;
    return Section(center,width,height);
}

// How much a root is drawn as a long run over the ground rather than a short toe, from 0 to 1.
fn root_length(fork:bool) -> f32 {
    return select(smoothstep(0.0,0.35,p.surface_roots),1.0,fork);
}

// Farthest that a row of the trunk reaches out in one direction, and its height there.
fn wall_at(row:u32,dir:vec3f) -> vec2f {
    let cols = trunk_cols();
    var best = vec2f(0.0);
    for(var i=0u;i<cols;i++){
        let v = trunk_samples[row*(cols+1u)+i].p;
        let d = dot(dir,v);
        if d>best.x && d>0.96*length(v.xz) {best = vec2f(d,v.y);}
    }
    return best;
}

// The trunk wall behind the root being drawn, from the ground up: `wall_at` for each row.
var<private> wall:array<vec2f,128>;

fn wall_rows() -> u32 {
    return min(min(127u,trunk_rows()),trunk_row_at(0.35));
}

fn measure_wall(dir:vec3f) {
    for(var row=0u;row<=wall_rows();row++){wall[row]=wall_at(row,dir);}
}

// Height of the wall at distance `d` from the middle of the tree. Call `measure_wall` first.
fn wall_height(d:f32) -> f32 {
    let rows = wall_rows();
    var row = 0u;
    while row<rows && wall[row+1u].x>d {row++;}
    let low = wall[row];
    if row==rows {return low.y;}
    if low.x<=d {return 0.0;}
    let high = wall[row+1u];
    return low.y+(high.y-low.y)*(low.x-d)/(low.x-high.x);
}

// The root that starts at axis `id`. This also measures the trunk wall that it leans on.
fn anchor(id:u32) -> Run {
    let index = id-1u;
    let offset = axes[id].points[axes[id].segments].xyz-axes[id].points[0].xyz;
    let delta = vec3f(offset.x,0,offset.z);
    let load = clamp(length(delta)/p.radius,1.0,4.8);
    // Every plank has a root of its own before any of them has two.
    let planks = p.s.plank>0.0;
    let spare = planks && index>=u32(FINS);
    var sector = unit(delta);
    if planks && !spare {
        let a = 2.0*PI*f32(index)/FINS;
        sector = vec3f(cos(a),0.0,sin(a));
    }
    // The load direction is fixed while selecting the closest flare.
    var dir = sector;
    var radius = p.radius;
    var best = -1e20;
    let cols = trunk_cols();
    for(var i=0u;i<cols;i++){
        let rim = trunk_samples[i].p;
        let dist = length(rim);
        let alignment = dot(sector,rim)/max(dist,1e-12);
        let score = dist+5.0*p.radius*(alignment-1.0);
        if alignment>=0.97 && score>best {
            best=score;
            dir=unit(rim);
            radius=dist;
        }
    }
    measure_wall(dir);

    // A plank already carries the root most of the way out.
    let fin = planks && radius>2.4*p.radius;
    let start = select(min(p.radius*0.38,radius*0.35),radius-1.7*p.radius,fin);
    let foot = radius-start;
    var shallow = (p.seed^0x221b1097u)+(index/3u)*0x6d2b79f5u;
    let low = (index%3u)==u32(rng(&shallow)*3.0);
    let major = index%2u==0u;
    var state = (p.seed^0x4f1bbcddu)+(index*6u)*0x6d2b79f5u;
    let reach = select(0.07,0.86,major)+rng(&state)*select(0.71,1.09,major);
    // Young, slender and smooth-barked stems barely show their roots.
    let sleek = p.s.sleek!=0u;
    let stout = select(select(0.4,0.13,sleek),0.05,p.s.paper!=0u)*(0.6+0.4*smoothstep(0.12,0.45,p.radius));
    let stub = (0.15+rng(&state)*0.27)*min(1.0,p.flare)*select(stout,0.7,fin);
    // Spare roots stay inside the planks unless they are exposed.
    let hidden = select(select(0.0,0.09,sleek && !fin),0.5,spare);
    let span = foot+p.radius*(load*(stub+p.surface_roots*reach)-hidden);
    let width = p.radius*select(0.37,0.51,major)*select(1.0,0.62,fin)*(0.86+rng(&state)*0.28)*(0.89+0.17*p.flare);
    let phase = rng(&state)*2.0*PI;
    // Short toes run straight out, as a bend would turn the tip into a hook.
    let curl = root_length(false)*smoothstep(0.3,2.2,(span-foot)/p.radius);
    let curve = curl*(rng(&state)-0.5)*0.24;
    let drift = (rng(&state)-0.5)*(0.06+0.37*curl);
    let grid = root_size();
    return Run(dir*start,dir,span,width,foot,low,phase,curve,drift,false,grid.y,grid.x,fin);
}

// Sides around a root and segments along it, before the mesh is reduced.
fn root_size() -> vec2u {
    let close = p.close!=0u;
    if p.surface_roots>0.0 {return select(vec2u(12u,16u),vec2u(16u,24u),close);}
    return vec2u(10u,select(8u,12u,close));
}

fn fork_run(id:u32,run:Run) -> Run {
    let mid = run.segments/2u;
    let center = section(run,mid);
    let axis = unit(section(run,mid+1u).center-section(run,mid-1u).center);
    var state = (p.seed^0x2c359b1u)+((id-1u)/2u*6u)*0x6d2b79f5u;
    let turn = select(-1.0,1.0,rng(&state)<0.5);
    let angle = turn*(0.43+rng(&state)*0.58);
    let span = run.span*(0.23+0.245*rng(&state))*(0.15+0.85*p.surface_roots);
    let dir = axis*cos(angle)+cross(UP,axis)*sin(angle);
    let phase = rng(&state)*2.0*PI;
    let curve = (rng(&state)-0.5)*0.24;
    let drift = (rng(&state)-0.5)*0.43;
    return Run(center.center,dir,span,center.width*0.73*sqrt(p.surface_roots),
        0.0,run.low,phase,curve,drift,true,8u,8u,false);
}

fn root_point(run:Run, i:u32, f:f32, dist:f32) -> Point {
    let current = section(run,i);
    let prev = section(run,max(1u,i)-1u);
    let next = section(run,min(run.segments,i+1u));
    let chord = next.center-prev.center;
    let slope = (prev.height-next.height)/max(length(chord),1e-12);
    let narrowing = (prev.width-next.width)/max(length(chord),1e-12);
    let tangent = unit(chord);
    let across = cross(tangent,UP);
    let t = f32(i)/f32(run.segments);
    let earth = select(0.23,0.82,p.s.paper!=0u)*select(smoothstep(-0.3,1.9,(dist-run.foot)/p.radius),1.0,run.fork);
    let a = 2.0*PI*f;
    let rise = max(0.0,-cos(a));
    let ridge = 1.0+0.046*sin(5.0*a+t*5.0+run.phase)+0.034*cos(3.0*a-t*8.0);
    var pos = current.center - across*(sin(a)*current.width*ridge);
    pos.y = current.height*rise*ridge;
    var n = across*(-sin(a)*current.height);
    n.y = -cos(a)*current.width;
    n = unit(n+tangent*(slope*rise*n.y+narrowing*current.height*sin(a)*sin(a)));
    var colour = (1.0-vec3f(0.88,1.0,1.065)*earth)*((0.24+0.65*rise)*(1.0-0.36*t));
    if !run.fork && dist<run.foot+p.radius {
        let rows = trunk_rows();
        var k = 0u;
        while k+1u<rows && sample_path(0u,trunk_share(f32(k+1u))).y<pos.y {k++;}
        let left = sample_path(0u,trunk_share(f32(k)));
        let right = sample_path(0u,trunk_share(f32(k+1u)));
        let h = clamp((pos.y-left.y)/max(0.0001,right.y-left.y),0.0,0.999);
        let center = mix(left,right,h);
        var angle = atan2(center.z-pos.z,pos.x-center.x);
        if p.s.plank>0.0 {angle = fin_angle(angle,trunk_share(f32(k)+h));}
        let base = surface(f32(k)+h,angle);
        let weight = 1.0-smoothstep(0.08,0.94,distance(pos,base.p)/p.radius);
        n = unit(mix(n,base.n,weight));
        colour = mix(colour,base.colour,weight);
    }
    if is_cut() {pos.y = min(pos.y,crest_limit(pos));}
    return Point(pos,n,colour,vec2f(f+run.phase,dist/p.bark_scale+run.phase),1u);
}

fn quad(first:u32,id:u32,a:Point,b:Point,c:Point,d:Point) {
    emit(first,1u,id,a); emit(first+1u,1u,id,b); emit(first+2u,1u,id,c);
    emit(first+3u,1u,id,a); emit(first+4u,1u,id,c); emit(first+5u,1u,id,d);
}

fn root_grid(rows:u32,cols:u32,fork:bool) -> vec2u {
    let distant = p.factor<0.03;
    let step = sqrt(p.factor);
    var h = max(select(select(3u,2u,distant),1u,fork),u32(floor(f32(rows)*step+0.5)));
    var w = max(select(5u,3u,distant||fork),u32(floor(f32(cols)*step+0.5)));
    if p.surface_roots>0.0 {
        h=select(max(6u,h+h%2u),max(3u,h),fork);
        w=max(4u,w-w%2u);
    }
    return vec2u(w,h);
}

fn reserve_roots(id:u32) -> u32 {
    let size=root_size();
    let grid=root_grid(size.y,size.x,false);
    var count=grid.x*grid.y;
    if p.surface_roots>0.0 && id%2u==1u {
        let child=root_grid(8u,8u,true);
        count+=child.x*child.y;
    }
    return reserve(count*6u);
}

fn sweep(run:Run,id:u32,lane:u32,start:u32) {
    let grid=root_grid(run.segments,run.sides,run.fork);
    let w=grid.x;
    let h=grid.y;
    let slot=select(id+1u,p.axis_count+1u+id/2u,run.fork);
    let parent=select(0u,id+1u,run.fork);
    let start_pos=section(run,0u).center;
    var base=vec3f(0);
    if run.fork {base=section(anchor(id),0u).center;}
    tag(1u,slot,slot,0.0);
    if lane>=w {return;}
    let f = f32((2u*lane*run.sides+w)/(2u*w))/f32(run.sides);
    let g = f32((2u*(lane+1u)*run.sides+w)/(2u*w))/f32(run.sides);
    var dist = 0.0;
    var a = root_point(run,0u,f,dist);
    var b = root_point(run,0u,g,dist);
    var y = 1u;
    for(var i=1u;i<=run.segments;i++){
        dist += distance(section(run,i).center,section(run,i-1u).center);
        if i!=(2u*y*run.segments+h)/(2u*h) {continue;}
        let c = root_point(run,i,g,dist);
        let d = root_point(run,i,f,dist);
        quad(start+((y-1u)*w+lane)*6u,axes[id].ordinal+u32(run.fork),a,b,c,d);
        a=d;
        b=c;
        y++;
    }
    if lane==0u {
        bone(slot,parent,1u,start_pos,section(run,1u).center,base,dist,select(axes[id].t,0.5,run.fork));
    }
}

fn roots(id:u32,lane:u32,start:u32) {
    let run = anchor(id);
    sweep(run,id,lane,start);
    if p.surface_roots>0.0 && id%2u==1u {
        let grid=root_grid(run.segments,run.sides,false);
        sweep(fork_run(id,run),id,lane,start+6u*grid.x*grid.y);
    }
}
