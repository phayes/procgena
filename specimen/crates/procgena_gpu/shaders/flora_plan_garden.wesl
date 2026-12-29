// Places garden flowers and Australian shrubs: rose, peony, dahlia, marigold, tulip, lavender,
// grass tree, saltbush, desert pea and emu bush. After ProcThreeTree 2.31.0,
// nature/{bower,garden}.js. See flora/LICENSE-TreeGen. The toothed leaflets of the rose are our
// own.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{around, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, hair, stem, ball, petiole, next_hoop, on_hoop,
    BARK, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, golden, beyond, shaped, upright, begin_tube, mark, REACH, bulb, petals,
    receptacle, Ring, begin_net, knot, ray, Sway, STILL, pinnate, Pinnate, needle, begin_thread, corolla, Corolla,
    trumpet, Trumpet};
import package::flora_plan_looks::GLOSSY;
import package::flora_plan_values::garden as n;

// Forms, in the order of plan-garden.mjs.
const ROSE=0u;
const PEONY=1u;
const DAHLIA=2u;
const MARIGOLD=3u;
const TULIP=4u;
const LAVENDER=5u;
const GRASS_TREE=6u;
const SALTBUSH=7u;
const DESERT_PEA=8u;

// Double flowers ----------------------------------------------------------------------------

fn flower_stem(a:f32,i:f32,r:f32,h:f32,t:f32) -> vec3f {return polar(a+0.12*sin(5.0*t+i),r*(0.12+0.3*t),h*t);}

// A leaf of a peony, which divides into three stalked parts with narrow lobes.
fn peony_leaf(at:vec3f,a:f32) {
    let tip=at+normalize(polar(a,1.0,0.6))*0.09;
    stem(at,tip,0.0045,0.0035,mix(base(),ink(0x9a4a44u),0.3),4u);
    for(var i=-1;i<=1;i++) {
        for(var j=-1;j<=1;j++) {
            if i!=0 && j==0 {continue;}
            let s=0.85*f32(i);
            let pitch=0.05+0.15*either_way();
            ray(tip+polar(a+s,0.02,0.0),a+s+0.42*f32(j),0.145*select(0.85,1.0,j==0),pitch,0.021,varied(base(),0.3),0.02,
                n::LEAFLET,STILL);
        }
    }
}

fn double_flowers(phase:f32) {
    let f=count_at(n::FORM);
    let rose=f==ROSE;
    let count=count_at(n::COUNT)+select(0u,1u,f==PEONY);
    var size=0.112;
    var o=Corolla(6.0,6u,0.8,0.4,0.1,accent()*0.55,0.0);
    if f==PEONY {
        size=0.165;
        o=Corolla(8.0,6u,0.95,0.55,0.14,accent()*0.7,0.0);
    } else if f==DAHLIA {
        size=0.145;
        o=Corolla(15.0,7u,0.06,0.3,0.26,accent()*0.7,0.0);
    }

    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let r=sqrt((f32(i)+0.2)/f32(count));
        var h=0.92;
        if i>0u {h*=0.66+0.3*rand();}
        let top=flower_stem(a,f32(i),r,h,1.0);
        new_limb(flower_stem(a,f32(i),r,h,0.0),top);
        begin_tube(8u,6u,select(base(),mix(base(),ink(0x7a5a3au),0.35),rose),FRUIT);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,flower_stem(a,f32(i),r,h,t),flower_stem(a,f32(i),r,h,min(1.0,t+REACH))
                -flower_stem(a,f32(i),r,h,max(0.0,t-REACH)),select(0.0075,0.0085,rose)*(1.1-0.4*t));
        }
        if rose {
            for(var k=0u;k<9u;k++) {
                needle(flower_stem(a,f32(i),r,h,0.1+0.09*f32(k)),normalize(polar(f32(k)*TURN,1.0,-0.3)),0.018,0.009,
                    ink(0x8c4a36u));
            }
        }

        let leaves=select(8u,7u,f==PEONY);
        for(var k=0u;k<leaves;k++) {
            let t=0.14+0.72*f32(k)/f32(leaves);
            let at=flower_stem(a,f32(i),r,h,t);
            if rose {
                let colour=varied(base(),0.3);
                pinnate(at,a+f32(k)*TURN,0.15*(1.0-0.3*t),0.55,0.092,0.029,colour,n::LEAFLET,Pinnate(2u,0.35,1.15,colour));
            } else if f==PEONY {peony_leaf(at,a+f32(k)*TURN);}
            else {
                pinnate(at,a+0.5*PI*f32(k)+f32(k/2u),0.13,0.5,0.105,0.03,base(),n::LEAFLET,Pinnate(1u,0.3,1.05,base()));
            }
        }

        // A green calyx joins the stem to the flower.
        let axis=normalize(polar(a,0.16+0.3*r,1.0));
        var wide=size;
        if i>0u {wide*=0.82+0.2*rand();}
        let green=mix(base(),ink(0x8aa556u),0.35);
        ball(top+axis*0.004,axis,0.15*wide,0.17*wide,green,5u,8u,FRUIT);
        corolla(top+axis*(0.03*wide),axis,wide*select(0.5,0.62,rose),green,
            Corolla(5.0,1u,select(0.1,-0.35,rose),0.62,0.0,green,phase),n::CALYX);
        o.spin=a;
        corolla(top+axis*(0.1*wide),axis,wide,varied(accent(),0.3),o,n::DOUBLE);
    }
}

