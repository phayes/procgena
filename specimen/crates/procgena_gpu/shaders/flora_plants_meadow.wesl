// Adapted from TreeGen 2.17.2, plants/meadow.js and plants/tussock.js.
// See flora/LICENSE-TreeGen. Leaves and heads have independent reservations.
import package::flora_common::{p, UP, PI, unit, radial};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, STEP, STRAW, TURN, phase, state, rand, jitter, vary, form, count, variant, spread, ring, tube, lamina, ribbon, bead};

fn stiff() -> bool {return form()==f::FINE || form()==f::SPIKE;}
fn push() -> f32 {return select(select(0.0,0.11,form()==f::SPIKE),0.156,form()==f::SILK);}
fn grass_leaf(i:u32,n:u32) {
    let a=phase+f32(i)*TURN;
    let outer=sqrt((f32(i)+rand())/f32(n));
    var foot=radial(a)*spread()*outer*(0.09+0.14*rand());
    if form()==f::CARPET {
        let step=radial(f32(i%9u)*TURN)*0.073*spread();
        foot=step*f32((i/18u)%10u+1u);
        if i%18u<9u {tube(foot-step,foot,0.005,0.004,base,4u);}
    }
    let age=pow(outer,select(2.36,3.1,stiff()));
    let reach=spread()*(0.04+pow(outer,1.7)*(0.37+0.42*rand()));
    var dir=radial(a+0.315*jitter());
    dir.x+=push()/max(0.21,reach);
    let shape=bitcast<vec3f>(p.plant[2].xyz);
    var rise=shape.x*(0.72+0.34*rand())*(1.0-age*select(0.96,0.69,stiff()));
    let arch=shape.y*outer*(0.54+0.74*rand());
    let dry=age>select(0.68,0.92,variant()==2u)+rand()*0.32;
    let t=rand();
    let tint=mix(base,select(accent,STRAW,dry),select(0.057*t,0.31+0.52*t,dry))*vary(0.5);
    if p.plant[6].x!=0u {
        let node=i%5u+1u;
        let stem=f32(i/5u);
        let root=radial(stem*TURN+phase)*spread()*(0.08+0.23*fract(stem*0.618));
        foot=root+UP*f32(node)*0.13;
        rise*=0.33;
        if node==1u {tube(root,root+UP*0.65,0.005,0.002,tint,6u);}
    }
    let width=bitcast<f32>(p.plant[1].z)*(0.54+0.68*rand());
    var b=lamina(foot,dir,UP,reach,rise,width,arch,tint);
    b.ripple=select(0.112,0.035,stiff());
    b.fold=select(0.34,0.87,form()==f::SPIKE);
    b.power=0.42;
    b.flare=-0.65;
    b.twist=jitter()*select(0.855,0.335,stiff());
    attach(7u,foot,foot+dir*reach+UP*rise);
    ribbon(b,select(12u,8u,stiff()),2u);
}

