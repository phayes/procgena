// Organ sites are sampled on the stored branch. A crossed cutout shares
// one petiole even when only one plane survives the distance filter.
import package::flora_common::{p,axes,rng,signed,radial,UP,PI,unit};
import package::flora_form::{FLOWERS_ALONG,HEADS_SHIFT,LONE_FLOWERS};
import package::flora_limb::axis_at;
import package::flora_paint_common::p as paint;
import package::flora_spray::{blade,crossed,roll_about};

fn racemes(id:u32,state:ptr<function,u32>,first:u32){
    let pendant=p.s.organ==5u;
    let n=select(6u,17u,pendant);
    let count=axes[id].bells/n;
    let scale=p.height*p.leaf_size*0.1;
    let direction=select(-1.0,1.0,p.s.coral!=0u);
    for(var i=0u;i<count;i++){
        let start=axis_at(id,(f32(i)+rng(state))/f32(count));
        let a=rng(state)*2.0*PI;
        let span=scale*(2.1+0.56*signed(state))*(0.77+p.droop);
        for(var k=0u;k<n;k++){
            let t=f32(k)/f32(n);
            let az=a+f32(k)*2.4;
            var base=start;
            var y:f32;
            if pendant {
                base+=UP*direction*t*span+radial(a)*t*t*span*0.13;
                y=direction*(0.55+t);
            } else {y=0.93*signed(state);}
            let dir=unit(radial(az)+UP*y);
            let size=scale*select(0.46,0.55-0.23*t,pendant)*(1.0+0.19*signed(state));
            let side=roll_about(radial(az+0.5*PI),dir,signed(state)*0.85);
            let index=first+i*n+k;
            blade(state,index,base,dir,side,size,0.54,axes[id].cluster,axes[id].light,2u+index%2u,vec3f(0));
        }
    }
}

fn tree_cluster(id:u32,state:ptr<function,u32>,first:u32){
    let w=p.s;
    if w.organ==4u || w.organ==5u {racemes(id,state,first);return;}
    let n=axes[id].bells;
    let scale=p.height*p.leaf_size*0.1;
    let light=axes[id].light+0.42;
    let origin=axes[id].cluster;
    if w.organ==6u || w.organ==7u {
        let base=axis_at(id,0.63+0.3*rng(state));
        let size=scale*(1.04+0.14*signed(state));
        let x=0.1*signed(state);
        let dir=unit(vec3f(x,-1,0.12*signed(state)));
        let a=rng(state)*PI;
        for(var k=0u;k<2u;k++){
            crossed=k>0u;
            blade(state,first+k,base,dir,radial(a+0.5*PI*f32(k)),size,0.49,origin,light,2u+k,vec3f(0));
        }
        crossed=false;
    } else {
        let phase=rng(state)*2.0*PI;
        let base=axis_at(id,select(1.0,0.75,w.axillary!=0u));
        for(var k=0u;k<n;k++){
            let a=phase+f32(k)*2.4;
            // Banksia spikes stand upright.
            let dir=unit(radial(a)+UP*(1.15+0.6*signed(state))*select(1.0,3.0,w.banksia!=0u));
            let size=scale*(1.03+0.2*signed(state))*select(1.0,w.organ_size,w.axillary!=0u);
            blade(state,first+k,base,dir,radial(a+0.5*PI),size,0.58,origin,light,2u+k%2u,vec3f(0));
        }
    }
}

// Where flower `i` of `count` grows on shoot `id`: at its end, or spread along it.
fn flower_site(id:u32,i:u32,count:u32)->vec3f {
    if (p.s.flower_flags&FLOWERS_ALONG)==0u {return axis_at(id,1.0);}
    return axis_at(id,0.12+0.86*(f32(i)+0.7*fract(0.618034*f32(i+id)))/f32(count));
}