// Marigold ----------------------------------------------------------------------------------

fn marigold_stem(a:f32,i:f32,r:f32,h:f32,t:f32) -> vec3f {
    return polar(a+0.15*sin(6.0*t+i),r*(0.23+0.25*t),h*t+0.037*sin(TAU*t));
}
// A feathered leaf with seven narrow leaflets.
fn marigold_leaf(at:vec3f,a:f32,size:f32,colour:vec3f,rise:f32) {
    let length=1.86*size;
    let lift=polar(a,cos(rise),sin(rise));
    let end=at+lift*length-UP*(0.16*length);
    hair(at,at+lift*(0.5*length)-UP*(0.04*length),end,0.06*size,colour,2u,0.4,BARK);
    narrow_leaflet(end,a,size,colour);
    for(var j=0u;j<3u;j++) {
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let t=0.96-0.44*f32(j+1u)/3.0;
            narrow_leaflet(at+lift*(length*t)-UP*(0.16*length*t*t),a+1.05*s,(0.86-0.17*f32(j))*size,colour);
        }
    }
}
fn narrow_leaflet(at:vec3f,a:f32,length:f32,colour:vec3f) {
    let from_a=1.1+0.25*either_way();
    let to_a=1.5+0.2*either_way();
    upright(at,a,length,0.19*length,colour,from_a,to_a,n::NARROW);
}
fn marigold(phase:f32) {
    // The whorls from the outside in: petals, their two angles, length and width.
    var whorls=array<Ring,6>(Ring(12u,1.7,2.15,1.0,0.23,0u),Ring(12u,1.35,1.75,1.0,0.22,1u),
        Ring(12u,1.02,1.35,0.98,0.21,2u),Ring(10u,0.7,1.05,0.9,0.2,3u),Ring(8u,0.4,0.75,0.82,0.2,4u),
        Ring(6u,0.12,0.5,0.72,0.2,5u));
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let h=0.58+0.42*rand();
        let r=sqrt(f32(i)/f32(count));
        let top=marigold_stem(a,f32(i),r,h,1.0);
        new_limb(marigold_stem(a,f32(i),r,h,0.0),top);
        begin_tube(8u,5u,base(),BARK);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,marigold_stem(a,f32(i),r,h,t),marigold_stem(a,f32(i),r,h,min(1.0,t+REACH))
                -marigold_stem(a,f32(i),r,h,max(0.0,t-REACH)),0.007*(1.07-0.58*t));
        }
        for(var k=0u;k<9u;k++) {
            let t=(f32(k)+0.5)/9.0;
            let size=0.078*(0.8+0.35*rand())*(1.1-0.4*t);
            let colour=varied(base(),0.28);
            marigold_leaf(marigold_stem(a,f32(i),r,h,0.13+0.852*t),f32(k)*TURN+a,size,colour,0.45+0.3*either_way());
        }

        let axis=normalize(polar(a,0.3,0.95));
        let size=0.078*max(0.8,h);
        let colour=varied(accent(),0.28);
        receptacle(top,axis,size,0.2,base());
        for(var k=0u;k<5u;k++) {
            shaped(top,around(axis,f32(i)+(f32(k)+0.5)*TAU/5.0),axis,0.8*size,0.18*size,base(),1.82,2.3,n::SEPAL);
        }
        for(var k=0u;k<6u;k++) {petals(top,axis,size,colour,f32(i),whorls[k],n::RUFFLED);}
    }
}