fn paramo(i:u32,n:u32) {
    let a=phase+f32(i)*TURN;
    let age=pow((f32(i)+rand())/f32(n),0.4);
    let foot=radial(a)*age*(0.064+rand()*0.066);
    let dir=radial(a+0.23*jitter());
    let reach=(0.046+0.35*age)*(0.42+rand()*0.88);
    let arch=(0.216+rand()*0.289)*pow(age,2.04);
    let high=0.57+0.235*rand();
    let rise=high*(1.0-min(1.0,pow(age,2.4)*1.29))+0.051*rand();
    let straw=age>select(0.7,0.85,variant()==2u)+0.115*jitter();
    let t=rand();
    let c=mix(base,accent,select(t*0.34,0.44+t*0.56,straw))*(vary(0.5)-0.19);
    let width=bitcast<f32>(p.plant[1].z)*(0.45+0.82*rand());
    var b=lamina(foot,dir,UP,reach,rise,width,arch,c);
    b.ripple=0.09;
    b.fold=0.48;
    b.power=0.49;
    b.twist=0.55*jitter();
    attach(7u,foot,foot+dir*reach+UP*rise);
    ribbon(b,11u,2u);
}
fn paramo_head(i:u32) {
    let a=phase+f32(i)*TURN;
    let foot=radial(a)*0.074*rand();
    var axis=radial(a)*(0.092+0.282*rand());
    axis.y=0.77+0.21*rand();
    let c=accent*(0.53+0.51*rand());
    attach(3u,foot,foot+axis);
    tube(foot,foot+axis,0.0024,0.00053,c,5u);
    for(var j=0u;j<9u;j++) {
        let t=f32(j)/9.0;
        let start=foot+axis*(0.72+0.26*t);
        var step=radial(a+TURN*f32(j))*(0.05+rand()*0.079)*(1.0-0.71*t);
        step.y=0.032+0.037*rand();
        tube(start,start+step,0.0012,0.00056,c,3u);
        for(var k=0u;k<4u;k++){
            let pos=start+step*(0.4+f32(k)*0.2);
            var end=pos+radial(a+TURN*f32(k))*0.012*rand();
            end.y+=0.009+0.018*rand();
            tube(pos,end,0.0028,0.0005,c,4u);
        }
    }
}