fn tubes(id:u32,state:ptr<function,u32>,first:u32){
    let scale=p.height*p.leaf_size*0.1*p.s.flower_scale;
    // On a wand they grow from the joint, beside the leaves.
    let tip=axis_at(id,select(1.0,0.12,p.s.wand!=0u));
    let angle=axes[id].flower_angle;
    let light=axes[id].light;
    let bells=p.s.flower==1u;
    // Modelled bells with caps hang straight down from a stem of their own length. Cards
    // all share one layout.
    let hanging=p.sprigs!=0u && paint.cap>0.0;
    let count=p.s.shrub_flowers/select(2u,3u,bells);
    var last=tip;
    var index=first;
    for(var i=0u;i<count;i++){
        let t=f32(i+1u)/f32(count);
        var base=select(tip,flower_site(id,i,count),!bells);
        var dir=radial(angle+2.4*f32(i));
        var size=scale*(0.84-0.28*t);
        if bells {
            if p.s.spike!=0u {
                base+=radial(angle)*scale*0.48*t+UP*scale*2.6*t;
                if p.s.flower_odds>0.0 {size*=p.s.flower_girth;}
            } else {
                let reach=scale*select(1.0,paint.raceme,hanging);
                let drop=select(0.98,0.5,hanging);
                base+=radial(angle)*reach*1.8*t+UP*reach*(0.48*sin(PI*t)-drop*t*t);
            }
            let stalk=base-last;
            blade(state,index,last,unit(stalk),radial(angle+PI*0.5),length(stalk)*1.1,0.086,tip,light,3u,vec3f(0));
            index++;
            last=base;
            dir.y=select(select(-1.8,-4.5,hanging),-0.52,p.s.spike!=0u);
        } else {
            size=scale*(1.6+0.32*signed(state));
            dir+=radial(angle)*0.65+UP*(0.2+0.93*t);
        }
        dir=unit(dir);
        let side=unit(cross(dir,UP));
        let width=select(0.24,0.34,bells);
        blade(state,index,base,dir,side,size,width,tip,light*1.26,2u,vec3f(0));
        crossed=true;
        blade(state,index+1u,base,dir,roll_about(side,dir,0.5*PI),size,width,tip,light*1.26,select(3u,2u,bells),vec3f(0));
        crossed=false;
        index+=2u;
    }
}

fn shrub_cluster(id:u32,state:ptr<function,u32>,first:u32){
    let w=p.s;
    let k=w.flower;
    let lone=(w.flower_flags&LONE_FLOWERS)!=0u;
    if k==2u || (k==1u && !lone) {tubes(id,state,first);return;}
    let tip=axis_at(id,1.0);
    let n=axes[id].bells;
    let angle=axes[id].flower_angle;
    var scale=p.height*p.leaf_size*0.1*w.flower_scale;
    if k==11u {scale*=1.56;}
    if k==5u {scale*=1.84;}
    if k==6u {scale*=1.32;}
    let light=axes[id].light;
    if k==3u {
        for(var m=0u;m<w.nodes;m++){
            let base=axis_at(id,1.0-f32(m)*0.205);
            for(var q=0u;q<w.berries;q++){
                let a=angle+2.4*f32(q)+f32(m);
                let dir=unit(radial(a)+UP*select(-0.36+0.22*f32(q%3u),0.78-0.087*f32(q),w.nodes==1u));
                let size=scale*w.fruit_scale*select(0.676,1.04,w.berries<4u)*(1.0+0.12*signed(state));
                for(var plane=0u;plane<2u;plane++){
                    let side=roll_about(radial(a+PI*0.5),dir,0.5*PI*f32(plane));
                    let index=first+2u*(m*w.berries+q)+plane;
                    crossed=plane>0u;
                    blade(state,index,base,dir,side,size,0.415,tip,light*1.29,2u+q%2u,vec3f(0));
                }
                crossed=false;
            }
        }
        return;
    }
    // A shoot may carry several heads.
    let heads=max(1u,w.flower_flags>>HEADS_SHIFT);
    let each=n/heads;
    // Flowers that grow on their own share two layouts, and keep the size of theirs. Bells
    // hang, and all others look up.
    let hangs=k==1u || k==13u;
    let layout_kind=select(k,select(11u,13u,hangs),lone);
    for(var i=0u;i<each*heads;i++){
        let t=(f32(i%each)+0.5)/f32(each);
        let az=f32(i)*2.4+angle+0.18*signed(state);
        var dir=radial(az);
        var base=flower_site(id,select(i/each,i,lone),select(heads,n,lone));
        var width=0.55;
        var span=1.0;
        var tile=2u+i%2u;
        switch layout_kind {
            case 4u:{
                let y=2.0*t-1.0;
                dir=dir*sqrt(1.0-y*y)+UP*y;
                base.y+=select(0.88,-w.flower_drop,w.flower_drop>0.0)*scale;
                span=1.12;width=select(0.226,0.499,w.flower_drop>0.0);
            }
            case 5u,6u,7u,15u,16u,24u:{
                base.y+=scale*t*select(2.1,3.3,k==7u || k==15u);
                span=select(select(1.45-0.68*t,0.62,k==5u),1.04,k==7u);
                if k==15u || k==16u {span=0.72;width=0.23;}
                if w.flower_odds>0.0 {span*=w.flower_girth;}
                dir.y=0.34;
            }
            case 10u:{
                let core=i<30u;
                let radius=select(0.86+0.38*(f32(i)-30.0)/26.0,sqrt(f32(i)/30.0)*0.88,core);
                base+=dir*scale*radius;
                dir*=select(0.15+0.5*(f32(i)-30.0)/26.0,0.09,core);
                dir.y=1.0;span=select(1.83,2.1-0.52*radius*radius,core);
                width=select(0.234,0.112,core);tile=select(2u,3u,core);
            }
            case 13u,18u:{
                let down=unit(radial(angle)*0.23-UP);
                base+=down*scale*select(w.tube*t,0.44+2.5*t,k==18u);
                dir+=down*select(1.8,0.46,k==18u);
                span=select(0.64,0.96,t<0.62);width=0.29;tile=select(3u,2u,t<0.62);
                // The second picture of a bell is its stalk.
                if k==1u {span=0.8;tile=2u;}
            }
            case 14u:{
                if i==0u {dir=UP;span=2.75;width=0.05;tile=3u;}
                else {base.y+=scale*2.39;dir.y=0.33+signed(state)*0.6;span=1.57;tile=2u;}
            }
            case 21u:{dir.y=0.04+0.083*f32(i);span=2.24-0.138*f32(i);width=0.314;}
            case 23u:{
                dir.y=1.0-t;
                base+=dir*scale*0.95;span=1.3;width=0.06;
            }
            default:{
                dir.y=select(1.5-1.4*t,2.0,k==9u);
                if k!=11u && !lone {
                    base+=dir*scale*sqrt(t)*select(0.96,1.37,k==8u || k==9u);
                    base.y+=scale*select(1.16*(1.0-t),0.69-0.34*t,k==9u);
                }
                span=select(select(select(1.24,1.42,k==11u),1.01,k==9u),0.98,k==8u);
            }
        }
        dir=unit(dir);
        let side=roll_about(radial(az+PI*0.5),dir,0.46*signed(state));
        let size=scale*span*(1.0+0.19*signed(state));
        blade(state,first+i,base+UP*0.08*scale,dir,side,size,width,tip,light*1.24,tile,vec3f(0));
    }
}