// Tulip -------------------------------------------------------------------------------------

fn tulip(phase:f32) {
    let green=mix(base(),ink(0x9db58du),0.3);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let foot=polar(a,0.27*sqrt((f32(i)+0.2)/f32(count)),0.0);
        var h=0.86;
        if i>0u {h=0.66+0.2*rand();}
        let at=foot+polar(a,0.09,h);
        new_limb(foot,at);
        begin_tube(6u,7u,mix(green,ink(0xa9bf7au),0.3),FRUIT);
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,foot+polar(a,0.09*t*t,h*t),polar(a,0.09*(ahead*ahead-behind*behind),h*(ahead-behind)),0.0088);
        }
        for(var k=0u;k<3u;k++) {
            let j=f32(k);
            let q=a+2.2*j+0.3*either_way();
            let length=(0.56-0.09*j)*(0.9+0.2*rand());
            let colour=varied(green,0.4);
            let twist=0.3*either_way();
            ray(foot+UP*(0.03*j),q,length,2.1-0.4*j,0.045-0.006*j,colour,-0.05,n::LEAFLET,Sway(0.0,twist,vec3f(0.0)));
        }

        // Six smooth petals form a closed cup directly on the stem.
        let axis=normalize(polar(a,0.12,1.0));
        let side=polar(a+0.5*PI,1.0,0.0);
        let front=unit(cross(side,axis));
        let size=0.15*(0.88+0.2*rand());
        let tint=varied(accent(),0.35);
        for(var k=0u;k<6u;k++) {
            begin_net(8u,6u,PETAL,false);
            for(var j=0u;j<=8u;j++) {
                let t=f32(j)/8.0;
                // Round shoulders that narrow to a soft point.
                let w=0.78*sqrt(max(0.0,1.0-power((t-0.52)/0.48,2.2)))*min(1.0,0.35+2.4*t);
                let round=size*select(0.4,0.37,k%2u==1u)*power(sin(PI*min(1.0,0.06+0.7*t)),0.62);
                let c=mix(tint,ink(0xf6d36au),0.55*saturate(1.0-7.0*t));
                for(var m=0u;m<=6u;m++) {
                    let x=f32(m)/3.0-1.0;
                    let s=f32(k)*TAU/6.0+x*w;
                    let r=round*(1.0+0.05*(1.0-x*x));
                    knot(at+axis*(size*(0.98*t-0.02-0.02*x*x))+side*(cos(s)*r)+front*(sin(s)*r),
                        c*(0.92+0.18*t-select(0.0,0.08,m==3u)));
                }
            }
        }
    }
}

// Lavender ----------------------------------------------------------------------------------

fn lavender(phase:f32) {
    let grey=mix(base(),ink(0xa5b39cu),0.4);
    let count=count_at(n::COUNT)+10u;
    let leaves=9u*count;
    new_limb(vec3f(0.0),UP*0.3);
    for(var i=0u;i<leaves;i++) {
        let a=golden(i);
        let r=sqrt((f32(i)+0.5)/f32(leaves));
        let at=polar(a,0.2*r,0.02+0.28*(1.0-r*r)*rand());
        let d=a+0.6*either_way();
        let length=0.19*(0.75+0.5*rand());
        let pitch=0.35+2.2*(1.0-r)+0.4*either_way();
        ray(at,d,length,pitch,0.0068,varied(grey,0.6),0.012,n::LEAFLET,STILL);
    }
    let light=mix(accent(),ink(0xa48be0u),0.35);
    let dark=mix(accent(),ink(0x5d4a9cu),0.35);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let r=sqrt((f32(i)+0.4)/f32(count));
        let dir=normalize(polar(a,0.62*r,1.0));
        let foot=polar(a,0.12*r,0.14);
        let tip=foot+dir*((0.86-0.2*r)*(0.86+0.2*rand()));
        new_limb(foot,tip);
        stem(foot,tip,0.0036,0.0028,mix(grey,base(),0.4),3u);

        // A short spike of packed whorls, and one more below it.
        for(var k=0u;k<6u;k++) {
            let t=f32(k)/5.0;
            let at=tip+dir*select(-0.085,-0.045+0.135*t,k>0u);
            let w=0.0165*(1.0-0.35*t);
            for(var j=0u;j<5u;j++) {
                let q=f32(j)*TAU/5.0+0.6*f32(k);
                ball(at+polar(q,0.62*w,0.0),normalize(polar(q,1.0,0.75)),0.5*w,0.95*w,
                    varied(select(light,dark,j%2u==1u),0.4),3u,4u,FRUIT);
            }
        }
    }
}

