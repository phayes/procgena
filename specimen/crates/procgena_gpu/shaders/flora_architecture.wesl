// Crown envelopes and branch/shoot equations from TreeGen grow.js.
// Crown shape and the blade donor are intentionally independent.
import package::flora_common::{p, PI, signed, rng, radial};
import package::flora_form::curve;

// Values of `Wood::limp`, for conifers whose sprays hang in a way of their own. `hanging_sprays`
// in `flora/woody.rs` picks them.
const RIMU:u32=1u;
const REDCEDAR:u32=2u;
const NOOTKA:u32=3u;

fn branch_reach(u:f32,tier:f32,angle:f32)->f32 {
    let w=p.s;
    let f=1.0-u;
    let s=sin(PI*u);
    var r=pow(f,0.47)*(0.84+0.27*s);
    if p.fir!=0u {r=pow(f,0.82);}
    if w.grandidier!=0u {r=1.0-0.57*u;}
    if w.pohutukawa+w.palo+w.silk>0u {r=1.06-0.74*u;}
    if w.high_crown!=0u {r=1.07-0.76*u;}
    if w.guanacaste!=0u {r=1.18-0.77*u;}
    if w.bristle!=0u {r=(0.69+0.33*s)*(1.0-0.4*u);}
    if w.swiss!=0u {r=(0.87+0.26*s)*pow(f,0.52);}
    if w.patula!=0u {r=(0.88+0.22*s)*pow(f,0.64)*(0.88+0.17*sin(37.0*u));}
    if w.mountain+w.andean+w.argan>0u {r=1.1-0.71*u;}
    if w.apple+w.rhodo>0u {r=(0.76+0.47*s)*(1.0-0.44*u);}
    if w.orange!=0u {r=0.43+0.69*pow(sin(PI*(0.062+0.934*u)),0.73);}
    if w.sea_grape+w.ghaf>0u {r=1.16-0.76*u;}
    if w.alder!=0u {r=0.68*pow(f,0.48);}
    if w.jack!=0u {r=pow(f,0.42);}
    if w.birch!=0u {r=pow(f,0.52)*(0.57+0.28*s);}
    if w.silver!=0u {r=pow(f,0.47)*(0.68+0.45*s);}
    if w.tulip!=0u {r=pow(f,0.43)*(0.64+0.43*s);}
    if w.oak!=0u {r=pow(f,0.43)*(0.99+0.195*s);}
    if w.cypress!=0u {r=(0.966+0.079*s)*pow(f,0.31);}
    if w.yew!=0u {r=(1.039+0.29*s)*pow(1.0-u*u,0.39);}
    if w.yellowwood!=0u {r=0.85+0.28*s-0.43*u;}
    if w.kauri!=0u {r=0.91+0.23*s-0.56*u;}
    if w.umbrella!=0u {r=1.0-0.47*u;}
    if w.willow!=0u && w.ghaf==0u {r=1.0-0.58*u;}
    if w.cedar!=0u {r=pow(f,0.65);}
    if w.gum!=0u {r=pow(f,0.31);}
    if w.baobab!=0u {r=0.86-0.54*u;}
    if w.olive!=0u {r=0.9-0.55*u;}
    if w.poinciana+w.banyan>0u {r=1.0-0.74*u;}
    if w.redwood!=0u {r=pow(f,0.59)*(0.81+0.29*s);}
    if w.ginkgo!=0u {r=(0.65+0.41*s)*pow(f,0.52);}
    if w.bald!=0u {r=pow(f,0.7);}
    if w.sweetgum!=0u {r=pow(f,0.75);}
    if w.magnolia!=0u {r=pow(f,0.5)*(0.99+0.15*s);}
    if w.fig+w.cork+w.floss>0u {r=1.06-0.68*u;}
    if w.black_pine!=0u {r=pow(f,0.29);}
    if w.white_pine!=0u {r=pow(f,0.52);}
    if w.deodar!=0u {r=pow(f,0.74);}
    if w.stone!=0u {r=1.04-0.71*u;}
    if w.rainbow!=0u {r=pow(f,0.39)*(0.89+0.28*s);}
    if w.aspen!=0u {r=(0.88+0.55*s)*pow(f,0.43);}
    if w.kapok!=0u {r=1.17-0.91*tier;}
    if w.mangrove+w.redbud+w.chain>0u {r=0.98-0.64*u;}
    if w.larch!=0u {r=pow(f,select(0.67,0.79,w.tamarack!=0u));}
    if w.beech!=0u {r=0.58+0.49*sin(PI*(u+0.05))-0.39*u;}
    if w.mango!=0u {r=(0.98+0.22*s)*(1.0-0.57*u);}
    if w.tupelo!=0u {r=pow(f,0.61)*(0.79+0.41*s);}
    if w.tawa!=0u {r=0.37+0.67*pow(sin(PI*(0.1+0.89*u)),0.68);}
    if w.envelope!=0u {r=curve(w.widths,u);}
    if w.cherry!=0u {r*=0.94+0.32*sin(3.0*angle+7.0*u);}
    if w.river!=0u {r*=0.76;}
    return r*(w.lower+(w.upper-w.lower)*u);
}

