import package::flora_continuation::{slot_order,rotation,turn,BRANCH_SALT};
import package::flora_paint_common::p as paint;
import package::noise::derive;
import package::streams::{axis_angle,qmul,reset,counter,rand,ranged};
import package::flora_limb::{axis_at,wooded};
import package::flora_form::WHOLE_HEADS;
import package::flora_wood::shoot_anchor;
import package::flora_common::{p,axes,rng,signed,UP,PI,unit,SHOOT_SPRIGS};
import package::flora_buds::{flat_angle,group_size,FLAT_RANK,FLAT_ROLL,FLAT_TILT};
import package::flora_spray::{blade,carrier,fresh_tint,grower,leaf_tint,roll_about,keep_leaf};
import package::flora_trim::is_gone;
import package::flora_fronds::{palm,scales,rosette,trumpet};
import package::flora_clusters::{tree_cluster,shrub_cluster,cane};
import package::flora_drawn_crowns::{drawn_leaves,headed};
import package::flora_tree_ferns::fern_leaflets;

// The authored spray is one physical branch attached by its petiole. Build
// the original 40 degree attachment frame and slerp the entire frame 70%
// towards level, retaining the roll around the shoot (skeleton::flatten_leaf).
fn card_frame(tangent:vec3f,angle:f32,terminal:bool)->mat2x3f {
    let right=unit(cross(tangent,select(UP,vec3f(0.0,0.0,1.0),abs(tangent.y)>0.95)));
    let radial=roll_about(right,tangent,angle);
    let side=cross(tangent,radial);
    let tip=select(tangent*cos(PI*40.0/180.0)+radial*sin(PI*40.0/180.0),tangent,terminal);
    return flatten_card(side,tip);
}
fn flatten_card(side:vec3f,tip:vec3f)->mat2x3f {
    let face=cross(side,tip);
    let forward=unit(select(vec3f(tip.x,0.0,tip.z),-vec3f(face.x,0.0,face.z),abs(tip.y)>0.99999));
    let flat=cross(forward,UP);
    // Extract the relative axis and angle between two orthonormal frames.
    let cosine=clamp((dot(flat,side)+dot(forward,tip)+face.y-1.0)*0.5,-1.0,1.0);
    var axis=cross(flat,side)+cross(forward,tip)+cross(UP,face);
    if dot(axis,axis)<0.00000001 {
        if cosine>0.0 {return mat2x3f(flat,forward);}
        // At a half turn use the longest column of (R + I).
        axis=flat+side;
        if length(forward+tip)>length(axis) {axis=forward+tip;}
        if length(UP+face)>length(axis) {axis=UP+face;}
    }
    axis=unit(axis);
    let turn=0.30*acos(cosine);
    return mat2x3f(roll_about(flat,axis,turn),roll_about(forward,axis,turn));
}

