// Places herbs of New Zealand with long leaves and tall flowers: Mount Cook lily, Chatham
// Island forget-me-not, rengarenga, New Zealand iris, Ross lily, kakaha and golden speargrass.
// After ProcThreeTree 2.31.0, nature/new-zealand-alpine.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, around, state, STEP, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, flattened, power, count_at};
import package::flora_plan_herb::{ink, lit, back, polar, either_way, varied, new_limb, limbs, herb, closed_herb, Herb,
    Spot, spot, sheet, sheet_with, upright_sheet, Curve, LEAN, SPEAR, FLOWER_CORE, along, draw_stalk, petiole,
    sheathed, stem, ball, ball_as, hair, straight_hair, stamens, corolla, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_herb_shapes as f;
import package::flora_plan_values::lilies as n;

// Forms, in the order of plan-nz-herbs.mjs.
const LYALLII=0u;
const HORTENSIA=1u;
const CIRRATUM=2u;
const IXIOIDES=3u;
const ROSSII=4u;
const FRAGRANS=5u;
const AUREA=6u;

fn base() -> vec3f {return p.leaf_colour;}
fn accent() -> vec3f {return lit(p.tip_colour);}
fn count() -> u32 {return count_at(n::COUNT);}
fn width() -> f32 {return number(n::WIDTH);}

// Surfaces ----------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const DISH=170u;
const KEELED=171u;
const SPINE=172u;
const STARLET=173u;

fn lily_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case DISH:{return dish(q,at);}
        case KEELED:{return keeled(q,at);}
        case SPINE:{return spine(q,at);}
        default:{return starlet(q,at);}
    }
}

// A saucer leaf around the end of its stalk. a: that end, and its radius. b: the way it leans,
// and how deep it is. c: its upper side, and where its ripples start. d.x: its notch.
fn dish(q:Piece,at:Spot) -> Sample {
    let g=at.u%1.0*TAU;
    let t=at.t;
    let s=power(t,0.85);
    let vein=select(0.0,1.0,at.column%4u==0u);
    let behind=power(-cos(g),40.0);
    let reach=q.a.w*s*(1.0+0.22*cos(g))*(1.0-q.d.x*behind*t)*(1.0+select(0.014,-0.014,at.column%2u==1u)*power(t,6.0));
    let rise=q.a.w*(q.b.w*s*s+0.05*s*s*sin(3.0*g+q.c.w)+0.028*s*s*sin(5.0*g+2.0*q.c.w)
        -0.016*vein*(1.0-s)*s*4.0-0.12*power(1.0-s,6.0));
    let pos=q.a.xyz+q.b.xyz*(reach*cos(g))+cross(q.b.xyz,q.c.xyz)*(reach*sin(g))+q.c.xyz*rise;
    let pale=0.8*power(1.0-s,5.0)+0.3*vein*(1.0-s)+select(0.0,0.22,t==1.0);
    return Sample(pos,vec2f(at.u,t),mix(q.colour*(0.86+0.2*s),ink(0xc9dba0u),pale));
}

// One side of a long arching leaf with a keel. a: its foot and length. b: its direction, width
// and sway. c: its slope at the foot, and how much it bends. c.z: 1 for the silver underside.
fn keeled(q:Piece,at:Spot) -> Sample {
    let t=at.t;
    var out=0.0;
    var up=0.0;
    for(var k=0u;k<at.row;k++) {
        let g=q.c.x+q.c.y*power(f32(k)/15.0,1.9);
        out+=sin(g)*q.a.w/15.0;
        up+=cos(g)*q.a.w/15.0;
    }
    let tilt=q.c.x+q.c.y*power(t,1.9);
    let dir=polar(q.b.x,1.0,0.0);
    let side=polar(q.b.x+0.5*PI,1.0,0.0);
    let middle=q.a.xyz+dir*out+UP*up+side*(0.12*q.b.z*q.a.w*t*t);

    let x=2.0*at.u-1.0;
    let below=q.c.z>0.0;
    let rib=at.column==1u || at.column==5u;
    let half=q.b.y*min(1.0,0.7+2.4*t)*power(1.0-power((t-0.35)/0.65,1.9),0.9)+0.0006;
    let roll=q.b.z*t*t;
    let lift=half*(0.45*abs(x)+select(0.0,0.09,rib))-select(0.0,0.0022,below);
    let pos=middle+side*(half*x*cos(roll))-dir*(lift*cos(tilt))+UP*(lift*sin(tilt)+half*x*sin(roll));

    var c=q.colour*(0.84+0.24*sqrt(t));
    if !below {
        var pale=0.05;
        if rib {pale=0.4;}
        if at.column==3u {pale=0.3;}
        c=mix(c,ink(0xd5dcc4u),pale*(1.0-0.35*t)+0.55*max(0.0,1.0-7.0*t));
    }
    return Sample(pos,vec2f(at.u,t),c);
}