fn branch_rise(y:f32,u:f32,tier:f32,a:f32,reach:f32,state:ptr<function,u32>)->f32 {
    let w=p.s;
    let h=p.height;
    let l=p.lift;
    let jitter=signed(state);
    var r=(h-y)*(l*(0.71+0.27*u)+0.15*u+0.115*jitter);
    if p.fir+w.cedar>0u {r=h*(0.025+(l-0.14)*0.16+0.022*jitter);}
    if w.grandidier!=0u {r=(h*(0.88+0.053*u)-y)*(0.7+l+0.21*signed(state));}
    if w.pohutukawa+w.palo>0u {r=(h-y)*(l*(0.52+0.76*u)+0.15*signed(state));}
    if w.silk!=0u {r=(h*(0.63+u*0.19)-y)*(0.51+l+0.12*signed(state));}
    if w.kauri+w.high_crown>0u {r=(h*(0.73+0.14*u)-y)*(0.47+l)+h*signed(state)*0.05;}
    if w.guanacaste!=0u {r=(h*(0.58+0.21*u)-y)*(0.46+l+0.1*signed(state));}
    if w.swiss+w.patula>0u {r=h*(0.042+l*0.22+0.02*signed(state));}
    if w.bristle!=0u {r*=0.67+0.52*signed(state);}
    if w.orange+w.apple+w.argan+w.rhodo+w.sea_grape>0u {r=(h*(0.73+0.26*u)-y)*(0.26+0.5*l+0.095*signed(state));}
    if w.orange!=0u {r=h*(0.04+0.12*u+0.04*signed(state));}
    if w.ghaf!=0u {r=(h*0.9-y)*(0.63+l*0.53+0.09*signed(state));}
    if w.jack!=0u {r*=0.74+0.42*signed(state);}
    if w.oak!=0u {r=(h-y)*(l*(0.26+0.92*u)+0.1*signed(state));}
    if w.cypress!=0u {r=h*(1.0-u)*l*0.119;}
    if w.yew!=0u {r=h*(0.19+l*0.29+0.39*u)*(1.0-0.92*u);}
    if w.yellowwood!=0u {r=(h*(0.671+0.26*u)-y)*(l+0.31)+0.037*h*signed(state);}
    if w.umbrella!=0u {r=(h*0.886-y)*(0.96+0.1*signed(state))*l*1.85;}
    if w.baobab+w.olive>0u {r=(h-y)*(l*(0.51+u*0.78)+0.2*signed(state));}
    if w.poinciana+w.banyan>0u {r=(h*(select(0.62,0.44,w.banyan!=0u)+u*0.29)-y)*(0.47+l+0.09*signed(state));}
    if w.redwood+w.bald>0u {r=h*(0.021+(l-0.23)*0.19+0.02*signed(state)+0.038*pow(u,18.0));}
    if w.fig+w.cork+w.floss>0u {r=(h-y)*(l*(0.52+0.72*u)+0.17*signed(state));}
    if w.cork+w.olive+w.palo+w.argan>0u {r+=(h-y)*(0.125*(1.0-u)+0.068*sin(a*3.0));}
    if w.white_pine+w.black_pine+w.deodar>0u {r=h*(0.026+0.18*(l-0.31)+0.043*signed(state));}
    if w.stone!=0u {r=(h*(0.77+u*0.15)-y)*(l+0.46);}
    if w.kapok!=0u {r=h*(0.05+0.08*tier+0.21*(l-0.53)+0.04*signed(state));}
    if w.larch!=0u {r=h*(0.021+0.17*(l-0.25)+0.024*signed(state)+0.026*u);}
    if w.dawn!=0u {r=h*(0.034+0.16*(l-0.4)+0.041*u+0.012*signed(state));}
    if w.giant!=0u {r=h*(0.007+0.17*(l-0.34)+0.097*u+0.014*signed(state));}
    if w.mangrove+w.redbud+w.chain>0u {r=(h-y)*(l*(0.66+0.51*u)+0.13*signed(state));}
    if w.babul!=0u {r=(h*(0.405+0.56*u+signed(state)*0.043)-y)*(0.68+l);}
    if w.jujube!=0u {r=(h*(0.34+0.6*u+signed(state)*0.087)-y)*(0.57+l);}
    if w.andean_oak!=0u {r=(h*(0.186+0.72*u+0.058*signed(state))-y)*(0.43+l);}
    if w.silver!=0u {r=(h-y)*(l*(0.54+0.36*u)+0.145*signed(state));}
    if w.birch!=0u {r=(h-y)*(l*(0.39+0.35*u)+0.077*signed(state));}
    if w.aspen!=0u {r=(h-y)*(0.38*l+0.22*u+0.086*signed(state));}
    if w.ginkgo!=0u {r=(h-y)*(0.41*l+0.047*signed(state)+0.29*u);}
    if w.quadrijuga!=0u {r=(h*(0.64+0.29*u+0.105*signed(state))-y)*(0.47+l);}
    return r-reach*w.lower_drop*(1.0-u)*(1.0-u);
}