fn grass_head(i:u32,heads:u32) {
    let g=form();
    let a=phase+TURN*f32(i);
    let side=radial(a);
    let foot=side*rand()*spread()*0.19;
    let len=bitcast<f32>(p.plant[2].z)*(0.81+0.31*rand());
    let lean=select(0.58,0.34,stiff())*spread()*(0.1+0.9*sqrt((f32(i)+0.2)/f32(heads)));
    let z=rand();
    let silk=g==f::SILK;
    let cloud=g==f::CLOUD;
    let fan=g==f::FAN;
    let tall=select(select(0.77+0.211*z,0.61+0.39*z-lean*0.37,silk),0.48+0.345*z,g==f::MAT_RUSH);
    let c=accent*vary(0.5);
    let stem=mix(base,c,select(0.41,0.27,cloud));
    let origin=foot+side*lean*0.74+vec3f(push(),tall-select(len,0.07,g==f::DROOPING),0.0);
    let axis=unit(side*lean*1.6+vec3f(select(push(),push()*2.5+lean*0.61,silk),1.0,0.0));
    let stalk=axis*len;
    let radius=select(0.0023,0.0011,cloud||silk);
    attach(3u,foot,origin+stalk);
    tube(foot,origin,radius*1.2,radius,stem,4u);
    switch g {
        case f::DIGITS,f::COMB: {
            let comb=g==f::COMB;
            for(var j=0u;j<p.plant[6].y;j++){
                let lateral=ring(axis,TURN*f32(j));
                let flat=p.plant[7].y==5u;
                let ray=lateral*len*select(0.58,1.0,flat)+stalk*select(0.8,0.14,flat);
                tube(origin,origin+ray,0.0027,0.0006,stem,4u);
                for(var k=0u;k<18u;k++){
                    let start_pt=origin+ray*(f32(k)/18.0);
                    let dir=select(lateral*select(1.0,-1.0,k%2u==1u),axis,comb);
                    tube(start_pt,start_pt+dir*0.024*vary(0.5),0.0039,0.0007,c,4u);
                }
            }
        }
        case f::PENDANT: {
            tube(origin,origin+stalk,radius,radius*0.36,stem,4u);
            for(var j=0u;j<11u;j++){
                let node=origin+stalk*(f32(j)/11.0);
                let end=node+ring(axis,TURN*f32(j))*0.06*vary(0.5)-UP*0.028;
                tube(node,end,0.0012,0.0006,stem,3u);
                bead(end-UP*0.014,UP,0.009,select(0.014,0.024,p.plant[7].y==6u),1.0,c,3u,5u,4u);
            }
        }
        case f::PASPALUM,f::INFLEXA: {
            let single=g==f::INFLEXA;
            let n=select(select(select(9u,6u,p.plant[7].y==4u),5u,p.plant[7].y==3u),1u,single);
            if !single { tube(origin,origin+stalk,0.0021,0.0008,stem,4u); }
            for(var k=0u;k<n;k++){
                let t=f32(k)/f32(n);
                let node=origin+stalk*t;
                let dir=select(ring(axis,TURN*f32(k)),side,single);
                let ray=dir*len*select(0.53-0.17*t,0.88,single)+stalk*select(0.35,-0.23,single);
                tube(node,node+ray,0.0023,0.0007,stem,4u);
                for(var j=0u;j<14u;j++){
                    let start_pt=node+ray*(f32(j)/14.0);
                    let end=start_pt+dir*0.008+axis*select(select(-0.012,0.012,j%2u==1u),-0.027,single);
                    tube(start_pt,end,0.0039,0.0017,c,4u);
                }
            }
        }
        case f::CARPET: {
            for(var k=0u;k<2u;k++){
                let ray=stalk+side*select(-0.091,0.091,k==1u);
                tube(origin,origin+ray,0.0024,0.00087,stem,4u);
                for(var j=0u;j<15u;j++){
                    let node=origin+ray*f32(j)/15.0;
                    let end=node+side*select(-0.008,0.008,j%2u==1u)+axis*0.016;
                    tube(node,end,0.0039,0.0016,c,4u);
                }
            }
        }
        case f::FEATHER_AWN: {
            tube(origin,origin+stalk,0.0023,0.0008,c,4u);
            let pale=mix(c,vec3f(1.0,0.93,0.81),0.64);
            for(var k=0u;k<7u;k++){
                let node=origin+stalk*0.125*f32(k);
                let ray=ring(axis,TURN*f32(k));
                let root=node+ray*0.016+axis*0.056;
                tube(node,root,0.0039,0.00094,c,4u);
                var last=root;
                for(var j=1u;j<=15u;j++){
                    let t=f32(j)/15.0;
                    let angle=3.0*PI*t;
                    let tip=root+ray*(0.069*t+0.012*sin(angle))+axis*(0.099*t*(1.0-1.4*t)+0.014*(1.0-cos(angle)))+cross(axis,ray)*(0.009*sin(angle));
                    tube(last,tip,0.00104-0.00058*t,0.00093-0.00058*t,pale,3u);
                    last=tip;
                }
            }
        }
        case f::MAT_RUSH: {
            tube(origin,origin+stalk,0.0034,0.0012,stem,5u);
            for(var j=0u;j<7u;j++){
                let node=origin+stalk*f32(j)/7.0;
                let bearing=f32(j)*TURN+a;
                tube(node,node+ring(axis,bearing)*0.023+axis*0.058,0.0047,0.00025,stem,4u);
                for(var k=0u;k<8u;k++){
                    var end=node+ring(axis,bearing+TURN*f32(k))*(0.009+0.009*rand());
                    end+=axis*(0.009+0.017*rand());
                    tube(node,end,0.0042,0.0029,c,5u);
                }
            }
        }
        case f::BLUESTEM: {
            let pale=mix(c,vec3f(1.0,0.86,0.69),0.62);
            tube(origin,origin+stalk,0.0019,0.00067,c,4u);
            for(var j=0u;j<6u;j++){
                let node=origin+stalk*0.156*f32(j);
                let ray=ring(axis,f32(j)*TURN)*0.023+axis*0.081;
                tube(node,node+ray,0.0022,0.00042,c,4u);
                for(var h=0u;h<9u;h++){
                    let root=node+ray*f32(h)*0.1;
                    tube(root,root+ring(axis,f32(h)*TURN)*0.0073+axis*0.023,0.00116,0.00027,pale,3u);
                }
            }
        }
        case f::DROOPING: {
            var prev=origin;
            for(var j=1u;j<=10u;j++){
                let t=f32(j)/10.0;
                let node=origin+side*len*0.81*t+UP*len*t*(0.72-1.14*t);
                tube(prev,node,0.002,0.0017,stem,4u);
                prev=node;
                for(var k=0u;k<2u;k++){
                    var dir=radial(a+1.64*(f32(k)-0.5))*(0.019+0.04*rand());
                    dir.y=-0.022-0.062*rand();
                    let end=node+dir;
                    tube(node,end,0.0017,0.0011,stem,3u);
                    for(var b=0u;b<3u;b++){
                        let grain=end-dir*0.17*f32(b);
                        let awn=radial(a+TURN*f32(b))*0.017+dir*0.55;
                        tube(grain,grain+awn,0.0058,0.0011,c,4u);
                        tube(grain+awn,grain+awn*2.0,0.001,0.00021,c,3u);
                    }
                }
            }
        }
        case f::BRUSH,f::SPIKE: {
            tube(origin,origin+stalk,radius,radius*0.36,c,4u);
            let plume=g==f::BRUSH;
            let n=select(39u,112u,plume);
            for(var j=0u;j<n;j++){
                let t=f32(j)/f32(n);
                let start=origin+stalk*t;
                let width=select(0.008,0.023,plume)*(0.56+0.45*sin(PI*t))*(1.0-0.62*pow(t,5.0));
                var ray=ring(axis,f32(j)*TURN)*width*vary(0.5);
                ray+=axis*0.026*vary(0.5);
                tube(start,start+ray,select(0.003,0.0036,plume),0.00049,c,3u);
                if plume {tube(start+ray,start+1.47*ray,0.00093,0.00016,c,3u);}
            }
        }
        case f::FORKED: {
            tube(origin,origin+stalk,radius,radius*0.36,c,4u);
            for(var k=0u;k<6u;k++){
                let node=origin+stalk*f32(k)/6.0;
                let dir=ring(axis,f32(k)*TURN);
                let elbow=node+dir*0.044*vary(0.5)+axis*0.035;
                tube(node,elbow,0.003,0.0015,stem,3u);
                for(var b=0u;b<5u;b++){
                    var tip=elbow+ring(axis,f32(b)*TURN)*0.022*vary(0.5);
                    tip+=axis*0.049*vary(0.5);
                    tube(elbow,tip,0.0064,0.0009,c,4u);
                    let knee=tip+dir*0.016+axis*0.017;
                    tube(tip,knee,0.0012,0.00061,c*0.26,3u);
                    tube(knee,knee+axis*0.032,0.00062,0.00018,c*0.26,3u);
                }
            }
        }
        default: {
            tube(origin,origin+stalk,radius,radius*0.36,c,4u);
            let n=select(select(select(9u,14u,silk),16u,fan),15u,cloud);
            let ratio=select(select(select(0.124,0.156,silk),0.43,fan),0.31,cloud);
            for(var j=0u;j<n;j++){
                let t=f32(j)/f32(n);
                let start=origin+stalk*t*0.89;
                let ray=ring(axis,TURN*f32(j))*len*ratio*(1.0-0.72*t)*vary(0.5)+stalk*(1.0-t)*select(select(0.41,0.79,fan),0.91,silk);
                let colour=c*vary(0.5);
                tube(start,start+ray,select(0.00119,0.0029,fan),0.00054,colour,3u);
                for(var k=0u;k<select(select(5u,4u,cloud),11u,fan);k++){
                    let node=start+ray*(0.18+0.79*rand());
                    var hair=node+ring(axis,TURN*f32(k))*select(select(0.011,0.016,fan),0.034,cloud)*vary(0.5);
                    hair+=axis*select(select(0.024,0.072,silk),0.044,fan)*vary(0.5);
                    tube(node,hair,select(select(0.00196,0.0015,cloud),0.0029,fan),0.00022,colour,3u);
                }
            }
        }
    }
}

