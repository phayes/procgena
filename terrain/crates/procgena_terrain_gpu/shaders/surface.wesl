public struct Vertex {
    position: vec3f,
    sample_id: u32,
    normal: vec3f,
    elevation: f32,
}
public struct Report {
    status: u32,
    passes: u32,
    vertices: u32,
    faces: u32,
    min_height: f32,
    max_height: f32,
    max_error: f32,
    revision: u32,
}
public struct Info {
    // DrawIndexedIndirectArgs, then the accepted and latest attempts.
    index_count: u32, instances: u32, first_index: u32, base_vertex: i32, first_instance: u32,
    committed: Report,
    attempt: Report,
}

// Row-major at probe coordinates 2,6,...,62. Published with the TIN.
public struct LandformHeights {
    revision: u32,
    faces: u32,
    vertices: u32,
    values: array<f32,256>,
}
