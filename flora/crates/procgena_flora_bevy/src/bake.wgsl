struct Sample {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) tint: vec3f,
    @location(2) uv: vec2f,
}

@vertex fn vertex(@location(0) p: vec3f, @location(1) n: vec3f,
    @location(2) uv: vec2f, @location(4) color: vec4f,
    @location(5) right: vec4f, @location(6) up: vec4f, @location(7) back: vec4f,
    @location(8) sphere: vec4f) -> Sample {
    let offset = (p - sphere.xyz) / sphere.w;
    let clip = vec4f(dot(right.xyz,offset),dot(up.xyz,offset),0.5-0.5*dot(back.xyz,offset),1.);
    return Sample(clip,n,color.rgb,uv);
}

@group(0) @binding(0) var albedo: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;

struct Output {
    @location(0) colour: vec4f,
    @location(1) normal: vec4f,
}

@fragment fn fragment(s:Sample,@builtin(front_facing) front:bool) -> Output {
    let color = textureSample(albedo,filtered,s.uv);
    if color.a < 0.43 {discard;}
    let n = normalize(select(-s.normal,s.normal,front));
    return Output(vec4f(color.rgb*s.tint,1.),vec4f(n*0.5+0.5,1.-s.position.z));
}
