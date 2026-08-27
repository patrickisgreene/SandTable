// Draws every active link as an anti-aliased SDF curve (bezier or subway, per-link -- see
// `GpuLink.params.x`), composited back-to-front. `GpuLink` endpoints/controls are absolute
// physical-pixel screen coordinates (computed CPU-side in `systems::sync_links_view` from
// `UiGlobalTransform`). `in.uv` alone is only ever local (0..1) to this quad, so it's rebuilt
// into that same absolute space as `view.xy + in.uv * extent`: `view.xy` is this quad's absolute
// screen-space top-left, and `extent` its *actual on-screen* size -- deliberately not `in.size`
// (see `LinksMaterial::extent`'s docs for why that's wrong under a non-1.0 `NodeLinksOverlay`
// zoom scale). For the full-screen background quad, `view.xy` is (0,0) and `extent` the window
// size, since its top-left already *is* the window's. Unlike grid.wgsl, no screen<->world remap
// is needed here, so no y-flip.
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct GpuLink {
    start: vec2<f32>,
    end: vec2<f32>,
    // Cubic bezier handles (Bezier) or the two corners of a horizontal/vertical/horizontal
    // "subway" step (Subway) -- which, per `params.x` below.
    control_a: vec2<f32>,
    control_b: vec2<f32>,
    // x: `start`'s card Entity::index() (as f32), y: `end`'s card index; -1.0 if that end has no
    // card (e.g. the drag preview's cursor end). Matched against `view.z` so a card's own quad
    // only draws links that actually touch it.
    owner_cards: vec2<f32>,
    start_color: vec4<f32>,
    end_color: vec4<f32>,
    // x: curve (0 = bezier, 1 = subway), y: warn flag (Risky), z: thickness in px, w: reserved
    params: vec4<f32>,
}

struct LinksView {
    // xy: this quad's absolute screen-space top-left, in the same physical-pixel space as
    // GpuLink endpoints (0,0 for the full-screen background quad). z: this quad's own card's
    // Entity::index() (as f32), or -1.0 for "no filter, draw everything" (the background). w:
    // number of real (non-placeholder) entries at the front of `links` -- bounds the loop below
    // so per-pixel cost tracks the actual link count instead of the buffer's full capacity.
    view: vec4<f32>,
    // This quad's actual on-screen size (see `LinksMaterial::extent`'s docs).
    extent: vec2<f32>,
}

@group(1) @binding(0) var<uniform> links_view: LinksView;
@group(1) @binding(1) var<storage, read> links: array<GpuLink>;

const BEZIER_SAMPLES: u32 = 24u;

fn bezier_point(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, p3: vec2<f32>, t: f32) -> vec2<f32> {
    let u = 1.0 - t;
    return u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3;
}

// Closest point on segment [a,b] to p (xy), and the segment-local parameter t (0..1) at that
// point (z).
fn closest_on_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec3<f32> {
    let ab = b - a;
    let denom = dot(ab, ab);
    var t = 0.0;
    if denom > 1e-6 {
        t = clamp(dot(p - a, ab) / denom, 0.0, 1.0);
    }
    return vec3<f32>(a + ab * t, t);
}

// The closest point on a polyline approximation of the cubic bezier to `p` (xy), and the curve
// parameter t (0..1, for the gradient lerp) at that point (z). A closed-form closest-point-on-a-
// cubic doesn't exist, so this samples the curve into BEZIER_SAMPLES segments and measures
// distance to each *segment* -- not just to the sampled vertices, which leaves gaps wherever the
// true curve passes closer to a pixel than either neighboring vertex does, breaking the line into
// dots. At this link count (dozens, not thousands) the extra per-segment work is cheap enough.
fn closest_on_bezier(link: GpuLink, p: vec2<f32>) -> vec3<f32> {
    var prev = link.start;
    var prev_t = 0.0;
    var best_point = link.start;
    var best_t = 0.0;
    var best_dist = distance(p, link.start);

    for (var i = 1u; i <= BEZIER_SAMPLES; i++) {
        let t = f32(i) / f32(BEZIER_SAMPLES);
        let curr = bezier_point(link.start, link.control_a, link.control_b, link.end, t);

        let on_segment = closest_on_segment(p, prev, curr);
        let d = distance(p, on_segment.xy);
        if d < best_dist {
            best_dist = d;
            best_point = on_segment.xy;
            best_t = mix(prev_t, t, on_segment.z);
        }

        prev = curr;
        prev_t = t;
    }

    return vec3<f32>(best_point, best_t);
}

// The closest point on this link's 3-segment "subway" step path (start -> control_a ->
// control_b -> end, each a straight run) to `p` (xy), and the path parameter t (0..1, one third
// per segment, for the gradient lerp) at that point (z). Naive: sharp corners, and no awareness
// of other nodes the path might run straight through -- see `LinkCurve`'s docs.
fn closest_on_subway(link: GpuLink, p: vec2<f32>) -> vec3<f32> {
    let a = closest_on_segment(p, link.start, link.control_a);
    let b = closest_on_segment(p, link.control_a, link.control_b);
    let c = closest_on_segment(p, link.control_b, link.end);

    let da = distance(p, a.xy);
    let db = distance(p, b.xy);
    let dc = distance(p, c.xy);

    if da <= db && da <= dc {
        return vec3<f32>(a.xy, a.z / 3.0);
    } else if db <= dc {
        return vec3<f32>(b.xy, (1.0 + b.z) / 3.0);
    } else {
        return vec3<f32>(c.xy, (2.0 + c.z) / 3.0);
    }
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let screen_px = links_view.view.xy + in.uv * links_view.extent;

    var out_color = vec4<f32>(0.0);
    let active_count = min(u32(links_view.view.w), arrayLength(&links));
    for (var i = 0u; i < active_count; i++) {
        let link = links[i];
        let card = links_view.view.z;
        if card >= 0.0 && link.owner_cards.x != card && link.owner_cards.y != card {
            continue; // this quad's card isn't either end of this link
        }

        var closest: vec3<f32>;
        if link.params.x > 0.5 {
            closest = closest_on_subway(link, screen_px);
        } else {
            closest = closest_on_bezier(link, screen_px);
        }
        let t = closest.z;
        let dist = distance(screen_px, closest.xy);

        let half_thickness = link.params.z * 0.5;
        let mask = 1.0 - smoothstep(half_thickness - 0.75, half_thickness + 0.75, dist);
        if mask <= 0.0 {
            continue;
        }

        var color = mix(link.start_color, link.end_color, t);
        if link.params.y > 0.5 {
            // Risky: same gradient as Cast, mixed toward an amber warning tint.
            color = mix(color, vec4<f32>(1.0, 0.65, 0.1, color.a), 0.5);
        }
        out_color = mix(out_color, color, mask * color.a);
    }

    return out_color;
}
