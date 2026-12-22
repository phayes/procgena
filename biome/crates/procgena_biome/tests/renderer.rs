//! Checks that replacing the renderer preserves placement results.
//! Placement uses one renderer for the whole process, so this test runs
//! in its own process.
use futures_lite::future::block_on;
use glam::{DVec2, Vec2};
use procgena_biome::{Compute, PlacementArea, PlacementInput, set_placement_device};
use procgena_core::FlatGround;

mod support;

/// Creates a device and queue from a fresh wgpu instance for each renderer.
fn open_renderer() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    block_on(adapter.request_device(&Default::default())).unwrap()
}

#[test]
fn placement_moves_to_a_new_renderer() {
    let recipe = support::builtin_ecotope("pine_forest_floor");
    let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(16.));
    let input = PlacementInput::new(&FlatGround, area, 3);

    let (old, old_queue) = open_renderer();
    set_placement_device(&Compute::new(&old, &old_queue));
    let before = recipe.ecotope.place_on_gpu(&input, None).unwrap();
    let copies = before.read().unwrap();
    assert!(copies.layers().iter().any(|l| !l.copies().is_empty()));

    // Destroy the old device so placement must rebuild its GPU buffers.
    // Both devices are the first in their respective wgpu instances, so
    // wgpu may report them as equal.
    let (new, new_queue) = open_renderer();
    old.destroy();
    set_placement_device(&Compute::new(&new, &new_queue));
    let after = recipe.ecotope.place_on_gpu(&input, Some(&before)).unwrap();
    let moved = after.read().unwrap();
    assert_eq!(copies.layers().len(), moved.layers().len());
    for (a, b) in copies.layers().iter().zip(moved.layers()) {
        assert_eq!(a.copies(), b.copies());
    }
}
