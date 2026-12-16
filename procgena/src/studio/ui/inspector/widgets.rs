use super::*;

pub(in crate::studio::ui) fn setting(
    ui: &mut Ui,
    row: &SettingLayout<'_>,
    lists: &ChoiceLists,
    items: &[Draft],
    s: &mut Specimen,
    saved: &Specimen,
    label: Option<&str>,
) {
    let m = row.meta;
    let current = row.path.get(&s.value).unwrap_or(&Value::Null);
    let altered = changed(row, s, saved);
    let mut value = current.clone();
    let path = row.path.to_string();
    // A content-sized row can widen the entire scroll area each time a
    // value changes. Lay out three cells against the original panel width
    // and keep the last cell free even when the reset button is absent.
    const GAP: f32 = 5.;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
    let label_width = (rect.width() * 0.37).clamp(84., 154.).floor();
    let mut cell = |left: f32, right: f32| {
        let bounds = Rect::from_x_y_ranges(left..=right, rect.y_range());
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(bounds)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.shrink_clip_rect(bounds.expand(1.));
        child.spacing_mut().item_spacing.x = GAP;
        child.spacing_mut().button_padding = vec2(4., 3.);
        child
    };
    let split = rect.left() + label_width;
    let reset = rect.right() - RESTORE_SIZE;
    let label = RichText::new(label.unwrap_or(&m.label)).color(if altered { LIME } else { TEXT });
    cell(rect.left(), split)
        .add(Label::new(label).truncate())
        .on_hover_text(format!("{}\n\n{path}", m.description));
    let mut field = cell(split + GAP, reset - GAP);
    let width = field.available_width();
    let custom = s.kind == "tree" && matches!(path.as_str(), "fruit" | "flowers");
    if custom {
        attachment(
            &mut field,
            if path == "fruit" { "fruit" } else { "flower" },
            items,
            &mut value,
        );
    } else if let Some(choices) = m.choices(lists) {
        let i = choice_index(choices, current);
        ComboBox::from_id_salt("choice")
            .width(width)
            .selected_text(i.map_or("Choose…", |i| &choices[i].label))
            .truncate()
            .show_ui(&mut field, |ui| {
                for (j, c) in choices.iter().enumerate() {
                    if ui.selectable_label(i == Some(j), &c.label).clicked() {
                        value = pick_choice(c, current);
                    }
                }
            });
    } else if m.control == ControlKind::Color {
        colour(&mut field, &mut value, s.kind == "stone");
    } else if let Value::Bool(b) = &mut value {
        field.checkbox(b, "");
    } else {
        if let Some(default) = m.optional {
            let mut on = !current.is_null();
            if field
                .checkbox(&mut on, "")
                .on_hover_text("Override automatic value")
                .changed()
            {
                value = if on {
                    m.number_value(current, default)
                } else {
                    Value::Null
                };
            }
        }
        if let Some(mut n) = value.as_f64() {
            if number(&mut field, m, &mut n, current.is_i64() || current.is_u64()) {
                value = m.number_value(current, n);
            }
        } else if value.is_null() {
            field.weak("Auto");
        } else if let Value::String(text) = &mut value {
            field.add(TextEdit::singleline(text).desired_width(f32::INFINITY));
        }
    }
    if altered && restore(&mut cell(reset, rect.right())) {
        value = row.path.get(&saved.value).cloned().unwrap_or(Value::Null);
    }
    if value != *current {
        row.path.set(Arc::make_mut(&mut s.value), value);
    }
}
fn number(ui: &mut Ui, m: &SettingMeta, n: &mut f64, integer: bool) -> bool {
    let step = m.step.unwrap_or(if integer { 1. } else { 0.01 });
    let suffix = m.unit.as_deref().unwrap_or("");
    // egui lays the numeric editor after the rail. Give it an explicit
    // width so decimals, signs and units never move the neighbouring rows.
    let digits = if suffix.len() > 3 { 80. } else { 64. };
    ui.spacing_mut().interact_size = vec2(digits, 22.);
    if let Some([lo, hi]) = m.range {
        ui.spacing_mut().slider_width =
            (ui.available_width() - digits - ui.spacing().item_spacing.x).max(24.);
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(123, 158, 101);
        ui.spacing_mut().slider_rail_height = 4.;
        // A signed logarithmic rail needs a reachable Off position.
        // Leave a few pixels either side of centre that round to zero.
        let symmetric = lo < 0. && lo == -hi && m.scale == Scale::Exponential;
        let response = ui.add(
            Slider::new(n, lo..=hi)
                .clamping(SliderClamping::Edits)
                .logarithmic(m.scale == Scale::Exponential)
                .smallest_positive(if symmetric { step * 0.3 } else { step })
                .step_by(step)
                .suffix(if suffix == "m" { " m" } else { suffix })
                .max_decimals(if integer {
                    0
                } else {
                    (-step.log10()).ceil().max(1.) as usize
                })
                .update_while_editing(false),
        );
        if symmetric {
            let x = response.rect.left() + ui.spacing().slider_width * 0.5;
            let y = response.rect.center().y;
            ui.painter()
                .vline(x, y - 9.0..=y - 5.0, Stroke::new(1., MUTED));
        }
        response.changed()
    } else {
        ui.add(
            DragValue::new(n)
                .speed(step)
                .suffix(suffix)
                .update_while_editing(false),
        )
        .changed()
    }
}

