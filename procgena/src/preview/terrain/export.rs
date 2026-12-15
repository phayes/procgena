//! Export the validated base level in row-major order, regardless of zoom.
use super::*;
use procgena_gpu::Vertex;

impl Stage {
    pub(in crate::preview) fn read_vertices(
        &self,
        d: &Device,
        queue: &Queue,
        key: &TerrainKey,
        faces: u32,
    ) -> Result<util::DownloadBuffer, String> {
        let scene = self
            .scene
            .as_ref()
            .filter(|s| &s.key == key)
            .ok_or("The terrain changed. Wait for it to finish building and export again.")?;
        let Surface::Mesh(cache) = &scene.surface else {
            return Err("Wait for the terrain mesh to finish building".into());
        };
        let size = 3 * u64::from(faces) * size_of::<Vertex>() as u64;
        if size == 0 || size > d.limits().max_storage_buffer_binding_size {
            return Err("Choose a smaller extent for terrain export".into());
        }
        let vertices = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain export"),
            size,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut encoder = d.create_command_encoder(&Default::default());
        let grid = scene.region.grid;
        let stride = size_of::<Info>() as u64;
        let reports = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain export reports"),
            size: u64::from(grid.width * grid.depth) * stride,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let chunks = || selection::keys(grid).map(|k| &cache.tiles[&k].chunk);
        for (i, chunk) in chunks().enumerate() {
            encoder.copy_buffer_to_buffer(chunk.info(), 0, &reports, i as u64 * stride, stride);
        }
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.export);
        let layout = self.export.get_bind_group_layout(0);
        for (i, chunk) in chunks().enumerate() {
            let [x, z] = chunk.key().min_corner().as_vec2().to_array();
            let tile = d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Terrain tile"),
                contents: bytemuck::cast_slice(&[x.to_bits(), z.to_bits(), i as u32, 0]),
                usage: BufferUsages::UNIFORM,
            });
            let entries = [
                (1, chunk.vertices()),
                (2, chunk.indices()),
                (3, &reports),
                (8, &vertices),
                (9, &tile),
            ]
            .map(|(binding, buffer)| BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            });
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &entries,
            });
            pass.set_bind_group(0, &group, &[]);
            let capacity = chunk.indices().size() as u32 / size_of::<u32>() as u32;
            pass.dispatch_workgroups(capacity.div_ceil(64), 1, 1);
        }
        drop(pass);
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        util::DownloadBuffer::read_buffer(d, queue, &vertices.slice(..), move |result| {
            let _ = tx.send(result);
        });
        d.poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }
}