// A stiff pointed blade. a: its foot and length. b: its direction and width. c: the way across
// it, and how orange its tip is.
fn spine(q:Piece,at:Spot) -> Sample {
    let t=at.t;
    let x=2.0*at.u-1.0;
    let over=unit(cross(q.c.xyz,q.b.xyz));
    let half=q.b.w*(0.75+0.25*sin(PI*t))*select(1.0-0.45*t*t*t,0.04,t==1.0);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*t)+q.c.xyz*(half*x)+over*(half*0.55*abs(x)-0.03*q.a.w*t*t);
    let c=mix(q.colour*(0.78+0.32*t),ink(0xdd8a22u),q.c.w*(power(t,5.0)+0.28*abs(x)));
    return Sample(pos,vec2f(at.u,t),c);
}

// A small flower with six points. a: its foot. b: its axis, and the angle it is turned by. c:
// the middle of its rim.
fn starlet(q:Piece,at:Spot) -> Sample {
    let dir=around(q.b.xyz,(at.u%1.0)*TAU+q.b.w);
    if at.row==0u {return Sample(q.a.xyz+dir*0.0006,vec2f(at.u,0.0),q.tip*0.55);}
    let point=at.column%2u==0u;
    let pos=q.c.xyz+dir*select(0.0034,0.0082,point)+q.b.xyz*select(0.0,0.0022,point);
    return Sample(pos,vec2f(at.u,1.0),q.colour*select(0.8,1.12,point));
}

// Mount Cook lily ---------------------------------------------------------------------------

fn collar(at:vec3f,n:u32,size:f32,spin:f32) {
    for(var k=0u;k<n;k++) {
        upright_sheet(at,spin+f32(k)*TAU/f32(n),size,size*0.42,base(),0.9,1.6,f::COLLAR);
    }
}

fn buttercup(at:vec3f,axis:vec3f,r:f32) {
    let spin=rand()*TAU;
    let petals=9u+u32(floor(rand()*3.0));
    for(var k=0u;k<5u;k++) {
        sheet(at,around(axis,spin+f32(k)*TAU/5.0),axis,r*0.55,r*0.17,mix(base(),ink(0xdfe6b4u),0.5),1.3,1.7,f::SEPAL);
    }
    // Broad petals overlap in two rows, each with a cool back.
    for(var i=0u;i<petals;i++) {
        let a=spin+((f32(i)+0.2*either_way())*TAU)/f32(petals);
        let inner=f32(i%2u);
        let slope=1.12-0.2*inner;
        let foot=at+axis*(0.03*r*(1.0+inner));
        let long=r*select(1.04,0.94,i%2u==1u)*(0.96+0.08*rand());
        let end=slope+0.36+0.14*either_way();
        let twist=0.12*either_way();
        let dir=around(axis,a);
        sheet_with(foot,dir,axis,long,r*0.45,accent(),slope,end,f::CUP_PETAL,twist,0.0,vec3f(0.0));
        sheet_with(foot,dir,axis,long*0.995,r*0.45*0.99,back()*1.18,slope,end,f::CUP_PETAL_BACK,twist,0.0,vec3f(0.0));
    }
    ball(at+axis*(0.14*r),axis,r*0.17,r*0.2,ink(0x8fb338u),5u,8u,FRUIT);
    stamens(at+axis*(0.05*r),axis,46u,r*0.48,r*0.34,ink(0xfff27au)*1.9,ink(0xffe02au)*2.2,r*0.042,0.42);
}