// Grass tree --------------------------------------------------------------------------------

fn grass_tree(phase:f32) {
    let h=0.4;
    new_limb(vec3f(0.0),UP);
    // A charred trunk of packed leaf bases.
    begin_net(26u,20u,BARK,true);
    for(var j=0u;j<=26u;j++) {
        let t=f32(j)/26.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        next_hoop(j,polar(phase,0.02*sin(3.0*t),h*t),polar(phase,0.02*(sin(3.0*ahead)-sin(3.0*behind)),h*(ahead-behind)));
        let r=0.082*(1.0+0.14*power(1.0-t,4.0)+0.05*sin(5.0*t));
        for(var i=0u;i<20u;i++) {
            let a=TAU*f32(i)/20.0;
            let raised=select(-1.0,1.0,(i+j)%2u==0u);
            let c=ink(0x3a3029u)*(1.0+0.25*raised);
            knot(on_hoop(a,r*(1.0+0.075*raised)),mix(c,ink(0x7d6448u),0.3*max(0.0,cos(3.0*a+5.0*t))));
        }
    }

    // A round crown of wiry leaves over a dead skirt.
    let at=polar(phase,0.003,h);
    for(var i=0u;i<640u;i++) {
        let y=1.84*f32(i)/640.0-0.86;
        let a=golden(i);
        let ring=sqrt(max(0.0,1.0-y*y));
        let dir=normalize(polar(a,ring,y));
        let dead=y<-0.32;
        let length=select(0.43,0.36,dead)*(0.85+0.25*rand());
        let sag=select(0.16*ring,0.1,dead);
        let k=rand();
        let colour=varied(select(mix(base(),ink(0x6c8a56u),0.5*k),mix(ink(0xa58a5cu),ink(0x6f5b44u),0.7*k),dead),0.4);
        begin_thread(4u,0.0068,colour,polar(a+0.5*PI,1.0,0.4*either_way()));
        for(var j=0u;j<=4u;j++) {
            let s=0.25*f32(j);
            mark(j,at+dir*(length*s+0.02)+UP*(0.03-2.2*sag*length*s*s),UP,0.0);
        }
    }

    // A tall, furry flower spike.
    let lean=polar(phase+1.0,0.03,0.0);
    begin_tube(4u,7u,mix(base(),ink(0x8a7a50u),0.6),FRUIT);
    for(var j=0u;j<=4u;j++) {
        let t=0.25*f32(j);
        mark(j,at+UP*(0.56*t)+lean*t,UP*0.56+lean,0.0125);
    }
    let brown=mix(accent(),ink(0x7a5a36u),0.55);
    begin_net(60u,10u,FRUIT,true);
    for(var j=0u;j<=60u;j++) {
        let t=f32(j)/60.0;
        next_hoop(j,at+UP*(0.54+0.56*t)+lean*(1.0+t),UP*0.56+lean);
        let end=max(0.0,(t-0.86)/0.14);
        let r=0.0235*min(1.0,0.5+8.0*t)*sqrt(max(0.001,1.0-end*end));
        for(var i=0u;i<10u;i++) {
            let raised=(i+j)%2u==0u;
            let c=brown*select(0.78,1.18,raised);
            knot(on_hoop(TAU*f32(i)/10.0,r*select(0.87,1.13,raised)),
                mix(c,ink(0xf2ead0u),select(0.0,0.5,raised && j>18u && j<48u)));
        }
    }
}

// Shrubs ------------------------------------------------------------------------------------

// A branch at the angle `a` that ends at the height `h`, `u` of the way from the middle to the
// rim of the crown.
struct Branch {a:f32, i:f32, u:f32, h:f32}
fn branch_at(s:Branch,t:f32) -> vec3f {
    if count_at(n::FORM)==SALTBUSH {
        return polar(s.a+0.25*sin(3.0*t+s.i),0.05*s.u+0.57*s.u*power(t,0.9),s.h*power(t,1.15));
    }
    return polar(s.a+0.2*sin(4.0*t+s.i),0.05*s.u+0.6*s.u*t,s.h*power(t,1.1));
}
fn branch_tube(s:Branch,rows:u32,cols:u32,r:f32,colour:vec3f) {
    new_limb(branch_at(s,0.0),branch_at(s,1.0));
    begin_tube(rows,cols,colour,FRUIT);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,branch_at(s,t),branch_at(s,min(1.0,t+REACH))-branch_at(s,max(0.0,t-REACH)),r*(1.0-0.75*t));
    }
}

