import package::flora_paint_common::{p as paint, noise};
import package::flora_wood::shoot_anchor;
import package::flora_common::{tag,p, axes, vertices, voxel, next_word, rng, signed, UP, PI, radial, unit, emit, Point, reserve, deposit_leaf};

// Preserve the serial order of TreeGen's leaf stream. Each spray draws
// count, phase and tint, then a fixed number of words per attachment.
// Store the state just after the count. The geometry pass runs independently
// on every shoot, including the extra buds with their own seed.
fn group_size() -> u32 {
    if p.arrangement == 2u { return 2u; }
    if p.arrangement == 3u { return max(1u, p.whorl_size); }
    return 1u;
}

// A single off-by-one changes every subsequent spray. Split each operand
// into a 12-bit leading part and a residual. The leading product is exact
// in f32, so subtract the half-integer threshold before adding residuals.
fn spray_count(level:u32, word:u32) -> u32 {
    var density = vec2f(p.density_hi,p.density_lo);
    if p.bush != 0u {
        density = select(vec2f(p.shrub_hi,p.shrub_lo),vec2f(p.fork_hi,p.fork_lo),level==2u);
    }
    let hi = bitcast<f32>(bitcast<u32>(density.x) & 0xfffff000u);
    let lo = (density.x-hi)+density.y;
    let jitter = 0.75+f32(word >> 22u)/2048.0;
    let tail = f32(word & 0x3fffffu)/8589934592.0;
    let product = hi*jitter;
    let whole = floor(product);
    let fraction = (product-whole-0.5) + (lo*jitter + density.x*tail);
    return u32(whole)+select(0u,1u,fraction>=0.0);
}

fn prepare_leaves() {
    var stream = p.seed + 893u;
    var total = 0u;
    var ordinal = 0u;
    let words = select(6u, 8u, group_size() == 1u)
        + select(0u, 1u, p.bush == 0u && p.shape_bloom != 0u && p.organ_native != 0u);
    for (var i = 0u; i < p.axis_count; i++) {
        // Ignore unoccupied slots reserved for optional buds and cane bases.
        axes[i].ordinal = ordinal;
        if axes[i].segments > 0u { ordinal++; }
        if p.bush == 0u && p.surface_roots > 0.0 && i<=9u && i%2u==1u {
            ordinal++; // a fork follows each major surface root
        }
        // Salal sprays the first shoot before spraying its parent fork.
        var id = i;
        if p.bush != 0u {
            if axes[i].level == 2u && axes[i].spray > 0.0 {
                id = i + 1u;
            } else if axes[i].level == 3u && axes[i].parent + 1u == i {
                id = i - 1u;
            }
        }
        let multiplier = axes[id].spray;
        if multiplier <= 0.0 { continue; }
        let bud = axes[id].bud_seed;
        var state = select(stream, bud + 893u, bud != 0u);
        let count = spray_count(axes[id].level,next_word(&state));
        axes[id].leaf_seed = state;
        axes[id].leaf_base = total;
        axes[id].leaf_count = count;
        total += count;
        state += 0x6d2b79f5u * (2u + words * count);
        if axes[id].bells != 0u && p.shape_bloom != 0u && p.density > 0.0 {
            let chance = 0.48 * p.density * select(1.0, 0.48, p.sparse != 0u);
            let flowers = rng(&state) < chance && p.organ_native != 0u;
            if flowers {
                total += 30u;
                state += 0x6d2b79f5u * 90u;
            }
            axes[id].bells = select(0u, 1u, flowers);
        } else {
            axes[id].bells = 0u;
        }
        if bud == 0u { stream = state; }
    }
}

fn roll_about(v: vec3f, axis: vec3f, angle: f32) -> vec3f {
    return v * cos(angle) + cross(axis,v) * sin(angle) + axis * dot(axis,v) * (1.0 - cos(angle));
}

struct Blade {
    base: vec3f,
    dir: vec3f,
    side: vec3f,
    size: f32,
    width: f32,
    normal: vec3f,
    curl: f32,
    tile: u32,
    colour: vec3f,
    twig: bool,
    blossom: bool,
}

