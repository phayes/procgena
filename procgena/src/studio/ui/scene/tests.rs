use super::*;
use crate::studio::ui::lodlets::tests::Bench;

const SETTINGS: [&str; 10] = [
    "LIGHTING",
    "Sun angle",
    "Intensity",
    "Light backdrop",
    "Ground grid",
    "CAMERA",
    "Orbit",
    "Elevation",
    "Zoom",
    "Reset scene",
];

#[test]
fn every_kind_of_asset_has_one_scene_menu() {
    let mut bench = Bench::new("tg_english_oak_full");
    for (kind, key) in [
        ("flora", "tg_english_oak_full"),
        ("stone", "boulder"),
        ("mushroom", "chanterelle"),
        ("vine", "english_ivy"),
        ("ecotope", "tg_oak_woodland"),
        ("biome", "pine_glade"),
    ] {
        bench.open(kind, key);
        let texts = bench.frame(vec![]);
        let count = |texts: &[(String, Pos2)], text: &str| {
            texts.iter().filter(|(own, _)| own == text).count()
        };
        assert_eq!(count(&texts, "Scene"), 1, "{kind}");
        assert_eq!(count(&texts, "Light"), 0, "{kind}");
        assert_eq!(count(&texts, "Reset scene"), 0, "{kind}");

        bench.click("Scene");
        let texts = bench.frame(vec![]);
        for setting in SETTINGS {
            assert_eq!(count(&texts, setting), 1, "{setting} of a {kind}");
        }
        bench.click("Scene");
        assert!(!bench.shows("Reset scene"), "{kind}");
    }
}

#[test]
fn the_menu_stays_open_while_settings_change_and_resets_them() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.click("Reference");
    bench.click("Scene");
    bench.click("Ground grid");
    bench.click("Light backdrop");
    assert!(!bench.editor.view.grid && bench.editor.view.paper);

    // Each slider is to the right of its name.
    for setting in ["Sun angle", "Intensity", "Orbit", "Elevation", "Zoom"] {
        let before = bench.editor.view;
        let at = bench.find(setting) + vec2(80., 0.);
        bench.click_at(at);
        assert!(bench.editor.view != before, "{setting}");
    }

    // Only what the menu holds goes back to its usual value.
    bench.editor.view.pan = [0.2, 0.1];
    bench.editor.view.figure = true;
    bench.click("Reset scene");
    let usual = View {
        mode: Mode::Reference,
        figure: true,
        ..View::default()
    };
    assert!(bench.editor.view == usual);
    assert!(bench.shows("Reset scene"));

    // A click on the picture closes the menu.
    bench.click_at(pos2(620., 700.));
    assert!(!bench.shows("Reset scene"));
}

#[test]
fn opening_the_menu_leaves_the_camera_alone() {
    let mut bench = Bench::new("tg_english_oak_full");
    // Orbiting for a while takes the angle past a full turn.
    bench.editor.view.yaw = 9.;
    bench.editor.view.pitch = -1.5;
    bench.editor.view.zoom = 0.2;
    let before = bench.editor.view;
    bench.click("Scene");
    assert!(bench.shows("Reset scene"));
    assert!(bench.editor.view == before);
    assert!((wrapped(9.) - (9. - 2. * PI)).abs() < 1e-5);
}

#[test]
fn the_button_keeps_to_the_right_and_clear_of_the_lodlets_menu() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, None);
    bench.click("LODlets");
    let mut rows = vec![];
    for width in [1440., 1100., 800.] {
        for (kind, key) in [("flora", "tg_english_oak_full"), ("biome", "pine_glade")] {
            bench.window.x = width;
            bench.open(kind, key);
            bench.grown(false, None);
            // Going from an asset to a Biome closes the LODlets menu.
            bench.frame(vec![]);
            bench.editor.lodlets.set_open(true);
            let lodlets = bench.shows("Show detail levels");
            assert!(lodlets, "{kind} at {width}");

            // Nothing in the bar is further right, and a click reaches it.
            let scene = bench.find("Scene");
            let default = bench.find("Default");
            rows.push(scene.y > default.y + 10.);
            let bar = default.y - 10.0..scene.y + 10.;
            let texts = bench.frame(vec![]);
            // The inspector is beside the bar.
            let end = scene.x + 40.;
            for (text, at) in texts {
                let inside = bar.contains(&at.y) && at.x < end;
                assert!(!inside || at.x <= scene.x, "{text} at {width}");
            }
            bench.click("Scene");
            assert!(bench.shows("Reset scene"), "{kind} at {width}");
            bench.click("Scene");
        }
    }
    assert!(rows.contains(&true) && rows.contains(&false), "{rows:?}");
}