fn cane(id:u32,state:ptr<function,u32>){
    let w=p.s;
    let count=axes[id].leaf_count/(1u+w.elder);
    let first=axes[id].leaf_base;
    let angle=axes[id].flower_angle;
    let start=axis_at(id,0.0);
    let step=select(2.39996,0.5*PI,w.elder!=0u);
    let span=select(select(select(0.84,0.64,w.choke!=0u),0.49,w.elder!=0u),0.2,w.sumac!=0u);
    let size=select(select(select(select(0.4,0.49,w.ninebark!=0u),1.37,w.elder!=0u),0.47,w.choke!=0u),1.39,w.sumac!=0u);
    for(var k=0u;k<count;k++){
        let t=f32(k)/f32(count);
        let base=axis_at(id,select(0.12,0.64,w.sumac!=0u)+span*t);
        let theta=angle+f32(k)*step+0.26*signed(state);
        for(var side=0u;side<=w.elder;side++){
            let a=theta+f32(side)*PI;
            let dir=unit(radial(a)+UP*(select(0.32,-0.52+0.55*t,w.sumac!=0u)+0.38*signed(state)));
            let len=p.height*p.leaf_size*size*0.25*(1.0+0.19*signed(state));
            let light=1.19+0.16*signed(state);
            blade(state,first+(1u+w.elder)*k+side,base,dir,radial(a+0.5*PI),len,p.leaf_width,start,light,0u,vec3f(0));
        }
    }
    if axes[id].bells==0u {return;}
    let planes=select(2u,1u,p.close!=0u);
    let head=0.029*f32(w.service)+0.057*f32(w.ninebark)+0.083*f32(w.elder)+0.047*f32(w.choke)+0.011*f32(w.bare)+0.05*f32(w.sumac);
    for(var i=0u;i<axes[id].bells/planes;i++){
        var t=1.0;
        if w.bare!=0u {t=0.09+f32(i)*0.12+0.035*signed(state);}
        let base=axis_at(id,t);
        let a=angle+f32(i)*2.39996;
        let dir=unit(radial(a)*select(0.38,1.0,w.bare!=0u)+UP*select(0.84,-0.2,w.bare!=0u));
        let size_head=p.height*head*(1.0+0.13*signed(state));
        for(var q=0u;q<planes;q++){
            crossed=q>0u;
            let side=roll_about(radial(a+0.5*PI),dir,0.5*PI*f32(q));
            blade(state,first+axes[id].leaf_count+i*planes+q,base,dir,side,size_head,select(0.5,0.19,w.sumac!=0u),start,1.32,2u,vec3f(0));
        }
        crossed=false;
    }
}