fn lyallii(phase:f32) {
    let stalk=mix(base(),ink(0xa9c06au),0.5);
    for(var i=0u;i<count();i++) {
        let q=sqrt((f32(i)+0.4)/f32(count()));
        let a=phase+f32(i)*TURN;
        let r=width()*(0.72+0.42*rand())*(0.85+0.2*q);
        let foot=polar(a,0.09*q,0.0);
        let hub=polar(a,0.05+0.36*q,0.38-0.24*q+0.09*rand());
        new_limb(foot,hub);
        petiole(foot,hub,0.0065,stalk,0.1,0.7,6u,6u);

        // The dish faces up and outwards.
        let turn=a+0.7*either_way();
        let axis=normalize(polar(turn,0.35+0.75*q*rand()+0.1,1.0));
        let forward=flattened(polar(atan2(axis.z,axis.x),1.0,0.0),axis);
        let tint=varied(base(),0.22);
        let cup=0.26+0.24*rand();
        let sway=rand()*TAU;
        closed_herb(DISH,7u,48u,LEAF,Herb(vec4f(hub,r),vec4f(forward,cup),vec4f(axis,sway),
            vec4f(select(0.1,0.3,i%3u==0u),0.0,0.0,0.0),tint,vec3f(0.0),0.0));
    }

    // Every stem forks from a collar of bracts into stalks with a flower each.
    for(var i=0u;i<5u;i++) {
        let a=phase+0.6+f32(i)*TURN;
        let foot=polar(a,0.05,0.0);
        let top=polar(a,0.09+0.17*sqrt(f32(i)/5.0),0.66-0.055*f32(i));
        new_limb(foot,top);
        let path=petiole(foot,top,0.0085,stalk,0.02,0.7,8u,7u);
        collar(along(path,0.55),1u,0.11,a+1.0);
        collar(top,3u,0.075,a);
        let flowers=7u-i%2u;
        for(var k=0u;k<flowers;k++) {
            let g=a+0.4+f32(k)*TURN;
            let q=sqrt(f32(k)/f32(flowers));
            let end=top+polar(g,0.035+0.115*q,0.19-0.13*q+0.03*rand());
            let twig=petiole(top,end,0.0042,stalk,0.1,0.75,5u,5u);
            if k==2u {collar(along(twig,0.5),2u,0.035,g);}
            let axis=normalize(polar(g,0.35+0.75*q,1.0)+polar(1.2,0.35,0.0));
            if k+1u==flowers {
                ball(end,axis,0.012,0.014,mix(base(),ink(0xdfe6b4u),0.6),5u,8u,FRUIT);
                continue;
            }
            buttercup(end,axis,0.037+0.005*rand());
        }
    }
}

// Chatham Island forget-me-not --------------------------------------------------------------