fn branch_arch(u:f32,state:ptr<function,u32>)->f32 {
    let w=p.s;
    if w.arms>0u {
        if w.gum_crown!=0u {return 0.062+0.027*signed(state)-0.021*w.bend;}
        return w.bend*(0.112*signed(state)+select(-0.026,0.073,w.fill!=0u));
    }
    if w.silver!=0u {return 0.13+0.16*(1.0-u)*p.droop;}
    if w.ginkgo!=0u {return -0.093*(1.0-u);}
    if w.envelope!=0u {return w.arch*(1.0-0.55*u)+0.027*signed(state);}
    if w.stone+w.kapok+w.larch+w.patula>0u {return -0.12;}
    if w.chain!=0u {return 0.18;}
    if p.fir+w.redwood>0u {return -0.09;}
    if w.willow!=0u {return select(0.24,0.145,w.ghaf!=0u);}
    if w.umbrella!=0u {return 0.11;}
    return select(0.0,0.094-0.123*u,w.oak!=0u)-0.012+0.087*signed(state);
}

// How far fork `f` of `forks` rises. Set `flatter` for the limb that ends a tree's first
// stem, whose forks would tower over the crown.
fn fork_lift(u:f32,v:f32,a:f32,f:u32,forks:u32,ext:f32,y:f32,edge:f32,flatter:bool,state:ptr<function,u32>)->f32 {
    let w=p.s;
    let h=p.height;
    let jitter=signed(state);
    var d=ext*select(0.47+p.lift*0.55+jitter*0.52,0.1+jitter*0.18,p.fir!=0u);
    d*=w.fork_lift*(w.fork+(1.0-w.fork)*u*v);
    if flatter {d*=0.5;}
    if w.dome>0.0 {d*=select(1.0-0.55*w.dome*(1.0-u),0.4,w.flat>0.0);}
    // Beeches hold their leaves in level plates with open air between them.
    if w.plates>0.0 {d=ext*(w.plates*(0.5+signed(state))+0.9*pow(u,5.0));}
    if w.silver!=0u {d*=0.89-0.81*v*p.droop;}
    if w.aspen+w.birch>0u {d*=0.69;}
    if w.mountain!=0u {d*=0.57+0.36*v;}
    if w.ginkgo!=0u {d*=0.37+0.71*v;}
    if w.yellowwood!=0u {d*=0.68+0.26*v;}
    if w.yew!=0u {d=h*(0.714-0.344*v+0.242*u+0.045*signed(state))-y;}
    if p.native_fir!=0u && p.fir!=0u {d+=ext*(0.26*v-0.26+0.24*sin(8.0*f32(f)+a*1.43));}
    if w.oak!=0u {d=ext*(0.15+0.68*u+0.54*signed(state)*0.95+0.17*sin(v*PI));}
    if w.layered+w.redwood+w.bald+w.larch+w.swiss+w.patula>0u {d*=0.29;}
    if w.larch!=0u {d+=ext*(0.15*u-0.24*p.droop*(1.0-v));}
    if w.giant!=0u {d+=ext*(0.32*v-0.19*(1.0-u));}
    if w.silk!=0u {d=h*(0.72+u*0.18+0.031*signed(state))-y;}
    if w.grandidier!=0u {d=h*(0.916+0.046*u+0.031*signed(state))-y;}
    if w.kauri+w.high_crown+w.guanacaste>0u {
        d=h*(select(0.81,0.7,w.guanacaste!=0u)+u*select(0.115,0.19,w.guanacaste!=0u)+0.05*signed(state))-y;
        if w.kauri!=0u {d+=h*(0.136*u-0.119*v-0.024);}
    }
    if w.stone!=0u {d=h*(0.83+0.13*u+0.032*signed(state))-y;}
    if w.kapok!=0u {d=h*(0.072+0.041*signed(state));}
    if w.poinciana+w.banyan>0u {d=h*(select(0.69,0.57,w.banyan!=0u)+u*0.23+0.037*signed(state))-y;}
    if w.baobab!=0u {d*=1.37;}
    if w.umbrella!=0u {d=h*(0.93+0.026*signed(state))-y;}
    if w.willow!=0u {d=ext*(0.33+signed(state)*0.54);}
    // Alternate forks of a gum arch over or sag below the limb, which gives each leafy
    // cluster depth.
    if w.gum_crown!=0u {
        d=ext*(0.3+0.6*p.lift+0.42*signed(state)+select(select(-0.5,0.42,f%2u==1u),0.1,f+1u==forks));
    }
    else if w.arms!=0u {d=ext*(0.68+0.63*p.lift+0.65*signed(state)-edge*(0.47+0.41*v));}
    return d;
}