fn position(b: Blade, x: f32, y: f32) -> vec3f {
    var pos = b.base + b.size * (b.dir * y + b.side * (b.width * x));
    if b.twig {
        let lift = b.width * y * (abs(x) * (0.32 + p.leaf_fold + p.leaf_cup * y) + p.leaf_twist * x);
        pos += unit(cross(b.side,b.dir)) * (b.size * (lift - p.leaf_curl * y * y));
    } else {
        if !b.blossom {
            let lift = b.width * (p.leaf_fold * abs(x) + p.leaf_cup * x*x * (0.5 + y)
                + p.leaf_twist * x*y) - p.leaf_curl * y*y;
            pos += b.normal * (b.size * lift);
        }
        pos.y += b.size * (abs(x)*b.width*(0.21+0.1*y)-y*b.curl+sin(PI*y)*(0.087+b.curl*0.22));
    }
    return pos;
}

// TreeGen samples fract(id * 0.61803398875). Fixed point prevents f32 from
// losing the low bits of the fraction on large crowns.
fn keep_leaf(id: u32) -> bool {
    if p.lod == 0u { return true; }
    let rank = id * 2654435769u + u32(f32(id) * 0.497682);
    return rank < select(1407249242u, 546456924u, p.lod >= 2u);
}

fn expand(b: Blade, id: u32, support:vec3f) {
    deposit_leaf(position(b, -1.0, 0.0));
    if !keep_leaf(id) { return; }
    let rows = select(1u, 2u, p.close != 0u && p.lod == 0u);
    let columns = select(1u, 2u, p.lod == 0u);
    let scale = select(select(1.61574641, 2.42674246, p.lod >= 2u), 1.0, p.lod == 0u);
    let start = reserve(rows * columns * 6u);
    let tile = vec2f(f32(b.tile % 2u), f32(b.tile / 2u));
    for (var i = 0u; i < rows * columns * 6u; i++) {
        let corner = array<vec2u, 6>(
            vec2u(0,0), vec2u(1,0), vec2u(1,1),
            vec2u(0,0), vec2u(1,1), vec2u(0,1)
        )[i % 6u];
        let cell = i / 6u;
        let x = 2.0 * f32(cell % columns + corner.x) / f32(columns) - 1.0;
        let y = f32(cell / columns + corner.y) / f32(rows);
        let original = position(b,x,y);
        let pos = b.base + (original - b.base) * scale + support*(1.0-0.35*y);
        let fold = x * (select(0.41,0.29,b.twig) + p.leaf_fold + p.leaf_cup*y) + p.leaf_twist*y;
        let normal = unit(b.normal + b.side*fold + b.dir*((y-0.5)*0.38));
        let uv = (tile + vec2f(0.5+x*0.495,0.005+y*0.99))*0.5;
        emit(start+i, 2u, id, Point(pos,normal,b.colour,uv,2u));
        // Lighting is evaluated before the surviving blades are enlarged.
        if start+i < arrayLength(&vertices) {
            vertices[start+i].padding.x = voxel(original);
        }
    }
}

fn linear_colour(c:vec3f) -> vec3f {
    return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<vec3f(0.04045));
}

// The atlas fades toward parchment in sRGB. Divide out the resulting
// linear colour when moving autumn pigments into the vertex tint.
fn autumn_tint(base:vec3f,roll:f32,tint:vec3f,shade:f32,bloom:bool) -> vec3f {
    let weight=smoothstep(0.0,0.32,paint.autumn);
    let green=mix(p.leaf_colour,p.tip_colour,select(0.30,0.015,bloom));
    let srgb=select(1.055*pow(green,vec3f(1.0/2.4))-0.055,12.92*green,green<vec3f(0.0031308));
    let atlas=linear_colour(mix(srgb,vec3f(0.94,0.88,0.69),weight));
    let gold=linear_colour(vec3f(232,184,46)/255.0);
    let late=linear_colour(paint.autumn_colour);
    let q=base/p.height;
    let outer=min(1.0,length(vec2f(q.x-p.lean*q.y,q.z))/p.spread);
    let high=clamp((q.y-p.start)/(1.0-p.start),0.0,1.0);
    let mottling=noise(q.xy+q.z*vec2f(0.41,0.57),5u,5u);
    let cluster=noise(q.zy+q.x*vec2f(-0.55,0.3),17u,15u);
    let exposure=0.32*high+0.16*outer+0.38*mottling+0.2*cluster;
    let onset=clamp(0.99-exposure-(roll-0.5)*0.13,0.105,0.77);
    let t=paint.autumn-onset;
    let dry=smoothstep(0.35,0.76,t);
    let ochre=mix(gold,late,smoothstep(0.04,0.37,t+(cluster-0.5)*0.18));
    let colour=mix(ochre,gold,0.16*(1.0-dry)*(1.0-roll*0.7))*shade*(0.85+0.21*roll)*(1.0-dry*0.41);
    let value=mix(tint*green,colour,smoothstep(-0.09,0.12,t))/max(vec3f(0.001),atlas);
    return value-weight*max(vec3f(0),value-1.0);
}