fn hortensia(phase:f32) {
    let stalk=mix(base(),ink(0xb7c96bu),0.55);
    for(var i=0u;i<count();i++) {
        let q=sqrt((f32(i)+0.35)/f32(count()));
        let a=phase+f32(i)*TURN;
        let long=width()*(0.72+0.4*q+0.12*either_way());
        let foot=polar(a,0.05*q,0.0);
        let at=polar(a,0.05+0.2*q,0.31-0.18*q+0.05*rand());
        new_limb(foot,at);
        sheathed(foot,at,0.011,stalk,0.12,0.7,6u,7u,0.5);
        let slope=0.55+0.6*q+0.15*either_way();
        let dir=polar(a+0.25*either_way(),1.0,0.0);
        sheet_with(at,dir,UP,long,long*0.53,base(),slope,slope+1.05,f::RIBBED_LEAF,0.25*either_way(),0.0,stalk);
    }

    let blue=accent();
    let pale=ink(0xf0f4ffu);
    for(var i=0u;i<6u;i++) {
        let a=phase+1.0+f32(i)*TURN;
        let q=sqrt((f32(i)+0.2)/6.0);
        let foot=polar(a,0.03,0.0);
        let top=polar(a,0.04+0.2*q,0.47-0.09*q+0.04*rand());
        new_limb(foot,top);
        let path=petiole(foot,top,0.009,stalk,0.03,0.62,7u,7u);
        for(var k=0u;k<3u;k++) {
            upright_sheet(along(path,0.75+0.08*f32(k)),a+1.0+f32(k)*TURN,0.1,0.03,base(),0.8,1.5,f::BRACT_FULL);
        }

        // A round head of flowers and a few buds.
        let axis=normalize(polar(a,0.45*q+0.1,1.0));
        let r=0.053+0.01*rand();
        let heart=top+axis*0.028;
        for(var k=0u;k<58u;k++) {
            let z=1.0-1.32*(f32(k)+0.5)/58.0;
            let dir=normalize(around(axis,f32(k)*TURN)*sqrt(max(0.0,1.0-z*z))+axis*z);
            let at=heart+dir*(r*(0.94+0.13*rand()));
            if k%2u==0u {straight_hair(top+axis*0.012,at-dir*0.004,0.0032,stalk,0.3,BARK);}
            if k%13u==6u {
                ball(at,dir,0.0036,0.0046,mix(blue,stalk,0.4),3u,5u,FRUIT);
                continue;
            }
            let face=normalize(dir+around(axis,f32(k))*0.12);
            let size=0.0106+0.0016*rand();
            let middle=mix(blue,pale,0.12)*(0.95+0.35*rand());
            corolla(at,face,size,0u,ink(0x2a2468u),middle,mix(blue,pale,0.86));
            ball(at+dir*0.001,dir,0.0014,0.0014,ink(0xffe9a0u),2u,4u,FRUIT);
        }
    }
}

// Rengarenga --------------------------------------------------------------------------------

fn lily_star(at:vec3f,axis:vec3f,r:f32) {
    let spin=rand()*TAU;
    for(var i=0u;i<6u;i++) {
        sheet(at,around(axis,spin+f32(i)*TAU/6.0),axis,r,r*select(0.17,0.27,i%2u==1u),accent(),0.95,1.95,f::TEPAL);
    }
    // Woolly filaments are purple below and yellow towards the anther.
    for(var i=0u;i<6u;i++) {
        let dir=around(axis,spin+((f32(i)+0.5)*TAU)/6.0);
        straight_hair(at+dir*(r*0.1),filament(at,axis,dir,r,0.5),r*0.075,ink(0xa988b8u),0.0,BARK);
        straight_hair(filament(at,axis,dir,r,0.45),filament(at,axis,dir,r,0.95),r*0.17,ink(0xf8b714u),0.4,BARK);
    }
}
fn filament(at:vec3f,axis:vec3f,dir:vec3f,r:f32,t:f32) -> vec3f {
    return at+axis*(r*0.85*t)+dir*(r*(0.1+0.16*sin(PI*t)));
}