fn meadow(i:u32) {
    let highland=form()==f::PARAMO;
    let lush=variant()==2u;
    let seeded=variant()==6u;
    if variant()==3u {
        if highland {base=mix(base,accent,0.78);}
        else {base=mix(base,STRAW,0.84); accent=mix(accent,STRAW,0.62);}
    }
    if p.plant[3].z!=0u {tuft(i,p.plant[3].z);return;}
    let n=u32(ceil(f32(count())*p.density*select(1.0,select(1.28,1.35,highland),lush)));
    let draws=select(11u,12u,highland);
    if i<n {
        state=p.seed+STEP*(1u+i*draws);
        if highland {paramo(i,n);} else {grass_leaf(i,n);}
        return;
    }
    let j=i-n;
    if highland {
        if j>=u32(ceil(p.density*select(select(11.0,4.0,lush),23.0,seeded))) {return;}
        state=p.seed+STEP*(1u+n*draws+j*94u);
        paramo_head(j);
        return;
    }
    let heads=u32(ceil(f32(p.plant[2].w)*p.density*select(select(1.0,0.34,lush),1.65,seeded)));
    if j>=heads {return;}
    var per_head=4u;
    switch form() {
        case f::DIGITS,f::COMB:{per_head+=18u*p.plant[6].y;}
        case f::PENDANT:{per_head+=11u;}
        case f::MAT_RUSH:{per_head+=112u;}
        case f::DROOPING:{per_head+=40u;}
        case f::BRUSH:{per_head+=224u;}
        case f::SPIKE:{per_head+=78u;}
        case f::FORKED:{per_head+=66u;}
        case f::CLOUD:{per_head+=210u;}
        case f::FAN:{per_head+=560u;}
        case f::SILK:{per_head+=238u;}
        case f::FINE:{per_head+=153u;}
        default:{}
    }
    state=p.seed+STEP*(1u+n*draws+j*per_head);
    grass_head(j,heads);
}