// A small round leaf, tilted about its own length by chance.
fn round_leaf(at:vec3f,dir:vec3f,size:f32,colour:vec3f) {
    var lengths=array<f32,4>(0.0,0.34,0.76,1.0);
    var widths=array<f32,4>(0.12,0.46,0.44,0.2);
    let level=unit(cross(dir,UP));
    let over=unit(cross(level,dir));
    let side=normalize(level+over*(0.5*either_way()));
    begin_net(3u,1u,FRUIT,false);
    for(var j=0u;j<4u;j++) {
        let t=f32(j)/3.0;
        let middle=at+dir*(size*lengths[j])+over*(0.3*size*t*(1.0-t));
        let c=colour*(0.88+0.16*t);
        knot(middle-side*(widths[j]*size),c);
        knot(middle+side*(widths[j]*size),c);
    }
}
fn saltbush(phase:f32) {
    let wood=ink(0x8b7a66u);
    let silver=mix(base(),ink(0xc3ccb8u),0.5);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let u=sqrt((f32(i)+0.5)/f32(count));
        let s=Branch(phase+f32(i)*TURN,f32(i),u,0.92*sqrt(1.0-0.62*u*u)*(0.9+0.14*rand()));
        branch_tube(s,6u,4u,0.0085,wood);
        for(var k=0u;k<10u;k++) {
            let t=0.24+0.76*f32(k)/9.0;
            let foot=branch_at(s,t);
            let q=s.a+f32(k)*TURN;
            let length=(0.2-0.07*t)*(0.8+0.4*rand());
            let dir=normalize(polar(q,1.0,0.35+0.9*rand()));
            needle(foot,dir,length,0.006,wood);
            for(var j=0u;j<7u;j++) {
                let at=foot+dir*(length*(0.12+0.13*f32(j)));
                let size=0.056*(0.72+0.5*rand());
                let out=normalize(polar(q+f32(j)*TURN,1.0,0.2+0.9*either_way()));
                round_leaf(at,out,size,varied(mix(silver,accent(),0.4*rand()),0.6));
            }
            if k!=7u && k!=9u {continue;}
            for(var j=0u;j<5u;j++) {
                ball(foot+dir*(length*(0.8+0.09*f32(j))),UP,0.011,0.011,
                    varied(mix(accent(),ink(0xc9b48au),0.5),0.28),2u,4u,FRUIT);
            }
        }
    }
}

// A narrow, curved flower whose lower lip rolls back below the stamens.
fn emu_flower(at:vec3f,a:f32) {
    let yellow=ink(0xf0cf62u);
    let out=normalize(polar(a,1.0,0.12));
    let root=at+polar(a,1.0,-0.5)*0.032;
    stem(at,root,0.0016,0.0016,base(),3u);
    let pink=varied(accent(),0.35);
    trumpet(root,out,0.062,0.0105,mix(pink,yellow,0.12),Trumpet(1.15,2.0,0.12,4u,6u,0.1,pink));
    let mouth=root+out*(0.062*0.93)-UP*0.006;
    for(var e=-0.4;e<0.5;e+=0.8) {ray(mouth,a+e,0.026,0.75,0.0065,pink,0.004,n::LIP,STILL);}
    begin_net(4u,2u,PETAL,false);
    for(var j=0u;j<=4u;j++) {
        let t=0.25*f32(j);
        let middle=mouth+out*(0.014*sin(2.9*t))-UP*(0.016*(1.0-cos(2.6*t)));
        for(var i=0u;i<3u;i++) {
            knot(middle+polar(a+0.5*PI,(f32(i)-1.0)*0.007*(1.0-0.5*t),0.0),
                select(mix(pink,yellow,0.35),0.4*pink,j==2u && i!=1u));
        }
    }
    for(var z=0u;z<3u;z++) {
        needle(mouth,normalize(out+polar(a+f32(z)-1.0,0.25,0.25*either_way())),0.034,0.0022,ink(0xf1ddb0u));
    }
}
fn emu_bush(phase:f32) {
    let wood=ink(0x83705au);
    let count=count_at(n::COUNT)+1u;
    for(var i=0u;i<count;i++) {
        let u=sqrt((f32(i)+0.4)/f32(count));
        let s=Branch(phase+f32(i)*TURN,f32(i),u,0.96*sqrt(1.0-0.55*u*u)*(0.86+0.18*rand()));
        branch_tube(s,7u,5u,0.0092,wood);
        for(var k=0u;k<11u;k++) {
            let foot=branch_at(s,0.2+0.078*f32(k));
            let q=s.a+f32(k)*TURN;
            let length=0.17*(0.7+0.5*rand());
            let dir=normalize(polar(q,1.0,0.6+0.7*rand()));
            needle(foot,dir,length,0.0055,wood);
            for(var j=0u;j<7u;j++) {
                let long=0.08*(0.8+0.35*rand());
                let pitch=0.45+0.6*either_way();
                let colour=varied(mix(base(),ink(0x7d9a55u),0.35*rand()),0.28);
                ray(foot+dir*(length*(0.14+0.165*f32(j))),q+f32(j)*TURN,long,pitch,0.0092,colour,0.006,n::LEAFLET,STILL);
            }
            if k%2u!=i%2u {emu_flower(foot+dir*(0.55*length),q+1.3);}
        }
    }
}

