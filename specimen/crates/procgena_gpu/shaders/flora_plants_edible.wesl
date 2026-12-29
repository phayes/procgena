// TreeGen 2.17.2 nature/edible.js. See flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial, unit};
import package::flora_lobes::Lobes;
import package::flora_plants_forms as f;
import package::flora_plants_leaves::{lobed, spray, Serrate};
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, bloom, blade, lamina, ribbon};

fn berry(at:vec3f,r:f32) {
    let g=form();
    let c=mix(accent,vec3f(0.617,0.658,0.178),pow(rand(),6.0)*0.75);
    let raised=g==f::CLOUDBERRY;
    let strawberry=g==f::WOODBERRY;
    let compound=raised || g==f::RASPBERRY || g==f::BLACKBERRY;
    let h=r*select(select(select(1.04,0.81,raised),1.29,g==f::BLACKBERRY),1.21,strawberry);
    let dir=select(-1.0,1.0,raised);
    let centre=at+UP*h*dir;
    // Currants are tiny, and there are hundreds.
    let tiny=g==f::REDCURRANT || g==f::BLACKCURRANT;
    let cols=select(select(select(9u,14u,detail()),select(14u,32u,detail()),g==f::GOOSEBERRY),select(7u,10u,detail()),tiny);
    bead(centre,UP,r*select(1.0,0.86,compound),h,1.0,c,3u,cols,select(select(6u,9u,detail()),select(4u,6u,detail()),tiny));
    let n=select(select(0u,37u,strawberry),select(30u,14u,raised),compound);
    for(var j=0u;j<n;j++){
        let z=(f32(j)+0.5)*2.0/f32(n)-1.0;
        let shape=select(0.92-0.12*dir*z,0.95+0.39*z,strawberry);
        let pt=centre+radial(f32(j)*TURN+phase)*r*sqrt(1.0-z*z)*shape*select(1.0,0.78,compound)+UP*h*z;
        let size=r*select(select(0.34,0.058,strawberry),0.466,raised);
        bead(pt,UP,size,size*select(1.08,1.38,strawberry),1.0,select(c*vary(0.64),vec3f(0.864,0.54,0.165),strawberry),3u,select(4u,5u,detail()),select(2u,3u,detail()));
    }
    if strawberry || compound {
        for(var j=0u;j<5u;j++){
            let d=radial(f32(j)*TAU/5.0+phase);
            ribbon(lamina(at,d,UP,0.81*r,dir*r*0.32,0.225*r,r*0.19,base),4u,2u);
        }
    } else {bead(centre-UP*h,UP,r*0.17,r*0.12,1.0,vec3f(0.1,0.033,0.021),3u,select(5u,4u,tiny),select(3u,2u,tiny));}
}

struct Spray {i:f32,a:f32,q:f32,h:f32,low:bool,cane:bool,cranberry:bool}
fn path(b:Spray,t:f32) -> vec3f {
    let black=form()==f::BLACKBERRY;
    let d=radial(b.a+0.19*sin(t*4.0+b.i));
    if b.cranberry {return d*(0.14+1.66*t)+UP*(0.064+0.104*sin(t*PI)+0.036*sin(b.i+t*12.0));}
    let reach=select(0.093+pow(t,1.37)*select(0.78,1.33,black),0.49+0.68*t,b.low);
    let rise=b.h*t*(1.0-select(0.22*b.q,b.q*b.q*t*select(0.53,0.88,black),b.cane));
    return d*b.q*reach+UP*rise;
}