fn blade(state: ptr<function,u32>, id: u32, base: vec3f, dir: vec3f, side: vec3f,
    size: f32, width: f32, cluster: vec3f, tint: f32, flower: u32, support:vec3f) {
    let blossom = flower >= 2u;
    let twig = p.conifer != 0u && !blossom;
    var normal = unit(unit(base + dir * (size * 0.58) - cluster) + UP * 0.65 + dir * 0.32);
    if twig {
        normal = unit(unit(cross(side,dir))*0.43 + UP*0.77 + dir*0.29);
    }
    let shade = (0.945 + signed(state) * select(0.22,0.074,twig))*tint;
    let ratio = (select(0.06,0.25,twig) + rng(state)*select(0.63,0.23,twig))*p.variation;
    let bloom = p.shape_bloom != 0u && p.organ_native != 0u;
    let mean = max(vec3f(0.012), mix(p.leaf_colour,p.tip_colour,0.3));
    var colour = min(vec3f(4.2),mix(p.leaf_colour,p.tip_colour,ratio)/mean)*shade;
    if bloom { colour = vec3f(shade*(1.0+(ratio-0.3)*0.45)); }
    let roll = rng(state);
    let curl = (roll * 2.0 - 1.0) * 0.12 + 0.085;
    var tile = id % select(4u,2u,bloom || p.organ_none != 0u);
    var w = width;
    if blossom { tile = flower; }
    if bloom && p.bush == 0u && rng(state) < 0.7 {
        tile = 2u + id % 2u;
        w = 0.52;
    }
    if twig { tile = min(3u,u32(roll*select(4.0,2.0,p.organ_none != 0u))); }
    if paint.autumn>0.0 && !twig && !blossom && !(bloom && tile>=2u) {
        colour=autumn_tint(base,roll,colour,shade,bloom);
    }
    var kind=select(7u,8u,twig);
    if blossom || (bloom && tile>=2u) {kind=select(9u,10u,flower==3u);}
    tag(kind,id,carrier,1.0);
    expand(Blade(base,dir,side,size,w,normal,curl,tile,colour,twig,blossom),id,support);
}


// Hanging Salal bells use ten short stalks, each carrying two crossed planes.
fn bells(state: ptr<function,u32>, first: u32, tip: vec3f, angle: f32, light: f32) {
    let scale = p.height * p.leaf_size * 0.1;
    var last = tip;
    for (var i = 0u; i < 10u; i++) {
        let t = f32(i + 1u) / 10.0;
        let base = tip + radial(angle)*(scale*1.8*t) + UP*(scale*(0.48*sin(PI*t)-0.98*t*t));
        let stalk = base - last;
        let id = first + 3u*i;
        blade(state,id,last,unit(stalk),radial(angle + PI*0.5),length(stalk)*1.1,0.086,tip,light,3u,vec3f(0));
        last = base;
        let dir = unit(radial(angle + 2.4*f32(i)) - UP*1.8);
        let side = unit(cross(dir,UP));
        let size = scale * (0.84 - 0.28*t);
        blade(state,id+1u,base,dir,side,size,0.34,tip,light*1.26,2u,vec3f(0));
        blade(state,id+2u,base,dir,roll_about(side,dir,0.5*PI),size,0.34,tip,light*1.26,2u,vec3f(0));
    }
}