// Desert pea --------------------------------------------------------------------------------

fn runner(a:f32,i:f32,r:f32,t:f32) -> vec3f {
    return polar(a+0.3*sin(4.0*t+i),r*(0.12+0.85*t),0.03+0.07*sin(PI*t));
}
fn desert_pea(phase:f32) {
    let grey=mix(base(),ink(0x9fb09au),0.55);
    let count=count_at(n::COUNT);
    let red=Sway(0.0,0.0,accent());
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let r=sqrt((f32(i)+0.3)/f32(count));
        new_limb(runner(a,f32(i),r,0.0),runner(a,f32(i),r,1.0));
        begin_tube(8u,5u,mix(grey,ink(0xa56a52u),0.4),FRUIT);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,runner(a,f32(i),r,t),runner(a,f32(i),r,min(1.0,t+REACH))-runner(a,f32(i),r,max(0.0,t-REACH)),
                0.0085*(1.0-0.5*t));
        }
        for(var k=0u;k<8u;k++) {
            pinnate(runner(a,f32(i),r,0.12+0.125*f32(k)),a+2.5*f32(k),0.24,1.0+0.5*either_way(),0.085,0.019,grey,n::LEAFLET,
                Pinnate(5u,0.35,1.15,grey));
        }

        let foot=runner(a,f32(i),r,0.5+0.35*rand());
        var top=foot+polar(a+1.0,0.06,0.0);
        top.y=0.44+0.08*rand();
        new_limb(foot,top);
        petiole(foot,top,0.0085,mix(grey,ink(0x8a6a50u),0.3),0.02,0.62,6u,5u);
        for(var k=0u;k<6u;k++) {
            let q=a+f32(k)*TAU/6.0;
            let at=beyond(top,q,0.052,0.005-0.02*f32(k%2u));
            stem(top,at,0.0045,0.005,grey,4u);
            // The standard sweeps up to a point, and the keel is a long hanging beak.
            ray(at,q,0.2,2.6,0.034,accent(),0.03,n::STANDARD,red);
            ray(beyond(at,q,0.012,0.0),q,0.235,-3.1,0.026,accent(),-0.035,n::KEEL,red);
            for(var s=-1.0;s<=1.0;s+=2.0) {ray(beyond(at,q,0.01,0.0),q+0.55*s,0.1,-1.6,0.0125,accent(),-0.01,n::WING,STILL);}
            bulb(beyond(at,q,0.026,0.012),normalize(polar(q,0.35,1.0)),0.0235,0.031,ink(0x0d090cu),6u,9u,FRUIT,GLOSSY,
                ink(0x5a4a66u));
        }
    }
}

fn grow_garden() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    switch count_at(n::FORM) {
        case ROSE,PEONY,DAHLIA:{double_flowers(phase);}
        case MARIGOLD:{marigold(phase);}
        case TULIP:{tulip(phase);}
        case LAVENDER:{lavender(phase);}
        case GRASS_TREE:{grass_tree(phase);}
        case SALTBUSH:{saltbush(phase);}
        case DESERT_PEA:{desert_pea(phase);}
        default:{emu_bush(phase);}
    }
    end_layout();
}
