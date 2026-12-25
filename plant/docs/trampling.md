# Trampling

Anything with a `PlantInteractor` flattens the grass around it, and the grass
springs back over about 1.5 s after it leaves, so moving things leave trails.
Trails are kept in world space, so they stay put while the camera moves. The
cost is the same for one interactor or 512.

## Let things trample the grass

```rust
commands.spawn((
    Transform::from_xyz(0.0, 0.0, 0.0),
    PlantInteractor { radius: 0.5, strength: 1.0, ..default() },
));
```

Grass within `radius` (0.6 m by default) lies down away from the entity.
`strength` (0–1) is how far it goes down.

The limits, which are also in the type's documentation. The numbers are the
defaults of `PlantSettings`, and each can be changed (see
[Quality and settings](settings.md#tune-the-distances-the-blades-and-the-trampling)):

- **Radius, 2 m** (`max_interactor_radius`). A bigger disc is cut to it, with
  one warning naming the entity. Use a `PlantInteractorFootprint` for one large
  object (below), which this limit does not apply to, or raise the setting (to
  16 m at most): the cost grows with the square of the radius.
- **Count** (`max_interactors`). A camera stamps that many, the ones nearest
  to it first.
- **Distance, 64 m** (`trample_cell_size`, 256 cells across). Each camera
  tracks a 64 × 64 m square of ground; interactors outside it do nothing.
  Cells of 0.5 m make the window 128 m. A first- or third-person camera keeps
  the square around itself, so a trail stays behind a walker when the camera
  turns. An orthographic camera centres it where it looks. A perspective
  camera high above the ground, an RTS's, moves it ahead onto the ground it
  shows, never past where grass is drawn: from 60 m up the nearest visible
  ground can be 65 m away. A strategy camera that shows more ground than the
  window covers wants bigger cells, 0.5 or 1 m; trails are coarser, which
  from that height does not show.
- **Recovery, 1.5 s** (`trample_recovery`). How long flattened grass takes to
  stand again.
- **Height.** Interaction is horizontal, so a bird flying over the meadow
  flattens it like a person walking in it. Give the bird
  `max_height: Some(1.0)`: it flattens grass only within a metre of the
  ground, fading out over the upper half. (The ground is the highest ground in
  the 16 m chunk of the field below it, so on a steep heightmap a flier is
  judged against the top of the slope.)

## Large objects

A disc pushes grass away from its centre, which suits a character's feet. A
vehicle, a crate or a fallen log is one solid shape: give it a
`PlantInteractorFootprint`, a box in the entity's local space, and the grass
is flattened under the whole box at once.

```rust
commands.spawn((
    Transform::from_xyz(0.0, 1.0, 0.0),
    // A 6 × 3 m cart; `rounding` makes a ball or a capsule round from above.
    PlantInteractorFootprint::new(Vec3::ZERO, Vec3::new(3.0, 1.0, 1.5)),
));
```

The grass under a moving box lies down the way it moves, and only the grass
along its sides is pushed out sideways, the way a roller or a sledge lays it;
the trail behind keeps lying the way the box went. A box at rest pushes the
grass out from its nearest edge. The box follows the transform's rotation and
scale: a crate tipped onto its side, or a log that falls over, flattens where
it lies. It is one stamp on the GPU however large, clipped to 16 m from its
centre per side.

`PlantInteractorSpread` is there for a few separate discs (feet, wheels):
extra disc centres in the interactor's local space, each pushing away from its
own centre. `PlantInteractorSpread::covering_aabb` covers a local box with at
most 32 discs.

## Physics colliders

Physics engines for Bevy write `Transform`/`GlobalTransform`, and grass reads
`GlobalTransform`, so a hand-written `PlantInteractor` on a physics body works
with no bridge at all. `PlantInteractorFromCollider` goes further and sizes
the footprint from the collider. Put it on the entity that has the collider,
and write the collider's size to a `PlantColliderBounds` on the same entity:
its box along the entity's own axes, in metres with the scale applied, how
rounded it is, and whether it is active. Write it in
`PlantColliderSystems::Bounds`, so it is fitted the same frame:

```rust
app.add_systems(Update, my_collider_bounds.in_set(PlantColliderSystems::Bounds));

fn my_collider_bounds(
    mut commands: Commands,
    changed: Query<
        (Entity, &MyCollider, &GlobalTransform),
        Or<(Changed<MyCollider>, Changed<GlobalTransform>)>,
    >,
) {
    for (entity, collider, transform) in &changed {
        let half_extents = collider.half_extents * transform.scale();
        commands
            .entity(entity)
            .insert(PlantColliderBounds::new(Vec3::ZERO, half_extents));
    }
}
```

The plugin doesn't watch your physics engine, so write the bounds again when
the collider's shape, the body's scale or whether it takes part changes, and
remove them with the collider. In this example `half_extents` is the size
before scaling. If your engine reports sizes with the scale applied, use them
as they are.

`PlantPlugins` adds the bridge, which runs in `Update`, independent of the
physics schedule and of interpolation. The footprint follows the collider:

- **Shape.** The collider becomes a `PlantInteractorFootprint`: a capsule
  character a disc, a vehicle, a wall or a big creature one box (see
  [Large objects](#large-objects)). Balls and capsules stay round from above
  when you set `rounding` to their radius.
- **Scale.** The bounds are in metres with the scale applied: a 1 m crate
  scaled to 2.5 m flattens 2.5 m of grass.
- **How the body lies.** A log standing on end is a small disc; when it falls
  over, it flattens a capsule-shaped strip along its length. Moving, turning
  and tumbling cost nothing on the CPU: the footprint is in the body's local
  space and is laid on the ground every frame; it is refitted only when the
  bounds or the body's scale change.
- **Whether it takes part.** Set `active` to `false` for a disabled collider,
  a disabled rigid body or a sensor, and it flattens nothing. Removing the
  bounds stops the interaction.

For a flying creature, set `max_height: Some(height)`; `scale` widens or
narrows the trail.

For a body built from several child colliders, put the components on each
child that should touch the grass. If no bounds arrive within a few frames,
procgena_plant warns once, naming the entity.

Without any collider at all, a `PlantInteractorFootprint` does the same job by
hand.