var<private> carrier:u32;
fn leaves(id: u32) {
    if id >= p.axis_count || axes[id].spray <= 0.0 { return; }
    carrier=1u+select(id,axes[id].parent,p.factor<0.03 && axes[id].level==3u);
    let count = axes[id].leaf_count;
    let first = axes[id].leaf_base;
    var state = axes[id].leaf_seed;
    let phase = rng(&state) * 6.28;
    let group = group_size();
    let conifer = p.conifer != 0u;
    let sprig = conifer && p.arrangement == 0u;
    let segments = axes[id].segments;
    let span = axes[id].points[segments].xyz - axes[id].points[0].xyz;
    let chord = unit(span);
    let u = unit(cross(chord,select(UP,vec3f(0,0,1),abs(chord.y)>0.95)));
    let v = cross(chord,u);
    let flank = roll_about(u,chord,0.37*sin(phase));
    let normal = cross(flank,chord);
    let base_size = min(p.shoot_length*1.24,p.shoot_length*0.86+length(span)*0.72)
        *(0.96+0.12*cos(phase));
    let tint = axes[id].light * (1.0 + signed(&state)*select(0.21,0.09,conifer));
    let width = p.leaf_width * select(1.0,0.92,conifer);
    for (var i = 0u; i < count; i++) {
        var along = (f32(i/group)+0.5)*f32(count)/f32((count+group-1u)/group);
        if group == 1u { along = f32(i)+rng(&state); }
        let leader = sprig && i+1u == count;
        let t = select(0.045+0.955*along/f32(count),1.0,leader);
        let s = t*f32(segments);
        let k = min(segments-1u,u32(s));
        let a = axes[id].points[k].xyz;
        let b = axes[id].points[k+1u].xyz;
        let base = mix(a,b,s-f32(k));
        var dir: vec3f;
        var side: vec3f;
        var size: f32;
        var light = tint;
        if sprig {
            let tangent = unit(mix(unit(b-a),chord,0.36));
            let bank = select(1.0,-1.0,(i%2u == 1u) != (cos(phase) < 0.0));
            let jitter = signed(&state);
            let sweep = select(bank*(1.12-0.54*t+0.32*jitter),jitter*0.07,leader);
            let lift = 0.31*t-0.53*p.droop+signed(&state)*0.37;
            dir = unit(tangent+flank*sweep+normal*lift);
            side = roll_about(unit(cross(dir,normal)),dir,0.64*sin(phase+f32(i)*2.4)+0.24*signed(&state));
            size = base_size*select(0.83+0.11*t,1.06,leader)*(1.0+0.21*signed(&state));
            light *= 0.91+0.16*t;
        } else {
            var angle = phase+f32(i/group)*PI*0.5+f32(i%group)*2.0*PI/f32(group);
            if group == 1u {
                angle = f32(i)*select(2.39996,PI,p.arrangement == 1u)+phase
                    + signed(&state)*select(0.072,0.45,p.arrangement == 0u);
            }
            if conifer {
                dir = unit(chord*(0.6+0.23*signed(&state)+0.45*t)+u*(cos(angle)*0.8)
                    +v*(sin(angle)*0.8)-UP*(p.droop*(1.0-t*0.54)));
                let across = u*(-sin(angle))+v*cos(angle);
                side = roll_about(unit(across-dir*dot(across,dir)),dir,signed(&state)*0.79);
                size = p.shoot_length*(1.0+signed(&state)*0.14);
            } else {
                dir = unit(vec3f(cos(angle),signed(&state)*0.74+0.39-p.droop,sin(angle))+chord*0.47);
                side = roll_about(vec3f(-sin(angle),0,cos(angle)),dir,signed(&state)*0.97);
                size = p.leaf_size*(p.height/10.0)*select(1.0,1.56,p.bush!=0u)
                    *(1.0+signed(&state)*0.31)*select(1.0,1.36,p.fir!=0u);
            }
        }
        var support = vec3f(0);
        if p.conifer != 0u && p.lod != 0u && keep_leaf(first+i) {
            support = shoot_anchor(id,t)-base;
        }
        blade(&state,first+i,base,dir,side,size,width,axes[id].cluster,light,0u,support);
    }
    if axes[id].bells != 0u {
        state += 0x6d2b79f5u; // replay the bloom probability draw
        bells(&state,first+count,axes[id].points[segments].xyz,axes[id].flower_angle,axes[id].light);
    }
}