fn cirratum(phase:f32) {
    let stalk=mix(base(),ink(0xa5b66au),0.4);
    let dusk=ink(0x8a5d6eu);
    for(var i=0u;i<count();i++) {
        let k=i%5u;
        let crown=polar(phase+f32(k)*TURN,select(0.0,0.13,k>0u),0.0);
        let a=phase+f32(k)+f32(i/5u)*TURN;
        let inner=f32(i)/f32(count());
        let long=0.55*(0.72+0.4*rand())*(1.0-0.25*inner);
        let slope=0.75-0.55*inner+0.12*either_way();
        let foot=crown+polar(a,0.012,0.0);
        let w=width()*(0.85+0.3*rand());
        let end=slope+1.25+0.35*rand();
        let twist=0.35*either_way();
        new_limb(foot,foot+polar(a,0.5*long,0.5*long));
        sheet_with(foot,polar(a,1.0,0.0),UP,long,w,base(),slope,end,f::STRAP,twist,0.08*either_way(),vec3f(0.0));
    }

    for(var i=0u;i<4u;i++) {
        let a=phase+0.8+f32(i)*TURN;
        let foot=polar(phase+f32(i)*TURN,select(0.0,0.11,i>0u),0.0)+polar(a,0.01,0.0);
        let h=0.88-0.07*f32(i);
        let path=Curve(LEAN,vec4f(foot,0.0052),vec4f(0.0,h,0.0,0.0),vec4f(polar(a,0.13,0.0),0.0),
            vec4f(0.0018/0.0052,0.0,0.0,0.0));
        new_limb(foot,along(path,1.0));
        draw_stalk(path,stalk,11u,6u,BARK);
        for(var k=0u;k<14u;k++) {
            let t=0.45+0.53*(f32(k)/13.0);
            let g=a+f32(k)*TURN;
            let long=0.19*(1.25-t)*1.6;
            let at=along(path,t);
            let twig=petiole_of(at,at+polar(g,long,long*0.75),0.0021,0.0009,0.18*long);
            draw_stalk(twig,mix(stalk,dusk,0.35),4u,4u,BARK);
            upright_sheet(at,g,0.05*(1.4-t),0.005,stalk,0.4,1.0,f::BRACT);
            let flowers=7u+u32(floor((1.0-t)*6.0+0.5));
            for(var j=0u;j<flowers;j++) {
                let s=0.3+0.7*f32(j+1u)/f32(flowers);
                let root=along(twig,s);
                let b=g+select(-1.0,1.0,j%2u==1u)*(0.7+0.5*rand());
                let hang=0.014+0.014*rand();
                let tip=root+polar(b,hang,-0.4*hang);
                hair(root,mix(root,tip,0.5)+UP*(0.35*hang),tip,0.0016,dusk,2u,0.2,BARK);
                let axis=normalize(polar(b,0.7,-0.62+0.3*either_way()));
                if (j+k)%5u>1u {
                    let r=0.0105+0.004*rand();
                    ball_as(tip+axis*(r*0.9),axis,0.0034,r,accent(),5u,6u,PETAL,f::LILY_BUD,dusk);
                } else {
                    lily_star(tip,axis,0.0215);
                }
            }
        }
    }
}
// A stalk from `a` to `b` whose radius runs from `r` to `s`, with its middle raised by `lift`.
fn petiole_of(a:vec3f,b:vec3f,r:f32,s:f32,lift:f32) -> Curve {
    return Curve(0u,vec4f(a,r),vec4f(b-a,lift),vec4f(0.0),vec4f(s/r,0.0,0.0,0.0));
}

// New Zealand iris --------------------------------------------------------------------------

fn iris_flower(tip:vec3f,axis:vec3f) {
    let r=0.0125;
    let spin=rand()*TAU;
    for(var e=0u;e<6u;e++) {
        let big=e%2u==0u;
        let colour=select(mix(accent(),ink(0xdc8a2cu),0.3),accent(),big);
        sheet(tip+axis*0.001,around(axis,spin+f32(e)*TAU/6.0),axis,r*select(0.5,1.0,big),r*select(0.12,0.46,big),colour,
            1.05,1.35,select(f::IRIS_SEPAL,f::IRIS_PETAL,big));
    }
    stamens(tip,axis,3u,r*0.3,r*0.42,vec3f(1.0),ink(0xf6b81du),r*0.06,0.2);
}

