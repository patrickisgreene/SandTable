use bevy::{
    prelude::*,
    render::{
        render_resource::{AsBindGroup, ShaderType},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

/// One link's worth of GPU data, from `start` to `end` via `control_a`/`control_b` -- cubic
/// bezier handles or the two corners of a rectilinear "subway" step, depending on `params.x`
/// (see [`LinkCurve`](super::LinkCurve)'s docs; `systems::gpu_link` computes whichever pair the
/// link's own curve calls for) -- colored as a gradient from `start_color` to `end_color` (equal
/// for a `ConversionResult::None` link, so a solid line falls out of the gradient path for free).
///
/// For `LinkCurve::Bezier`, `corner_a`/`corner_b` route the curved segment around whichever of
/// the two cards it connects the direct path would otherwise cut through: each defaults to
/// `start`/`end` (a no-op) when that side doesn't need routing, or a point on that end's own row
/// just past that side's own card edge otherwise, with the bezier's middle segment running
/// `corner_a -> control_a -> control_b -> corner_b` instead of `start -> control_a -> control_b ->
/// end` -- a short straight exit/entry stub (`start -> corner_a`, `corner_b -> end`) fills the
/// rest. See `systems::sync_links::{start_side_corner, end_side_corner, gpu_link}`'s docs. Unused
/// (always equal to `start`/`end`) for `LinkCurve::Subway`.
///
/// `Default` (`params.z` = 0 thickness, so the shader's `mask` never rises above zero) is a
/// deliberately invisible placeholder, used by `systems::sync_links_view` to keep the buffer
/// non-empty (wgpu rejects a zero-sized storage buffer binding) when there's nothing real to
/// draw -- `LinksMaterial.view.w` tells the shader to skip it regardless (see its docs).
#[derive(Debug, Clone, Copy, Default, ShaderType)]
pub struct GpuLink {
    pub start:       Vec2,
    pub end:         Vec2,
    pub control_a:   Vec2,
    pub control_b:   Vec2,
    pub corner_a:    Vec2,
    pub corner_b:    Vec2,
    /// The `Entity::index()` (as `f32`) of the card each end belongs to (`x` = `start`'s card,
    /// `y` = `end`'s card; `-1.0` if that end has no card, e.g. the drag preview's cursor end).
    /// A `NodeLinksOverlay` instance's `LinksMaterial.view.z` (see its docs) is its own card's
    /// index, so the shader can skip drawing links that don't touch it -- every card's overlay
    /// otherwise draws from the same shared `links` buffer as everyone else, including links
    /// that only pass *behind* it geometrically without actually connecting to it.
    pub owner_cards: Vec2,
    pub start_color: LinearRgba,
    pub end_color:   LinearRgba,
    /// x: curve type as f32 (0 = Bezier, 1 = Subway -- see [`LinkCurve`](super::LinkCurve)), y:
    /// warn flag (1.0 = `ConversionResult::Risky`, mixed toward amber in-shader), z: thickness
    /// in px, w: reserved.
    pub params:      Vec4,
}

/// Renders every active link (completed, plus the in-progress drag preview) as an SDF curve --
/// bezier or subway, per-link (see [`LinkCurve`](super::LinkCurve)) -- in a single fragment
/// shader pass over a shared `links` buffer. Meant for one
/// full-screen background entity today (see `load::present::systems::spawn_links_background`);
/// kept `AsBindGroup`-based rather than baking in "one full-screen quad" so the same material
/// could later be attached to other entities (e.g. per-port glow) without a redesign.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct LinksMaterial {
    /// `xy` = this instance's absolute screen-space top-left, in the same physical-pixel space
    /// `GpuLink` endpoints use ((0,0) for the background's full-screen quad, since its top-left
    /// already *is* the window's; a nonzero per-instance offset for anything smaller --
    /// `widgets::node::NodeLinksOverlay` entities, kept current by
    /// `systems::sync_overlay_materials` -- since a bare `in.uv` alone is only ever local to
    /// whatever quad this material happens to be painting). `z` = the `Entity::index()` (as
    /// `f32`) of the card this instance belongs to, or `-1.0` for the background (meaning "no
    /// filter, draw everything") -- matched against each `GpuLink.owner_cards` so a card's
    /// overlay only draws links that actually touch it, not every link whose curve happens to
    /// geometrically pass behind its body. `w` = number of real (non-placeholder) entries in
    /// `links`, so the shader can bound its loop to just those instead of scanning the whole
    /// buffer.
    ///
    /// `systems::sync_links_view` writes the background instance's `w` (via `Assets::get_mut`,
    /// not just the referenced `ShaderBuffer`) every frame unconditionally -- deliberately, since
    /// only touching *this* asset makes bevy re-prepare the material's bind group and re-resolve
    /// `links`' current `wgpu::Buffer`. Without that, whenever the referenced buffer's byte size
    /// changes, `ShaderBuffer`'s render-asset extraction allocates a brand-new buffer object (its
    /// same-size fast path is the only case that reuses the old one via `write_buffer`) and the
    /// still-cached bind group is left pointing at the orphaned one, freezing the render.
    #[uniform(0)]
    pub view:   Vec4,
    /// This instance's actual on-screen size, in the same physical-pixel space as `view.xy` --
    /// i.e. *including* whatever render-time `UiTransform.scale` (the editor's zoom, applied to
    /// a card and inherited by its `NodeLinksOverlay` descendant) is currently in effect.
    ///
    /// Deliberately **not** derived from the shader's own `in.size`: that comes from
    /// `ComputedNode::size`, bevy_ui's pre-scale *layout* size (confirmed by reading
    /// `bevy_ui_render::ui_material_pipeline::extract_ui_material_nodes`, which sets the
    /// per-vertex `size` attribute straight from it) -- vertex *positions* go through the full
    /// `UiGlobalTransform` affine (so the quad is drawn in the right place and at the right
    /// size), but that scale never reaches `in.size` itself. For the background (scale always
    /// 1) the two happen to be identical, which is why this only visibly breaks on a
    ///
    /// `NodeLinksOverlay` at a non-1.0 zoom: `in.uv * in.size` would span the *unscaled* extent,
    /// while `view.xy` is a true (scaled) screen position, shearing the two apart.
    #[uniform(0)]
    pub extent: Vec2,
    #[storage(1, read_only)]
    pub links:  Handle<ShaderBuffer>,
}

impl UiMaterial for LinksMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://snd_editor/edit/links/shaders/shader.wgsl".into()
    }
}

/// Marks the one full-screen entity (see `load::present::systems::spawn_links_background`) that
/// owns the canonical `LinksMaterial` instance -- the one whose `links` storage buffer holds the
/// actual link data, and whose `view.w` (active link count) every other `LinksMaterial` instance
/// copies from each frame (see `systems::sync_overlay_materials`). Other entities (e.g.
/// `widgets::node::NodeLinksOverlay`) get their *own* `LinksMaterial` instances -- sharing this
/// one's `links` handle, but never this component -- since each needs a different `view.xy`
/// screen-space offset (see `attach_overlay_material`). `systems::sync_links_view` needs this
/// marker to keep finding the one entity whose data it should actually rebuild every frame, now
/// that `MaterialNode<LinksMaterial>` alone no longer uniquely identifies it.
#[derive(Component, Clone, Copy, Default)]
pub struct LinksBackground;