// One leaf from `at`, at the end of its stalk, in the direction `heading`. Cranberries have
// simple ones of their own.
fn berry_leaf(at:vec3f,heading:f32) {
    let g=form();
    let size=width()*(0.85+0.3*rand());
    let dir=radial(heading)+UP*(0.12+0.4*jitter());
    switch g {
        case f::RASPBERRY:{
            spray(at,dir,size,0.34,3u,0.3,Serrate(8u,2u,0.13,0.09,0.0,0.45,0.85,0.8,0.26,0.8,0.0,0.18),base);
        }
        case f::BLACKBERRY:{
            spray(at,dir,size,0.36,5u,0.26,Serrate(8u,2u,0.07,0.07,0.05,0.55,0.62,0.6,0.26,0.6,0.0,0.1),base);
        }
        case f::WOODBERRY:{
            let leaflets=Serrate(9u,1u,0.22,0.0,0.3,0.95,0.66,0.75,0.32,0.8,0.6,0.15);
            spray(at,dir,size,0.35,3u,0.0,leaflets,base);
        }
        case f::BLACKCURRANT:{
            let lobes=Lobes(5.0,1.8,0.27,1.25,0.6,0.22,3.0,2.0,0.08,0.05,1.2);
            lobed(at,dir,UP,size,lobes,3u,0.7,0.07,base);
        }
        case f::REDCURRANT:{
            let lobes=Lobes(5.0,1.85,0.24,1.7,0.66,0.2,3.0,2.0,0.075,0.04,1.8);
            lobed(at,dir,UP,size,lobes,3u,0.6,0.07,base);
        }
        case f::GOOSEBERRY:{
            let lobes=Lobes(5.0,1.7,0.42,1.9,0.7,0.24,2.0,2.0,0.14,0.05,1.9);
            lobed(at,dir,UP,size,lobes,4u,0.45,0.08,base);
        }
        default:{
            let lobes=Lobes(5.0,2.0,0.2,1.8,0.8,0.24,4.0,1.0,0.075,0.0,1.5);
            lobed(at,dir,UP,size,lobes,4u,0.75,0.16,base);
        }
    }
}
fn berries(i:u32) {
    let g=form();
    let cane=g==f::BLACKBERRY || g==f::RASPBERRY;
    let low=g==f::WOODBERRY || g==f::CLOUDBERRY;
    let currant=g==f::REDCURRANT || g==f::BLACKCURRANT;
    let cranberry=g==f::CRANBERRY;
    let w=width();
    let wood=mix(base,vec3f(0.201,0.067,0.032),select(0.8,0.18,low));
    let a=phase+f32(i)*TURN;
    let b=Spray(f32(i),a,sqrt((f32(i)+0.2)/f32(count())),0.71+rand()*0.36,low,cane,cranberry);
    var prev=path(b,0.0);
    attach(3u,prev,path(b,1.0));
    let rows=select(11u,17u,detail());
    let r=select(select(0.0085,0.012,cranberry),0.015,low);
    for(var k=1u;k<=rows;k++){
        let t=f32(k)/f32(rows);
        let tip=path(b,t);
        tube(prev,tip,r*(1.0-0.58*(t-1.0/f32(rows))),r*(1.0-0.58*t),wood,6u);
        prev=tip;
    }
    // Currants and gooseberries bunch their leaves.
    let bushy=currant || g==f::GOOSEBERRY;
    let bunch=select(1u,2u,bushy);
    let nodes=select(select(select(18u,20u,bushy),16u,cranberry),1u,low);
    for(var j=0u;j<nodes;j++){
        let t=select(0.085+0.89*(f32(j)+0.4)/f32(nodes),1.0,low);
        let dir=a+TURN*f32(j)+f32(i)*0.74;
        let node=path(b,t);
        for(var k=0u;k<bunch;k++){
            let heading=dir+1.9*f32(k);
            let pt=node+radial(heading)*select(select(w*0.75,0.017,cranberry),0.046,low)+UP*0.033;
            tube(node,pt,select(0.0032,0.0048,low),select(0.0022,0.0036,low),base,5u);
            if cranberry {
                let size=w*1.41*(0.81+0.33*rand());
                var leaf=lamina(pt,radial(heading),UP,size*3.3,size*(0.42+0.96*jitter()),size,0.44*size,base);
                leaf.fold=0.21;leaf.twist=jitter()*0.46;
                ribbon(leaf,select(10u,18u,detail()),select(4u,6u,detail()));
            } else {berry_leaf(pt,heading);}
        }
        if (g==f::BLACKBERRY || g==f::GOOSEBERRY) && j>0u {tube(node,node-radial(dir)*0.022-UP*0.014,0.005,0.0004,wood,4u);}
        if low || j<2u || j%select(3u,5u,cranberry)!=0u {continue;}
        let tip=node+radial(dir+1.8)*select(select(0.05,0.09,cane),0.124,cranberry)+UP*select(-0.02,0.115,cranberry);
        tube(node,tip,select(0.0028,0.0044,cranberry),select(0.0018,0.0027,cranberry),base,5u);
        if currant {
            // A string of small round berries.
            let many=select(7u,11u,g==f::REDCURRANT);
            let end=tip-UP*0.0095*f32(many);
            tube(tip,end,0.0018,0.0009,base,5u);
            for(var k=0u;k<many;k++){
                let root=mix(tip,end,f32(k)/f32(many));
                let at=root+radial(f32(k)*TURN)*0.011;
                tube(root,at,0.0012,0.0009,base,4u);
                berry(at,0.0085-0.0002*f32(k));
            }
        } else if cane {
            for(var k=0u;k<3u;k++){
                let at=tip+radial(dir+TURN*f32(k))*0.032*sqrt(f32(k))-UP*0.012*f32(k);
                tube(tip,at,0.0016,0.0012,base,4u);
                berry(at,0.0135);
            }
        } else {berry(tip,select(0.0155,0.077,cranberry));}
    }
    if low {
        let cloud=g==f::CLOUDBERRY;
        if cloud {
            let hub=path(b,0.43);
            let pt=hub+radial(a-1.09)*0.13+UP*0.09;
            tube(hub,pt,0.012,0.008,base,5u);
            berry_leaf(pt,a-1.09);
        }
        let node=path(b,0.57);
        let tip=node+radial(a+0.87)*0.365+UP*select(0.056,0.398,cloud);
        tube(node,tip,0.012,0.007,base,7u);
        if i%4u==1u {bloom(tip,UP,select(0.062,0.085,cloud),vec3f(1,0.93,0.725),5u,1u,0.18,vec3f(0.815,0.429,0.032));}
        else {berry(tip,select(0.052,0.062,cloud));}
    }
}
fn umbel(at:vec3f,r:f32,ball:bool,n:u32) {
    for(var k=0u;k<n;k++){
        let t=f32(k)/f32(n);
        let y=select(0.51-0.21*t,1.0-1.82*t,ball);
        let d=radial(f32(k)*TURN)*select(sqrt(f32(k+1u)/f32(n)),sqrt(1.0-y*y),ball)+UP*y;
        let pt=at+d*r;
        tube(at,pt,0.021*r,0.009*r,base,4u);
        if ball {
            bead(pt,d,r*0.154,r*0.305,1.0,accent*vary(0.28),3u,select(5u,7u,detail()),4u);
        } else {
            for(var j=0u;j<6u;j++){
                let bud=pt+radial(f32(j)*TURN)*0.036*r*sqrt(f32(j))+UP*r*0.049;
                bead(bud,UP,0.048*r,0.054*r,1.0,accent*vary(0.28),3u,4u,3u);
            }
        }
    }
}
fn stalk(i:u32,a:f32,h:f32,q:f32,reach:f32,t:f32) -> vec3f {
    let x=reach*(0.19+0.81*pow(t,1.56));
    let y=h*t*select(1.0,1.0-0.42*q*t,form()==f::CHIVES);
    return radial(a+0.16*sin(t*5.0+f32(i)))*x+UP*y;
}
fn kitchen(i:u32) {
    let g=form();
    let dill=g==f::DILL;
    let thyme=g==f::THYME;
    let chives=g==f::CHIVES;
    let parsley=g==f::PARSLEY || g==f::CORIANDER;
    let w=width();
    let a=phase+f32(i)*TURN;
    let q=sqrt((f32(i)+0.1)/f32(count()));
    let h=(1.0-q*select(0.38,0.57,thyme))*(0.79+0.36*rand());
    let reach=q*select(select(select(select(0.5,0.26,dill),0.624,parsley),0.52,chives),0.98,thyme);
    let girth=select(select(select(0.012,0.006,thyme),0.009,parsley),w,chives);
    var prev=stalk(i,a,h,q,reach,0.0);
    let tip=stalk(i,a,h,q,reach,1.0);
    attach(3u,prev,tip);
    let rows=select(8u,12u,detail());
    var r=girth;
    let c=select(base*vary(0.28),vec3f(0.258,0.133,0.05),thyme);
    for(var k=1u;k<=rows;k++){
        let t=f32(k)/f32(rows);
        let pt=stalk(i,a,h,q,reach,t);
        let size=girth*(1.0-select(0.7*t,0.995*pow(t,7.0),chives));
        tube(prev,pt,r,size,c,select(5u,6u,chives));
        prev=pt;r=size;
    }
    if parsley && (g==f::PARSLEY || i%2u==1u) {blade(tip,a,2.14*w,0.89*w,w,0.214*w,base);}
    if chives {
        if i%9u==0u {umbel(tip,0.057,true,53u);}
        return;
    }
    if dill || (g==f::CORIANDER && i%2u==0u) {umbel(tip,select(0.102,0.176,dill),false,select(11u,20u,dill));}
    if dill || parsley {
        for(var j=0u;j<select(3u,6u,dill);j++){
            let node=stalk(i,a,h,q,reach,0.29+0.214*f32(j)*select(1.0,0.56,dill));
            let dir=a+TURN*f32(j);
            let len=select(0.158,0.247,dill);
            let end=node+radial(dir)*len+UP*len*0.61;
            tube(node,end,0.006,0.0024,base,7u);
            if dill {
                for(var k=0u;k<18u;k++){
                    let u=f32(k/2u);
                    let side=select(-1.0,1.0,k%2u==1u);
                    var b=lamina(mix(node,end,(u+1.0)*0.1),radial(dir+side*(0.92-u*0.04)),UP,0.133-0.006*u,0.065,w,0.014,base);
                    b.twist=side*0.63;
                    ribbon(b,4u,2u);
                }
            } else {
                for(var k=0u;k<3u;k++){
                    let x=f32(k)-1.0;
                    let size=w*(1.0-0.181*abs(x));
                    var b=lamina(end,radial(dir+x*1.31),UP,2.22*size,0.49*size,size,0.222*size,base);
                    b.power=0.57;b.fold=0.36;b.ripple=0.114;b.twist=jitter()*0.61;b.flare=0.51;
                    ribbon(b,select(14u,21u,detail()),4u);
                }
            }
        }
        return;
    }
    let mint=g==f::MINT;
    let sage=g==f::SAGE;
    let spikes=(mint || sage || thyme) && i%3u!=2u;
    let pairs=select(select(6u,8u,mint),10u,thyme);
    for(var j=0u;j<2u*pairs;j++){
        let t=(f32(j/2u)+0.89)/(f32(pairs)+select(0.0,2.0,spikes));
        let size=w*(0.63+0.54*sin(t*PI));
        let angle=a+PI*f32(j%2u)+PI*f32(j/2u)*0.5;
        let len=size*select(select(2.92,2.53,thyme),4.12,sage);
        var leaf=lamina(stalk(i,a,h,q,reach,t),radial(angle),UP,len,size*(1.13-t+jitter()*0.59),size,size*select(0.95,0.49,sage),base);
        leaf.power=select(0.72,0.44,sage);leaf.flare=select(select(0.0,-0.69,mint),0.45,sage);
        leaf.fold=select(-0.19,0.29,mint);leaf.twist=jitter()*0.37;leaf.ripple=select(select(0.033,0.049,sage),0.078,mint);
        ribbon(leaf,select(12u,18u,detail()),6u);
    }
    if spikes {
        let m=select(29u,9u,thyme);
        for(var k=0u;k<m;k++){
            let root=stalk(i,a,h,q,reach,0.81+0.19*f32(k)/f32(m));
            let dir=radial(a+TURN*f32(k));
            bead(root+dir*0.014,unit(dir+UP*0.49),0.009,0.019,1.0,accent*vary(0.28),3u,5u,3u);
        }
    }
}