fn ixioides(phase:f32) {
    let amber=ink(0xdc8a2cu);
    let wood=ink(0x8a4a2cu);
    for(var i=0u;i<count();i++) {
        let q=sqrt((f32(i)+0.3)/f32(count()));
        let a=phase+f32(i)*TURN;
        let long=0.42*(0.7+0.42*rand());
        let slope=0.08+0.5*q+0.1*either_way();
        let warm=power(rand(),1.6);
        let foot=polar(a,0.07*q,0.0);
        let w=width()*(0.8+0.4*rand());
        let end=slope+0.35+0.75*rand()*q;
        new_limb(foot,foot+polar(a,long*sin(slope),long*cos(slope)));
        sheet_with(foot,polar(a,1.0,0.0),UP,long,w,base(),slope,end,f::AMBER_BLADE,0.5*either_way(),0.0,vec3f(warm,0.0,0.0));
    }

    for(var i=0u;i<7u;i++) {
        let a=phase+1.0+f32(i)*TURN;
        let h=0.44-0.022*f32(i);
        let foot=polar(a,0.03,0.0);
        let path=Curve(LEAN,vec4f(foot,0.0028),vec4f(0.0,h,0.0,0.0),vec4f(polar(a,0.13,0.0),0.0),vec4f(0.5,0.0,0.0,0.0));
        new_limb(foot,along(path,1.0));
        draw_stalk(path,mix(base(),wood,0.6),8u,5u,BARK);
        for(var k=0u;k<6u;k++) {
            let at=along(path,0.52+0.095*f32(k));
            let g=a+f32(k)*TURN;
            upright_sheet(at,g,0.035,0.004,amber,0.3,0.8,f::BRACT);
            for(var j=0u;j<3u;j++) {
                let b=g+(f32(j)-1.0)*0.9;
                let reach=0.028+0.016*rand();
                let tip=at+polar(b,reach,0.018+0.02*rand());
                stem(at,tip,0.0009,0.0008,wood,3u);
                let axis=normalize(polar(b,0.8,0.75));
                if i%3u==2u && k<4u {
                    ball_as(tip+axis*0.0055,axis,0.0062,0.0066,ink(0xf2a423u),5u,9u,FRUIT,f::CAPSULE,vec3f(0.0));
                    ball(tip+axis*0.012,axis,0.0018,0.0014,wood,2u,5u,FRUIT);
                } else if j==1u && k<5u {
                    ball(tip+axis*0.004,axis,0.003,0.0052,mix(accent(),base(),0.25),4u,6u,FRUIT);
                } else {
                    iris_flower(tip,axis);
                }
            }
        }
    }
}

// Ross lily ---------------------------------------------------------------------------------

fn rossii(phase:f32) {
    let stalk=mix(base(),ink(0xa9c45cu),0.45);
    for(var i=0u;i<count();i++) {
        let k=i%4u;
        let crown=polar(phase+f32(k)*TURN,select(0.0,0.12,k>0u),0.0);
        let a=phase+f32(k)+f32(i/4u)*TURN;
        let q=1.0-f32(i)/f32(count());
        let slope=0.22+0.62*q+0.08*either_way();
        let foot=crown+polar(a,0.018,0.0);
        let long=0.43*(0.75+0.35*rand());
        let w=width()*(0.85+0.3*rand());
        let end=slope+1.15+0.65*rand()+0.3*(1.0-q);
        new_limb(foot,foot+polar(a,long*sin(slope),long*cos(slope)));
        sheet_with(foot,polar(a,1.0,0.0),UP,long,w,base(),slope,end,f::GROOVED_STRAP,0.3*either_way(),0.0,vec3f(0.0));
    }

    for(var i=0u;i<10u;i++) {
        let crown=polar(phase+f32(i%4u)*TURN,select(0.0,0.12,i%4u>0u),0.0);
        let a=phase+0.5+f32(i)*TURN;
        let h=0.25+0.1*rand();
        let foot=crown+polar(a,0.015,0.0);
        let top=crown+polar(a,0.06+0.1*rand(),h);
        new_limb(foot,top);
        petiole(foot,top,0.0085,stalk,0.01,0.9,5u,8u);
        flower_column(top,normalize(top-foot));
    }
}