// Terminal card followed by the shoots around the last section. The
// geometry and leaf passes use the same indexed RNG at every detail.
fn continuation_leaves(id:u32){
    reset(derive(p.seed,BRANCH_SALT));
    counter=axes[id].bud_seed;
    let n=axes[id].leaf_count;
    if n==0u {return;}
    let terminal=ranged(0.8,1.2);
    let offset=rand();
    let order=slot_order(n-1u);
    var state=p.seed+id*3989u;
    for(var i=0u;i<n;i++){
        let index=axes[id].leaf_base+i;
        var t=1.0;
        var q=rotation(id,t);
        var size=terminal;
        if i!=0u {
            t=0.05+(f32(i-1u)+rand())*0.95/f32(n-1u);
            let a=2.0*PI*(offset+(f32(order[i-1u])+ranged(-0.5,0.5))/f32(n-1u));
            q=qmul(rotation(id,t),qmul(axis_angle(UP,a),axis_angle(vec3f(1,0,0),40.0*PI/180.0)));
            size=ranged(0.8,1.2);
        }
        if !keep_leaf(index){continue;}
        let frame=flatten_card(turn(q,vec3f(1,0,0)),turn(q,UP));
        var pos=axis_at(id,t);
        if p.lod!=0u {pos=shoot_anchor(id,t);}
        blade(&state,index,pos,frame[1],frame[0],p.s.blade_length*size,p.leaf_width,axes[id].cluster,0.94,0u,vec3f(0));
    }
}
fn leaves(id: u32) {
    if id >= p.axis_count || axes[id].spray <= 0.0 || is_gone(id) { return; }
    grower=id;
    // Shoots without wood of their own have no joint, so a thicker limb carries the leaves.
    let bare=p.factor<0.03 || p.sprigs==SHOOT_SPRIGS;
    carrier=1u+select(id,wooded(id),bare);
    if p.s.continuation!=0u {continuation_leaves(id);return;}
    let count = axes[id].leaf_count;
    let first = axes[id].leaf_base;
    var state = axes[id].leaf_seed;
    let w=p.s;
    if w.fern.grows!=0u {fern_leaflets(id,&state);return;}
    if w.palm!=0u {palm(id,&state);return;}
    if w.cane!=0u {cane(id,&state);return;}
    if w.trumpet!=0u {trumpet(id,&state);return;}
    if headed() {drawn_leaves(id,&state,count);return;}
    if w.habit!=5u {
        if w.monkey!=0u || (w.parana!=0u && p.conifer==0u) {scales(id,&state);return;}
        if w.joshua+w.quiver+w.dragon+w.tuft>0u {rosette(id,&state);return;}
        if (w.organ==4u || w.organ==5u) && axes[id].level<3u && p.bush==0u {
            tree_cluster(id,&state,first);return;
        }
    }
    leaf_tint = fresh_tint(id);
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
    let base_size = min(p.shoot_length*select(1.24,1.12,p.s.pine!=0u),p.shoot_length*0.86+length(span)*0.72)
        *(0.96+0.12*cos(phase));
    let tint = axes[id].light * (1.0 + signed(&state)*select(0.21,0.09,conifer));
    let width = p.leaf_width * select(1.0,p.s.aspect,conifer);
    for (var i = 0u; i < count; i++) {
        var along = (f32(i/group)+0.5)*f32(count)/f32((count+group-1u)/group);
        if group == 1u { along = f32(i)+rng(&state); }
        if w.wand != 0u { along = f32(i)+FLAT_RANK; }
        let leader = (sprig || w.authored_card!=0u) && i+1u == count;
        var begin=select(0.045,0.18,p.s.gum_leaf!=0u);
        if sprig && w.burst!=0u {begin=0.5-0.35*w.shoot_weep;}
        if w.gum_crown!=0u {begin=select(0.61,0.24,w.twig_style!=0u);}
        if p.s.tip_spray!=0u {begin=0.86;}
        begin=max(begin,axes[id].leaf_start);
        let t = select(begin+(1.0-begin)*along/f32(count),1.0,leader);
        let s = t*f32(segments);
        let k = min(segments-1u,u32(s));
        let a = axes[id].points[k].xyz;
        let b = axes[id].points[k+1u].xyz;
        let base = mix(a,b,s-f32(k));
        var dir: vec3f;
        var side: vec3f;
        var size: f32;
        var light = tint;
        if sprig && w.burst!=0u {
            // Needles in brushes at the ends of the twigs. The shoots turn right round the
            // tip, so that a brush looks full from every side.
            let tangent = unit(mix(unit(b-a),chord,0.36));
            let turn = phase+f32(i)*2.39996+0.3*signed(&state);
            let open = select(1.42-0.72*t,0.0,leader)+select(0.42,0.08,leader)*signed(&state);
            dir = tangent*cos(open)+(flank*cos(turn)+normal*sin(turn))*sin(open);
            // Young shoots turn towards the light. Long lax needles hang down instead.
            dir.y += 0.3-0.75*p.droop-1.25*w.shoot_weep;
            dir = unit(dir);
            side = unit(cross(dir,select(flank,normal,abs(dot(dir,normal))<0.9)));
            side = roll_about(side,dir,1.1*f32(i)+0.4*signed(&state));
            if side.z*dir.x<side.x*dir.z {side=-side;}
            size = base_size*(0.8+0.12*t)*(1.0+0.21*signed(&state))*axes[id].leaf_scale;
            light *= 0.91+0.16*t;
        } else if sprig {
            let tangent = unit(mix(unit(b-a),chord,0.36));
            let bank = select(1.0,-1.0,(i%2u == 1u) != (cos(phase) < 0.0));
            let jitter = signed(&state);
            let sweep = select(bank*(1.12-0.54*t+0.32*jitter),jitter*0.07,leader);
            let lift = select(0.31*t-0.53*p.droop,0.39-0.55*p.droop,p.s.pine!=0u)+signed(&state)*select(0.37,0.36,p.s.pine!=0u);
            dir = unit(tangent+flank*sweep+normal*lift);
            side = roll_about(unit(cross(dir,normal)),dir,select(0.64,0.84,p.s.pine!=0u)*sin(phase+f32(i)*2.4)+select(0.24,0.19,p.s.pine!=0u)*signed(&state));
            size = base_size*select(0.83+0.11*t,1.06,leader)*(1.0+0.21*signed(&state))*axes[id].leaf_scale;
            light *= 0.91+0.16*t;
        } else {
            var angle = phase+f32(i/group)*PI*0.5+f32(i%group)*2.0*PI/f32(group);
            if group == 1u {
                angle = f32(i)*select(2.39996,PI,p.arrangement == 1u || (p.arrangement==0u && p.s.willow+p.s.gum_leaf>0u))+phase
                    + signed(&state)*select(0.072,0.45,p.arrangement == 0u);
            }
            if conifer {
                dir = unit(chord*(0.6+0.23*signed(&state)+0.45*t)+u*(cos(angle)*0.8)
                    +v*(sin(angle)*0.8)-UP*(p.droop*(1.0-t*0.54)));
                let across = u*(-sin(angle))+v*cos(angle);
                side = roll_about(unit(across-dir*dot(across,dir)),dir,signed(&state)*0.79);
                size = p.shoot_length*(1.0+signed(&state)*0.14);
            } else {
                let flat = w.wand!=0u;
                if flat {angle=atan2(chord.z,chord.x)+flat_angle(i,count);}
                let tilt=signed(&state)*select(0.74,FLAT_TILT,flat)+select(0.39,0.08,flat)-p.droop;
                let plates = w.plates>0.0;
                dir = unit(vec3f(cos(angle),tilt,sin(angle))+chord*select(0.47,1.15,p.s.willow!=0u)+UP*w.upright);
                if plates {dir=unit(dir*vec3f(1.0,0.45,1.0));}
                side = roll_about(vec3f(-sin(angle),0,cos(angle)),dir,signed(&state)*select(select(0.97,0.6,plates),FLAT_ROLL,flat));
                if p.s.gum_leaf!=0u {
                    dir=unit(dir-UP*(0.94+0.3*p.droop-0.34*t)*(1.0-0.73*max(0.0,paint.juvenile)));
                    side=roll_about(unit(cross(dir,UP)),dir,signed(&state)*1.34);
                }
                if p.s.authored_card!=0u {
                    let frame=card_frame(unit(b-a),angle,leader);
                    side=frame[0];
                    dir=frame[1];
                }
                size = p.s.blade_length*(1.0+signed(&state)*select(0.31,0.2,p.s.authored_card!=0u));
            }
        }
        var support = vec3f(0);
        if p.conifer != 0u && p.lod != 0u && keep_leaf(first+i) {
            support = shoot_anchor(id,t)-base;
        }
        blade(&state,first+i,base,dir,side,size,width,axes[id].cluster,light,0u,support);
    }
    if axes[id].bells != 0u && (p.s.flower_flags&WHOLE_HEADS)==0u {
        if p.bush!=0u {
            state+=0x6d2b79f5u;
            shrub_cluster(id,&state,first+count);
        } else {
            if w.organ!=4u && w.organ!=5u {state+=0x6d2b79f5u;}
            tree_cluster(id,&state,first+count);
        }
    }
}