// Direction and length of a leafy shoot. `scale` shortens the shoots of a crown that
// narrows to a point.
fn shoot_step(u:f32,v:f32,q:f32,a:f32,lateral:f32,ext:f32,y:f32,scale:f32,state:ptr<function,u32>)->vec3f {
    let w=p.s;
    var len=(0.029*lateral+0.28*ext);
    let jitter=signed(state);
    len*=1.0+0.42*jitter;
    if p.fir!=0u {len*=0.18+0.69*(1.0-u);}
    else if w.cypress!=0u {len*=0.44;}
    else if w.redwood+w.bald+w.larch>0u {len*=0.21+0.71*(1.0-u);}
    else {len*=scale;}
    if w.gum_crown!=0u {len=min(0.3+0.032*p.height,0.16+0.42*ext)*(0.82+0.33*jitter);}
    var d=radial(a)*(len*select(1.0,0.56,p.narrow!=0u));
    d.y=len*(0.48+0.8*signed(state)-p.droop*1.8)*select(1.0,0.38,w.layered+w.umbrella>0u);
    if p.native_fir!=0u {d.y=d.y*0.73+len*(0.21*q-select(0.19,0.0,w.pine!=0u));}
    if p.native_fir!=0u {
        // Limp sprays that hang from the boughs.
        if w.limp==RIMU {d*=0.62;d.y=-len*p.droop*(0.72+0.83*q+0.32*v);}
        if w.limp==REDCEDAR {d.y-=len*p.droop*(0.87-0.54*v);}
        if w.limp==NOOTKA {d*=0.7;d.y=-len*(0.9+0.5*v);}
    }
    if w.patula!=0u {d.y=-p.height*p.droop*(0.026+0.134*rng(state))*(1.0-0.77*u);}
    if w.norway!=0u {d.y-=len*(0.77-0.61*v);}
    if w.deodar!=0u {d.y-=len*(0.36+v*0.47);}
    if w.black_pine!=0u {d.x+=len*0.51;}
    if w.tualang+w.guanacaste+w.grandidier+w.silk+w.stone+w.kapok>0u {d.y*=0.47;}
    if w.yew+w.kauri+w.yellowwood>0u {d.y*=0.44+0.37*u;}
    if w.cypress!=0u {d*=0.52; d.y+=len*0.435;}
    if w.larch!=0u {d.y=len*(0.31-p.droop*(1.85-1.73*v)+signed(state)*0.41);}
    if w.silver!=0u {d*=0.68; d.y=len*(0.39*u+0.47*signed(state)-p.droop*(0.46+2.48*v*q));}
    if w.birch!=0u && w.river==0u {d.y-=len*p.droop*0.31*v;}
    if w.aspen!=0u {d.y-=len*0.16;}
    if w.mountain!=0u {d.x+=len*0.38;d.y+=len*0.47*q;}
    d.y+=len*w.tip*(0.38+0.62*v)*(1.0-0.63*u);
    if w.gum_crown!=0u {d.y=-len*(0.25+0.83*p.droop+0.29*signed(state));}
    if w.chain!=0u {d.y-=0.3*len;}
    if w.plates>0.0 {d.y=len*(w.plates*(0.4+1.6*signed(state))+0.6*pow(u,5.0));}
    if w.bald+w.redwood>0u {d.y-=len*(0.31-0.21*q);}
    if w.dawn!=0u {d.y=len*(0.56*q-0.9*p.droop+0.17*u+0.68*signed(state));}
    if w.giant!=0u {d.y+=len*(0.48*q-0.55*(1.0-u));}
    if w.oak!=0u {d.y+=len*(u*0.39-0.175);}
    if w.jujube!=0u {
        d.y-=min(y*0.6,p.height*p.droop*(0.035+rng(state)*0.15)*(1.0-u))*select(1.0,0.35,w.hingot!=0u);
    }
    if p.swept!=0u {d.x+=len*0.64;}
    if w.willow!=0u {
        d.y=-min(y*0.91,p.height*p.droop*(0.17+0.4*rng(state))*(0.5+0.52*q))*w.curtain;
        d.x*=0.48; d.z*=0.48;
    }
    return d;
}