// Native basal sedges and prairie grasses from plants/herb.js.
// Their flower stems and leaf count share one index.
fn tuft(i:u32,kind:u32) {
    let n=u32(floor(0.5+f32(count())*p.density*select(1.0,0.55,variant()==1u)));
    if i>=n {return;}
    let angle=phase+f32(i)*TURN;
    let width=bitcast<f32>(p.plant[1].x);
    if kind==f::MOUND {
        let straw=vec3f(0.246,0.127,0.045);
        let d=radial(angle);
        let layer=sqrt(rand());
        let foot=d*(0.095+0.06*rand())*layer;
        let crown=foot+UP*(0.22-0.09*layer+0.07*rand())+d*0.03*layer;
        attach(7u,foot,crown);
        if layer>0.78 {
            let len=0.06+0.12*rand();
            ribbon(lamina(crown,d,UP,len,-crown.y,0.005,0.04,straw*(0.6+rand())),6u,2u);
        }
        tube(foot,crown,0.013,0.008,straw*(0.45+0.65*rand()),4u);
        let reach=0.055+layer*(0.19+0.17*rand());
        let dir=radial(angle+0.42*rand());
        let rise=0.49-0.59*layer*layer+0.06*jitter();
        var b=lamina(crown,dir,UP,reach,rise,0.003,0.12+0.21*layer,base*(0.68+rand()*0.75));
        b.flare=-0.6;
        ribbon(b,14u,2u);
        if i%29u==0u {
            var tip=crown+d*0.19*rand();
            tip.y=1.0-0.115*rand();
            tube(crown,tip,0.0016,0.00118,base,4u);
            for(var j=0u;j<3u;j++){
                let dy=select(select(0.0,0.056,j==1u),0.092,j==2u);
                bead(tip-UP*dy,UP,0.0026,0.019,1.0,accent*0.56,3u,6u,4u);
            }
        }
        return;
    }
    let a=angle+0.24*rand();
    let d=radial(a);
    let edge=sqrt(f32(i)/f32(n));
    let span=spread()*edge;
    let june=kind==f::JUNE;
    let panicle=kind==f::PANICLE;
    let foot=d*span*select(select(0.22,0.18,panicle),0.13,june);
    let end=foot+d*span*select(0.22,0.27,june||panicle)+UP*(0.96-edge*select(select(0.16,0.37,panicle),0.31,june)*rand());
    attach(7u,foot,end);
    if june {
        let reach=span*(0.21+rand()*0.29);
        let rise=0.45-0.28*edge+0.12*rand();
        var b=lamina(foot,d,UP,reach,rise,width*0.64,0.08,base*(0.7+rand()*0.68));
        b.flare=-0.7;
        ribbon(b,13u,2u);
        if i%9u==0u {
            tube(foot,end,0.001,0.00074,base,4u);
            for(var j=0u;j<31u;j++){
                let q=mix(foot,end,0.77+0.23*f32(j)/31.0);
                bead(q+radial(f32(j)*TURN)*0.003,UP,0.0034,0.009,1.0,accent*(0.76+rand()*0.45),3u,5u,3u);
            }
        }
    } else if panicle {
        let rise=0.56+0.51*rand();
        var b=lamina(foot,d,UP,0.085+0.25*edge,rise,width/2.0,0.12,base*(0.76+rand()*0.56));
        b.flare=-1.0;b.power=0.32;
        ribbon(b,11u,2u);
        if i%13u==0u {
            tube(foot,end,0.003,0.00222,base,4u);
            for(var k=1u;k<=3u;k++){
                ribbon(lamina(mix(foot,end,0.18*f32(k)),radial(a+f32(k)*TURN),UP,0.24,0.31,0.008,0.08,base),8u,4u);
            }
            for(var j=0u;j<31u;j++){
                let u=f32(j)/31.0;
                let q=mix(foot,end,0.84+0.16*u);
                let v=q+radial(f32(j)*TURN)*(0.023+0.058*rand())*sqrt(1.0-u)+UP*0.08*(1.0-u);
                tube(q,v,0.0008,0.00059,accent,4u);
                for(var k=0u;k<4u;k++){bead(mix(v,q,f32(k)/6.0),UP,0.0027,0.008,1.0,accent,3u,5u,3u);}
            }
        }
    } else if kind==f::LOW {
        let reach=span*(0.41+0.31*rand());
        let rise=0.86-0.85*edge+0.1*rand();
        var b=lamina(foot,d,UP,reach,rise,width/2.0,0.11+0.29*edge,select(base,accent,i%19u==0u)*(0.62+0.89*rand()));
        b.flare=-1.0;b.power=0.31;
        ribbon(b,10u,1u);
    } else {
        let l=0.78+0.21*rand();
        let rise=l*(0.5-0.45*edge*edge+0.09*rand());
        var b=lamina(foot,d,UP,span*0.47,rise,width/2.0,l*(0.22+0.21*edge),select(base,accent,i%12u==0u)*(0.65+0.72*rand()));
        b.flare=-1.2;b.power=0.36;b.twist=rand()*2.0;
        ribbon(b,11u,1u);
        if i%47u!=0u {return;}
        let h=0.66+0.34*rand();
        let reach=span*(0.24+0.36*rand());
        var prev=foot;
        for(var k=1u;k<=9u;k++){
            let t=f32(k)/9.0;
            let pos=foot+d*reach*t*t+UP*h*t*(1.28-0.28*t);
            tube(prev,pos,0.0011,0.000814,base,4u);
            prev=pos;
        }
        for(var j=0u;j<14u;j++){
            let t=f32(j)/14.0;
            let u=0.72+0.27*t;
            let q=foot+d*reach*u*u+UP*h*u*(1.28-0.28*u);
            var tip=q+radial(a+f32(j)*TURN)*(0.042+0.042*rand())*(1.0-t)+d*0.026;
            tip.y+=0.013+0.053*rand();
            tube(q,tip,0.00048,0.00036,accent,4u);
            bead(tip,UP,0.0016,0.0031,1.0,accent,3u,4u,2u);
        }
    }
}