fn flower_column(top:vec3f,axis:vec3f) {
    let long=0.085+0.045*rand();
    let r=0.026+0.005*rand();
    draw_stalk(Curve(FLOWER_CORE,vec4f(top,r*0.72),vec4f(axis*long,0.0),vec4f(0.0),vec4f(1.0,0.0,0.0,0.0)),
        accent()*0.62,7u,9u,BARK);
    for(var k=0u;k<170u;k++) {
        let t=(f32(k)+0.5)/170.0;
        let w=min(1.0,0.6+5.0*t)*sqrt(max(0.0,1.0-power(t,3.4)));
        let out=around(axis,f32(k)*TURN);
        let dir=normalize(out+axis*(0.15+1.7*power(t,7.0)));
        let at=top+axis*(long*t)+out*(r*0.7*w);
        let gold=mix(accent(),ink(0xffd32eu),0.7*rand());
        let tint=gold*(0.92+0.2*rand());
        if t>0.86 {
            ball(at+dir*0.003,dir,0.0027,0.0042,mix(tint,ink(0xb8b534u),0.5),3u,5u,PETAL);
            continue;
        }
        closed_herb(STARLET,1u,12u,PETAL,Herb(vec4f(at,0.0),vec4f(dir,f32(k)),vec4f(at+dir*(0.004+0.004*w),0.0),vec4f(0.0),
            tint,accent(),0.0));
        for(var j=0u;j<3u;j++) {
            let foot=at+dir*0.003;
            straight_hair(foot,foot+dir*0.0105+around(dir,f32(j)*2.1+f32(k))*0.0045,0.0017,ink(0xffdc3cu),0.0,PETAL);
        }
    }
}

// Kakaha ------------------------------------------------------------------------------------

fn fragrans(phase:f32) {
    let silver=ink(0xd5dcc4u);
    for(var i=0u;i<count();i++) {
        let q=(f32(i)+0.5)/f32(count());
        let a=phase+f32(i)*TURN;
        let long=2.05*(0.7+0.32*rand())*(1.0-0.2*(1.0-q)*(1.0-q));
        let slope=0.03+0.4*q+0.05*either_way();
        let bend=1.3+1.05*rand()*(0.6+0.4*q);
        let sway=0.35*either_way();
        let w=width()*(0.8+0.3*rand());
        let tint=varied(base(),0.2);
        let foot=polar(a,0.085*sqrt(q),0.0);
        new_limb(foot,foot+polar(a,0.2*long,0.5*long));
        for(var below=0u;below<2u;below++) {
            herb(KEELED,15u,6u,LEAF,Herb(vec4f(foot,long),vec4f(a,w,sway,0.0),vec4f(slope,bend,f32(below),0.0),vec4f(0.0),
                select(tint,ink(0xb2dcc4u)*1.3,below==1u),vec3f(0.0),0.0));
        }
    }

    for(var i=0u;i<4u;i++) {
        let a=phase+0.4+f32(i)*TAU/4.0;
        let foot=polar(a,0.05,0.0);
        let top=polar(a,0.44,0.74);
        new_limb(foot,top);
        let path=petiole(foot,top,0.013,mix(base(),silver,0.5),0.05,0.62,7u,7u);
        for(var k=0u;k<9u;k++) {
            let at=along(path,0.5+0.06*f32(k));
            let long=0.21-0.012*f32(k);
            let end=at+polar(a+f32(k)*TURN,long*0.75,long*0.75);
            stem(at,end,0.0034,0.0022,mix(base(),silver,0.35),5u);
            for(var j=0u;j<17u;j++) {
                let dir=normalize(polar(f32(j)*TURN,1.0,0.4));
                let berry=mix(at,end,0.16+0.86*f32(j)/17.0)+dir*0.0125;
                var colour=ink(0x3f5a2au);
                if (j*7u+k*3u)%10u<7u {colour=varied(accent(),0.3);}
                ball(berry,dir,0.0095,0.0098,colour,4u,6u,FRUIT);
            }
        }
    }
}

// Golden speargrass -------------------------------------------------------------------------

fn spear(at:vec3f,dir:vec3f,long:f32,w:f32,colour:vec3f,tipped:f32,side:vec3f) {
    herb(SPINE,4u,2u,LEAF,Herb(vec4f(at,long),vec4f(dir,w),vec4f(unit(side),tipped),vec4f(0.0),colour,vec3f(0.0),0.0));
}

