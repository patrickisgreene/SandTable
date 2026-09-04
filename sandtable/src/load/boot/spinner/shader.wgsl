// Fullscreen node-graph spinner
// Nodes move in repetitive orbits/bobs.
// Edges are curved (quadratic Bezier) that follow the nodes
// but also bend independently over time.

#import bevy_render::globals::Globals
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct GraphSpinner {
    uv_scale: f32,
    node_count: f32,
    edge_count: f32,
    node_size_scale: f32,
    edge_color: vec4<f32>,
    background_color: vec4<f32>,
    alpha: f32
}

// These bindings are provided by Bevy's UI material pipeline.
@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> settings: GraphSpinner;

// ---------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------

fn rotate(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn sd_circle(p: vec2<f32>, r: f32) -> f32 {
    return length(p) - r;
}

fn sd_round_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

// Returns the signed distances to a node's body and header, respectively.
// The two overlapping boxes leave a visible divider while forming one card.
fn sd_node(
    p: vec2<f32>,
    half_size: vec2<f32>,
    header_height: f32,
    corner_radius: f32,
) -> vec2<f32> {
    let header_half_size = vec2<f32>(half_size.x, header_height * 0.5);
    let header_center = vec2<f32>(0.0, -half_size.y + header_half_size.y);
    let body_half_size = vec2<f32>(half_size.x, half_size.y - header_half_size.y);
    let body_center = vec2<f32>(0.0, header_half_size.y);

    return vec2<f32>(
        sd_round_box(p - body_center, body_half_size, corner_radius),
        sd_round_box(p - header_center, header_half_size, corner_radius),
    );
}

// Stable pseudo-random values for nodes, keyed by their index.
fn node_random(i: i32) -> vec2<f32> {
    let seed = f32(i);
    return fract(sin(vec2<f32>(seed, seed + 17.0))
        * vec2<f32>(43758.5453, 24634.6345));
}

fn node_half_size(i: i32) -> vec2<f32> {
    let random = node_random(i) * settings.node_size_scale;
    return vec2<f32>(
        mix(0.045, 0.085, random.x),
        mix(0.030, 0.052, random.y),
    );
}

// Feathers dark-theme accent colors (linear space), reused so the spinner's node headers
// read as "the same app" rather than an arbitrary rainbow.
fn node_header_color(i: i32) -> vec3<f32> {
    let color_index = i32(node_random(i).x * 4.0);
    switch color_index {
        case 0: { return vec3<f32>(0.4072, 0.0513, 0.0823); } // palette::X_AXIS (#AB4051)
        case 1: { return vec3<f32>(0.1095, 0.2664, 0.0030); } // palette::Y_AXIS (#5D8D0A)
        case 2: { return vec3<f32>(0.0152, 0.1170, 0.3663); } // palette::Z_AXIS (#2160A3)
        default: { return vec3<f32>(0.0144, 0.1559, 0.5841); } // palette::ACCENT (#206EC9)
    }
}

// Approximate distance to a quadratic Bézier curve
// (good enough for thin glowing edges)
fn sd_bezier(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    // Simple subdivision approximation – works well for visual thickness
    var min_d = 1e10;
    let steps = 12;
    var prev = a;
    for (var i = 1; i <= steps; i++) {
        let t = f32(i) / f32(steps);
        let u = 1.0 - t;
        let cur = u * u * a + 2.0 * u * t * b + t * t * c;
        // distance to segment
        let pa = p - prev;
        let ba = cur - prev;
        let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
        min_d = min(min_d, length(pa - ba * h));
        prev = cur;
    }
    return min_d;
}

const GOLDEN_ANGLE: f32 = 2.399963; // radians, ~137.5 degrees

// Base (rest) positions of the nodes. The first six keep their original hand-placed spots.
// Anything beyond that (`node_count` > 6) used to fall through to the origin, so extra nodes
// all bunched up and "orbited" each other in the middle instead of spreading across the
// field. Instead, extra nodes are placed on a phyllotaxis (sunflower-seed) spiral, which
// fills a disc evenly for any count with no extra per-index cases needed.
fn base_pos(i: i32) -> vec2<f32> {
    switch i {
        case 0: { return vec2(-0.38,  0.28); }
        case 1: { return vec2( 0.00,  0.42); }
        case 2: { return vec2( 0.38,  0.28); }
        case 3: { return vec2(-0.28, -0.12); }
        case 4: { return vec2( 0.28, -0.12); }
        case 5: { return vec2( 0.00, -0.42); }
        default: {
            let extra_count = max(i32(settings.node_count) - 6, 1);
            let extra_index = i - 6;
            let radius = mix(0.20, 0.46, sqrt((f32(extra_index) + 0.5) / f32(extra_count)));
            let angle = f32(extra_index) * GOLDEN_ANGLE;
            return vec2<f32>(cos(angle), sin(angle)) * radius;
        }
    }
}

// Per-node animation parameters (frequency + phase + amplitude)
fn node_anim(i: i32, t: f32) -> vec2<f32> {
    // Different frequencies / phases so nodes feel independent
    let freq = 0.7 + f32(i) * 0.18;
    let phase = f32(i) * 1.3;
    let amp = 0.07 + f32(i % 3) * 0.015;

    // Combination of circular orbit + vertical bob
    let angle = t * freq + phase;
    let orbit = vec2(cos(angle), sin(angle * 1.3)) * amp;
    let bob   = vec2(0.0, sin(t * (freq * 1.7) + phase * 2.0) * amp * 0.6);

    return orbit + bob;
}

// Animated node position
fn node_pos(i: i32, t: f32) -> vec2<f32> {
    return base_pos(i) + node_anim(i, t);
}

// Edge connectivity (node indices). The first seven keep their original hand-placed pairs.
// Anything beyond that used to fall through to (0, 0) -- a degenerate, invisible edge -- so
// it didn't scale with `edge_count` either. Extra edges are generated deterministically from
// the index instead, connecting to a pseudo-random (but stable) other node.
fn edge(i: i32) -> vec2<i32> {
    switch i {
        case 0: { return vec2(0, 1); }
        case 1: { return vec2(1, 2); }
        case 2: { return vec2(0, 3); }
        case 3: { return vec2(2, 4); }
        case 4: { return vec2(3, 5); }
        case 5: { return vec2(4, 5); }
        case 6: { return vec2(1, 5); }
        default: {
            let node_count = i32(settings.node_count);
            if (node_count <= 1) {
                return vec2<i32>(0, 0);
            }
            let a = i % node_count;
            // Offset the seed so edge indices don't reuse the same randomness as node indices.
            let r = node_random(i + 1000);
            let step = 1 + i32(r.x * f32(node_count - 1));
            let b = (a + step) % node_count;
            return vec2<i32>(a, b);
        }
    }
}

// Control point for the quadratic curve of an edge.
// It follows the midpoint of the two nodes but also
// bends independently with its own animation.
fn edge_control(i: i32, a: vec2<f32>, b: vec2<f32>, t: f32) -> vec2<f32> {
    let mid = (a + b) * 0.5;

    // Direction perpendicular to the edge
    let dir = normalize(b - a);
    let perp = vec2(-dir.y, dir.x);

    // Independent bending amplitude + frequency per edge
    let bend_amp = 0.09 + f32(i % 3) * 0.025;
    let bend_freq = 0.9 + f32(i) * 0.22;
    let bend_phase = f32(i) * 2.1;

    let bend = sin(t * bend_freq + bend_phase) * bend_amp;

    // Slight extra drift so the control point also moves a little
    let drift = vec2(
        cos(t * 0.6 + f32(i)) * 0.03,
        sin(t * 0.8 + f32(i) * 1.4) * 0.03
    );

    return mid + perp * bend + drift;
}

// ---------------------------------------------------------------
// Fragment
// ---------------------------------------------------------------

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // Centre + aspect correction
    let aspect = 16.0 / 9.0;
    var uv = in.uv * 2.0 - 1.0;
    uv.x *= aspect;
    uv *= settings.uv_scale;

    // Scale the graph
    let scale = 1.55;
    let p = uv / scale;

    let t = globals.time;

    // Background
    var col = settings.background_color.rgb;

    // ----- Curved edges -----
    let edge_thickness = 0.011;

    for (var i = 0; i < i32(settings.edge_count); i++) {
        let e = edge(i);
        let a = node_pos(e.x, t);
        let b = node_pos(e.y, t);
        let c = edge_control(i, a, b, t);

        let d = sd_bezier(p, a, c, b);
        let alpha = smoothstep(edge_thickness, edge_thickness * 0.25, d);
        col = mix(col, settings.edge_color.rgb, alpha * 0.9);

        // Soft glow along the curve
        let glow = exp(-d * 22.0) * 0.22;
        col += settings.edge_color.rgb * glow;
    }

    // ----- Nodes -----
    let node_fill = vec3(0.0232, 0.0232, 0.0273);    // palette::GRAY_1 (#2A2A2E), pane bg
    let node_outline = vec3(0.0529, 0.0529, 0.0545); // palette::WARM_GRAY_1 (#414142), border

    for (var i = 0; i < i32(settings.node_count); i++) {
        let n = node_pos(i, t);
        let half_size = node_half_size(i);
        let header_color = node_header_color(i);
        let header_height = min(half_size.y * 0.75, 0.028);
        let d = sd_node(p - n, half_size, header_height, 0.012);
        let shape_distance = min(d.x, d.y);
        let outline_distance = min(abs(d.x), abs(d.y));

        // Dark card surfaces and a fine outline for the outer edge and header divider.
        let fill = smoothstep(0.0, -0.003, shape_distance);
        let header_fill = smoothstep(0.0, -0.003, d.y);
        let outline = 1.0 - smoothstep(0.004, 0.010, outline_distance);

        col = mix(col, node_fill, fill * 0.9);
        col = mix(col, header_color, header_fill * 0.95);
        col = mix(col, node_outline, outline);
    }

    // Soft vignette
    //let vignette = 1.0 - smoothstep(0.75, 1., length(uv));
    //col *= vignette;

    return vec4(col, settings.alpha);
}