fn colour(ui: &mut Ui, value: &mut Value, linear: bool) {
    match value {
        Value::Array(a) if a.len() == 3 => {
            let mut c = std::array::from_fn(|i| a[i].as_f64().unwrap_or(0.) as f32);
            let changed = if linear {
                ui.color_edit_button_rgb(&mut c).changed()
            } else {
                let mut rgb = c.map(|x| (x * 255.).round() as u8);
                let change = ui.color_edit_button_srgb(&mut rgb).changed();
                c = rgb.map(|x| f32::from(x) / 255.);
                change
            };
            if changed {
                *value = serde_json::json!(c);
            }
        }
        _ => {
            let hex = value.as_str().is_some();
            let rgb = value
                .as_u64()
                .or_else(|| u64::from_str_radix(value.as_str()?.trim_start_matches('#'), 16).ok())
                .unwrap_or(0xffffff);
            let [_, r, g, b] = (rgb as u32).to_be_bytes();
            let mut c = [r, g, b];
            if ui.color_edit_button_srgb(&mut c).changed() {
                let [r, g, b] = c;
                let n = u32::from_be_bytes([0, r, g, b]);
                *value = if hex {
                    format!("#{n:06x}").into()
                } else {
                    n.into()
                };
            }
        }
    }
}

fn attachment(ui: &mut Ui, kind: &str, items: &[Draft], value: &mut Value) {
    let choices = items.iter().filter(|d| d.saved.kind == kind);
    let matches =
        |d: &Draft| value["fruit"] == *d.saved.value || d.builtin && value["fruit"] == d.key;
    let current = choices.clone().find(|d| matches(d));
    let label = current.map_or(if value.is_null() { "None" } else { "Custom" }, |d| {
        d.name.as_str()
    });
    let mut picked = None;
    ComboBox::from_id_salt("cluster")
        .width(ui.available_width())
        .selected_text(label)
        .truncate()
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_null(), "None").clicked() {
                picked = Some(Value::Null);
            }
            for d in choices {
                let name = if d.builtin {
                    d.name.clone()
                } else {
                    format!("{} · Project", d.name)
                };
                if ui.selectable_label(matches(d), name).clicked() {
                    let mut slot = if value.is_null() {
                        procgena_core::recipe::to_value(&procgena_tree::AttachedFruit::default())
                    } else {
                        value.clone()
                    };
                    slot["fruit"] = if d.builtin && d.prototype.is_none() {
                        d.key.clone().into()
                    } else {
                        (*d.saved.value).clone()
                    };
                    picked = Some(slot);
                }
            }
        });
    if let Some(new) = picked {
        *value = new;
    }
}
