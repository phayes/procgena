use super::{Cow, PlantAccent, PlantBranches, PlantParams, PlantRecipe, PlantSegment, Srgb, Vec2};

plant_recipe_group! {
/// Grasses to grow alone or mix with flowers and other plants.
GRASSES "Grasses" {
    MEADOW_GRASS {
        name: "Meadow grass",
        description: "Fresh green, soft blades of mixed heights. The default plant.",
    } => PlantParams {
        default_seed: 0,
        crowns_per_clump: 12,
        clump_radius: 0.23,
        density: 60.0,
        height: Vec2::new(0.3, 0.6),
        width: 0.02,
        lean: 0.15,
        root_occlusion: 0.6,
        translucency: 0.6,
        specular: 0.3,
        head_length: 0.0,
        head_width: 0.03,
        head_color: Srgb::new(0.85, 0.80, 0.60),
        stems_per_plant: 1,
        segment: PlantSegment {
            profile: 0.0,
            stiffness: 0.3,
            root_color: Srgb::new(0.06, 0.13, 0.03),
            tip_color: Srgb::new(0.38, 0.55, 0.16),
            twist: 0.0,
            droop: 0.0,
            fold: 0.0,
        },
        levels: [PlantBranches::NONE, PlantBranches::NONE],
        tufts: 0.0,
        tuft_size: 0.6,
        accent: PlantAccent::NONE,
    };
    SUMMER_TALL_GRASS {
        name: "Summer tall grass",
        description: "Tall, wide, green summer blades, very translucent.",
    } => PlantParams {
        crowns_per_clump: 8,
        clump_radius: 0.26,
        density: 40.0,
        height: Vec2::new(0.7, 1.3),
        width: 0.04,
        lean: 0.2,
        root_occlusion: 0.65,
        translucency: 0.6,
        specular: 0.0,
        segment: PlantSegment {
            stiffness: 0.25,
            root_color: Srgb::new(0.05, 0.11, 0.03),
            tip_color: Srgb::new(0.34, 0.56, 0.14),
            ..PlantParams::MEADOW_GRASS.segment
        },
        ..PlantParams::MEADOW_GRASS
    };
    LAWN_GRASS {
        name: "Lawn grass",
        description: "Short, fine, stiff blades for a mown lawn.",
    } => PlantParams {
        crowns_per_clump: 20,
        clump_radius: 0.15,
        density: 250.0,
        height: Vec2::new(0.05, 0.12),
        width: 0.008,
        lean: 0.1,
        root_occlusion: 0.4,
        translucency: 0.4,
        specular: 0.2,
        segment: PlantSegment {
            stiffness: 0.7,
            root_color: Srgb::new(0.04, 0.10, 0.03),
            tip_color: Srgb::new(0.22, 0.42, 0.10),
            ..PlantParams::MEADOW_GRASS.segment
        },
        ..PlantParams::MEADOW_GRASS
    };
    WHEAT {
        name: "Wheat",
        description: "Golden, stiff stems with a sheen.",
    } => PlantParams {
        density: 90.0,
        height: Vec2::new(0.9, 1.2),
        width: 0.015,
        lean: 0.08,
        root_occlusion: 0.5,
        translucency: 0.5,
        specular: 0.5,
        segment: PlantSegment {
            stiffness: 0.6,
            root_color: Srgb::new(0.30, 0.27, 0.11),
            tip_color: Srgb::new(0.86, 0.70, 0.32),
            ..PlantParams::MEADOW_GRASS.segment
        },
        ..PlantParams::MEADOW_GRASS
    };
    MARRAM {
        name: "Marram",
        description: "Blue-grey, rolled, waxy dune grass, gathered in separate clumps.",
    } => PlantParams {
        density: 45.0,
        height: Vec2::new(0.5, 0.95),
        width: 0.012,
        lean: 0.45,
        root_occlusion: 0.4,
        translucency: 0.35,
        specular: 0.6,
        segment: PlantSegment {
            stiffness: 0.55,
            root_color: Srgb::new(0.30, 0.30, 0.22),
            tip_color: Srgb::new(0.58, 0.64, 0.50),
            twist: 0.15,
            droop: 0.55,
            fold: 0.8,
            ..PlantParams::MEADOW_GRASS.segment
        },
        tufts: 1.0,
        tuft_size: 1.1,
        ..PlantParams::MEADOW_GRASS
    };
    PAMPAS {
        name: "Pampas",
        description: "A fountain of arching leaves with tall cream plumes.",
    } => PlantParams {
        // A 1.8 m square of the original field grew 70 × 1.8² ≈ 227 roots.
        // Each plume replaces one leaf, independently of its neighbours.
        crowns_per_clump: 227,
        clump_radius: 0.14,
        density: 70.0,
        height: Vec2::new(1.6, 2.6),
        width: 0.018,
        lean: 0.6,
        root_occlusion: 0.75,
        translucency: 0.5,
        specular: 0.4,
        segment: PlantSegment {
            stiffness: 0.3,
            root_color: Srgb::new(0.10, 0.14, 0.06),
            tip_color: Srgb::new(0.48, 0.54, 0.34),
            twist: 0.1,
            droop: 0.9,
            fold: 0.4,
            ..PlantParams::MEADOW_GRASS.segment
        },
        tufts: 1.0,
        tuft_size: 1.8,
        // Cream plumes standing out of each tussock.
        accent: PlantAccent {
            share: 0.06,
            height: Vec2::new(2.2, 3.0),
            width: 0.01,
            lean: 0.12,
            translucency: 0.7,
            segment: PlantSegment {
                profile: 0.0,
                stiffness: 0.45,
                root_color: Srgb::new(0.30, 0.30, 0.18),
                tip_color: Srgb::new(0.70, 0.66, 0.50),
                twist: 0.0,
                droop: 0.2,
                fold: 0.0,
            },
            head_length: 0.3,
            head_width: 0.045,
            head_color: Srgb::new(0.94, 0.88, 0.74),
        },
        ..PlantParams::MEADOW_GRASS
    };
}
}
