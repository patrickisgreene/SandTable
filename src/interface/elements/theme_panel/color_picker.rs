//! Composite color-picker popup: a HueSaturation `FeathersColorPlane` (hue + saturation in one 2D
//! drag) plus HslLightness and Alpha `FeathersColorSlider`s (the two channels the plane doesn't
//! cover) and a `FeathersColorSwatch` preview. bevy_feathers 0.19.1 ships only these three
//! low-level primitives -- no composite picker widget -- so this hand-assembles them, following
//! the shared "current value lives in a plain mutable component, interaction only emits
//! `ValueChange`" contract each one documents (`ColorPlaneValue`/`SliderValue`/`ColorSwatchValue`
//! are never written by the widgets themselves; the app owns pushing values into and out of them).
//!
//! Opened from a click on an editable `color_row`'s swatch (`row::open_color_picker_on_swatch`),
//! inside the same reusable `context_menu` popup `node_context_menu`/`node_picker` use. Builtins
//! never reach here -- `row.rs` only dispatches [`OpenColorPicker`] for [`ThemeRef::Custom`] rows.

use bevy::{
    color::Hsla,
    feathers::{
        controls::{
            ColorChannel, ColorPlaneValue, ColorSlider, ColorSwatchValue, FeathersColorPlane,
            FeathersColorSlider, FeathersColorSwatch, SliderBaseColor,
        },
        theme::{
            ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemeToken, ThemedText, UiTheme,
        },
        tokens,
    },
    prelude::*,
    ui_widgets::{SliderValue, ValueChange},
};
use smol_str::SmolStr;
use snd_file::{
    RecordId, SndContents, SndData,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use super::{row::ColorRowSwatch, save_switch::profile_theme_edits_persist};
use crate::{
    app::core::{InterfaceCamera, WorkspaceActiveProfile, WorkspaceHandle},
    edit::persistence::ThemeWriter,
    widgets::context_menu,
};

/// Opens the picker popup, anchored at `position` (logical screen pixels, straight from
/// `Window::cursor_position`), editing `token` on `theme_id`'s record, starting from `initial`.
/// Mirrors `crate::editor::commands::OpenNodeContextMenu` -- kept local to `theme_panel` rather
/// than added to the editor's `EditorCommandsExt` since it's a panel-local action, not a graph one.
pub(super) struct OpenColorPicker {
    pub position: Vec2,
    pub token:    SmolStr,
    pub theme_id: RecordId,
    pub initial:  Color,
}

impl Command for OpenColorPicker {
    type Out = ();

    fn apply(self, world: &mut World) {
        let interface_camera = world
            .query_filtered::<Entity, With<InterfaceCamera>>()
            .single(world)
            .ok();

        match world.spawn_scene(context_menu(
            self.position,
            bsn_list![(
                {color_picker(self.token, self.theme_id, self.initial)}
                BoxShadow({vec![ShadowStyle {
                    color: Color::BLACK.with_alpha(0.5),
                    x_offset: px(0),
                    y_offset: px(10),
                    spread_radius: px(-6),
                    blur_radius: px(20),
                }]})
            )],
        )) {
            Ok(mut entity) => {
                if let Some(interface_camera) = interface_camera {
                    entity.insert(UiTargetCamera(interface_camera));
                }
            },
            Err(err) => warn!("Failed to spawn color picker: {err}"),
        }
    }
}

/// The picker's own canonical color state, as HSLA (matching what the plane/sliders each edit
/// directly, avoiding the round-trip conversions an RGB-based state would need on every drag
/// tick). Lives on the popup's content root; every control observer walks up to find it, updates
/// its field(s), then hands it to [`broadcast_color_change`] to push everywhere else.
#[derive(Component, Clone, Default)]
struct ColorPickerState {
    token:      SmolStr,
    theme_id:   RecordId,
    hue:        f32, // degrees, 0..360
    saturation: f32, // 0..1
    lightness:  f32, // 0..1
    alpha:      f32, // 0..1
}

fn composed_color(state: &ColorPickerState) -> Color {
    Color::hsla(state.hue, state.saturation, state.lightness, state.alpha)
}

/// The popup's content: a header label, the plane, the two sliders, and a swatch preview -- all
/// seeded from `initial`'s HSLA breakdown. `FeathersColorPlane`/`FeathersColorSwatch` have no
/// "initial value" prop (unlike `FeathersColorSlider`, whose `@value` prop covers the sliders), so
/// their real starting values are set the same way any sibling component override is: as a plain
/// component patch alongside the `@Tag`, not through a seed system -- no spawn-order gap to close.
fn color_picker(token: SmolStr, theme_id: RecordId, initial: Color) -> impl Scene {
    let hsla: Hsla = initial.into();
    let hue = hsla.hue;
    let saturation = hsla.saturation;
    let lightness = hsla.lightness;
    let alpha = hsla.alpha;
    let plane_value = Vec3::new(hue / 360.0, 1.0 - saturation, lightness);
    let header = token.to_string();
    let state_token = token.clone();

    bsn! {
        Node {
            display: Display::Flex,
            width: px(240),
            padding: px(12),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ColorPickerState { token: state_token, theme_id, hue, saturation, lightness, alpha }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        Children [
            (Text(header) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText),
            ( @FeathersColorPlane::HueSaturation ColorPlaneValue(plane_value) on(on_plane_changed) ),
            (
                @FeathersColorSlider { @value: lightness, @channel: ColorChannel::HslLightness }
                SliderBaseColor(initial)
                on(on_lightness_changed)
            ),
            (
                @FeathersColorSlider { @value: alpha, @channel: ColorChannel::Alpha }
                SliderBaseColor(initial)
                on(on_alpha_changed)
            ),
            ( @FeathersColorSwatch ColorSwatchValue(initial) ),
        ]
    }
}

fn on_plane_changed(
    change: On<ValueChange<Vec2>>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut ColorPickerState>,
    children_of: Query<&Children>,
    mut swatches: Query<&mut ColorSwatchValue>,
    mut sliders: Query<(Entity, &ColorSlider, &mut SliderBaseColor)>,
    mut planes: Query<&mut ColorPlaneValue, With<FeathersColorPlane>>,
    mut row_swatches: Query<(&ColorRowSwatch, &mut BackgroundColor)>,
    mut ui_theme: ResMut<UiTheme>,
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut writer: ThemeWriter,
    mut commands: Commands,
) {
    let Some(state) = update_state(change.source, &parents, &mut states, |state| {
        state.hue = change.value.x * 360.0;
        state.saturation = 1.0 - change.value.y;
    }) else {
        return;
    };
    broadcast_color_change(
        state.0,
        &state.1,
        change.is_final,
        &children_of,
        &mut swatches,
        &mut sliders,
        &mut planes,
        &mut row_swatches,
        &mut ui_theme,
        &active_profile,
        &handle,
        &files,
        &mut writer,
        &mut commands,
    );
}

fn on_lightness_changed(
    change: On<ValueChange<f32>>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut ColorPickerState>,
    children_of: Query<&Children>,
    mut swatches: Query<&mut ColorSwatchValue>,
    mut sliders: Query<(Entity, &ColorSlider, &mut SliderBaseColor)>,
    mut planes: Query<&mut ColorPlaneValue, With<FeathersColorPlane>>,
    mut row_swatches: Query<(&ColorRowSwatch, &mut BackgroundColor)>,
    mut ui_theme: ResMut<UiTheme>,
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut writer: ThemeWriter,
    mut commands: Commands,
) {
    let Some(state) = update_state(change.source, &parents, &mut states, |state| {
        state.lightness = change.value;
    }) else {
        return;
    };
    broadcast_color_change(
        state.0,
        &state.1,
        change.is_final,
        &children_of,
        &mut swatches,
        &mut sliders,
        &mut planes,
        &mut row_swatches,
        &mut ui_theme,
        &active_profile,
        &handle,
        &files,
        &mut writer,
        &mut commands,
    );
}

fn on_alpha_changed(
    change: On<ValueChange<f32>>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut ColorPickerState>,
    children_of: Query<&Children>,
    mut swatches: Query<&mut ColorSwatchValue>,
    mut sliders: Query<(Entity, &ColorSlider, &mut SliderBaseColor)>,
    mut planes: Query<&mut ColorPlaneValue, With<FeathersColorPlane>>,
    mut row_swatches: Query<(&ColorRowSwatch, &mut BackgroundColor)>,
    mut ui_theme: ResMut<UiTheme>,
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut writer: ThemeWriter,
    mut commands: Commands,
) {
    let Some(state) = update_state(change.source, &parents, &mut states, |state| {
        state.alpha = change.value;
    }) else {
        return;
    };
    broadcast_color_change(
        state.0,
        &state.1,
        change.is_final,
        &children_of,
        &mut swatches,
        &mut sliders,
        &mut planes,
        &mut row_swatches,
        &mut ui_theme,
        &active_profile,
        &handle,
        &files,
        &mut writer,
        &mut commands,
    );
}

/// Walks `source` and its ancestors to find the popup's [`ColorPickerState`] (`source` itself for
/// the plane/sliders, which all self-trigger their `ValueChange` -- ancestor walk is just cheap
/// insurance, same pattern `profile_panel::settings::on_sensitivity_committed` uses), applies
/// `edit` to it, and returns the state root entity plus a clone of the now-updated state.
fn update_state(
    source: Entity,
    parents: &Query<&ChildOf>,
    states: &mut Query<&mut ColorPickerState>,
    edit: impl FnOnce(&mut ColorPickerState),
) -> Option<(Entity, ColorPickerState)> {
    let root = std::iter::once(source)
        .chain(parents.iter_ancestors(source))
        .find(|&entity| states.contains(entity))?;
    let mut state = states.get_mut(root).ok()?;
    edit(&mut state);
    Some((root, state.clone()))
}

/// Pushes `state`'s composed color to every sibling control under `root` (swatch preview, both
/// sliders' thumb position + gradient base, the plane's thumb position + fixed lightness channel
/// -- all three widgets' own documented "current value" components), the matching panel row's
/// swatch (`ColorRowSwatch`, found globally since rows live outside this popup, not as its
/// descendants), and always live onto [`UiTheme`] so the rest of the app reflects the drag in real
/// time. Only commits to `file.themes` via [`ThemeWriter`] when `is_final` and the active
/// profile's save switch is on (`save_switch::profile_theme_edits_persist`) -- an in-progress drag
/// never touches CRDT storage, matching THEMES.md's "off by default" decision.
#[allow(clippy::too_many_arguments)]
fn broadcast_color_change(
    root: Entity,
    state: &ColorPickerState,
    is_final: bool,
    children_of: &Query<&Children>,
    swatches: &mut Query<&mut ColorSwatchValue>,
    sliders: &mut Query<(Entity, &ColorSlider, &mut SliderBaseColor)>,
    planes: &mut Query<&mut ColorPlaneValue, With<FeathersColorPlane>>,
    row_swatches: &mut Query<(&ColorRowSwatch, &mut BackgroundColor)>,
    ui_theme: &mut UiTheme,
    active_profile: &WorkspaceActiveProfile,
    handle: &WorkspaceHandle,
    files: &Assets<SndContents>,
    writer: &mut ThemeWriter,
    commands: &mut Commands,
) {
    let color = composed_color(state);

    for descendant in children_of.iter_descendants(root) {
        if let Ok(mut swatch) = swatches.get_mut(descendant) {
            swatch.0 = color;
        }
        // `SliderValue` is an immutable component (bevy_ui_widgets marks it so the widget's own
        // interaction logic is the only thing that mutates it in place) -- an external update has
        // to go through `insert`, which replaces it wholesale, rather than a `Query<&mut _>`.
        if let Ok((entity, slider, mut base)) = sliders.get_mut(descendant) {
            match slider.channel {
                ColorChannel::HslLightness => {
                    commands.entity(entity).insert(SliderValue(state.lightness));
                },
                ColorChannel::Alpha => {
                    commands.entity(entity).insert(SliderValue(state.alpha));
                },
                _ => {},
            }
            base.0 = color;
        }
        if let Ok(mut plane) = planes.get_mut(descendant) {
            plane.0 = Vec3::new(state.hue / 360.0, 1.0 - state.saturation, state.lightness);
        }
    }

    for (row_swatch, mut background) in row_swatches.iter_mut() {
        if row_swatch.token == state.token {
            background.0 = color;
        }
    }

    ui_theme
        .0
        .color
        .insert(ThemeToken::new(state.token.clone()), color);

    if !is_final {
        return;
    }
    let Some(profile_id) = active_profile.0 else {
        return;
    };
    if !profile_theme_edits_persist(profile_id, handle, files) {
        return;
    }
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        state.token.clone(),
        SndData::String(color.to_srgba().to_hex()),
    ));
    writer.revise(state.theme_id, ops);
}