fn aurea(phase:f32) {
    let amber=ink(0xdd8a22u);
    for(var i=0u;i<count();i++) {
        let q=(f32(i)+0.5)/f32(count());
        let a=phase+f32(i)*TURN;
        let tilt=1.53*power(q,0.62)+0.07*either_way();
        let dir=polar(a,sin(tilt),cos(tilt));
        let foot=polar(a,0.05*sqrt(q),0.09*(1.0-q)+0.03);
        let long=0.5*(0.8+0.3*rand());
        let green=varied(base(),0.4);
        let dry=rand();
        let tint=mix(green,ink(0xb99a35u),0.35*dry*dry);
        let side=normalize(cross(dir,polar(a,0.2,1.0)));
        let fork=0.36+0.08*rand();
        new_limb(foot,foot+dir*long);
        spear(foot,dir,long,width(),tint,0.65,side);
        // The leaf is divided once, into stiff pairs that point forward.
        for(var k=0u;k<2u;k++) {
            for(var s=-1.0;s<=1.0;s+=2.0) {
                let at=foot+dir*(long*(fork+0.2*f32(k)));
                let out=normalize(dir+side*(s*(0.3-0.06*f32(k))));
                spear(at,out,long*(0.62-0.2*f32(k))*(0.9+0.2*rand()),width()*0.85,tint,0.65,side-dir*dot(side,dir));
            }
        }
    }

    for(var i=0u;i<3u;i++) {
        let a=phase+0.7+f32(i)*TAU/3.0;
        let h=1.05-0.14*f32(i);
        let path=Curve(SPEAR,vec4f(polar(a,0.015,0.05),0.017),vec4f(polar(a,1.0,0.0),0.0),
            vec4f(0.13+0.1*f32(i),h,0.0,0.0),vec4f(0.28,0.0,0.0,0.0));
        new_limb(path.a.xyz,along(path,1.0));
        draw_stalk(path,mix(accent(),ink(0xe0b24au),0.4),10u,8u,BARK);
        for(var k=0u;k<46u;k++) {
            let t=0.33+0.66*f32(k)/46.0;
            let at=along(path,t);
            let g=a+f32(k)*TURN;
            let fat=(1.0-0.72*power((t-0.33)/0.67,1.6))*min(1.0,0.5+6.0*(t-0.33));
            let dir=normalize(polar(g,1.0,0.75+0.5*t));
            spear(at,dir,0.065+0.115*fat,0.0044,mix(accent(),ink(0xd9b856u),0.5*rand()),0.7,cross(dir,UP));
            for(var s=-1.0;s<=1.0;s+=2.0) {
                let out=normalize(dir+polar(g+0.5*PI,0.45*s,0.0));
                spear(at+dir*0.012,out,0.045+0.07*fat,0.003,mix(accent(),amber,0.4),0.7,cross(out,UP));
            }
            // Small round umbels crowd above every spiny bract.
            for(var j=0u;j<9u;j++) {
                let w=g+0.32*(f32(j)-4.0);
                let reach=0.014+0.046*fat*(0.35+0.75*rand());
                let c=at+polar(w,reach,0.024*rand());
                if j%4u==0u {straight_hair(at,c,0.0024,accent(),0.2,BARK);}
                let r=(0.0052+0.0042*fat)*(0.75+0.5*rand());
                let gold=mix(accent(),ink(0xf3dfa0u),0.75*rand());
                let dark=rand();
                ball_as(c,normalize(polar(w,1.0,0.6)),r,r*0.8,mix(gold,ink(0x7a4a26u),0.3*dark*dark),3u,5u,FRUIT,
                    f::DARK_BASE,vec3f(0.0));
            }
        }
    }
}

fn grow_lilies() {
    begin_layout();
    let phase=rand()*TAU;
    switch count_at(n::FORM) {
        case LYALLII:{lyallii(phase);}
        case HORTENSIA:{hortensia(phase);}
        case CIRRATUM:{cirratum(phase);}
        case IXIOIDES:{ixioides(phase);}
        case ROSSII:{rossii(phase);}
        case FRAGRANS:{fragrans(phase);}
        default:{aurea(phase);}
    }
    end_layout();
}
