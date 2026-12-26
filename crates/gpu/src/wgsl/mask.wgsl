// Mask evaluation (`lightcraft_pipeline::masks`): one component shape → `c`, then combined into
// the mask's alpha plane. Bindings: img (rgb, pre-exposure), log_l, aux (shape data), c, alpha.

// Position of output pixel (x, y) in long-edge units: P[4..10] = affine (a, b, c, d, e, f).
fn pos(x: u32, y: u32) -> vec2<f32> {
    let px = f32(x) + 0.5;
    let py = f32(y) + 0.5;
    return vec2<f32>(pf(4u) * px + pf(6u) * py + pf(8u), pf(5u) * px + pf(7u) * py + pf(9u));
}

// P: w, h, kind, invert, affine[6], then per kind:
//   0 linear: a.xy, d.xy, |d|²         1 radial: centre.xy, cos, sin, rx, ry, feather, invert
//   2 luminance range: lo, hi, lo feather, hi feather, ev
//   3 colour range: tol, gain, sample count (OkLab triples in aux), grain free, grain step (px), flat
//     variance (grain free: log_l holds the blurred `select_lab`, then the grain level, `range_level`:
//     `masks::RangePlanes`, process V36, `masks::color_range_grain_free`)
//   4 brush: stroke count (stroke records + dabs in aux)
// `masks::chromaticity` of pixel i.
fn chroma_at(i: u32) -> vec3<f32> {
    let c = vec3<f32>(img[3u * i], img[3u * i + 1u], img[3u * i + 2u]);
    return c / max(lum2020(c), 1e-6);
}

// `masks::auto_similarity`.
fn auto_similarity(l: f32, ch: vec3<f32>, rl: f32, rch: vec3<f32>) -> f32 {
    let dl = (l - rl) / AUTO_TOL_EV;
    let dc = length(ch - rch) / AUTO_TOL_CHROMA;
    return 1.0 - sstep(0.5, 1.0, sqrt(dl * dl + dc * dc));
}

@compute @workgroup_size(16, 16)
fn shape(@builtin(global_invocation_id) g: vec3<u32>) {
    shape_impl(g, false);
}

// Separate entry points keep the dab stride constant in the inner loop.
@compute @workgroup_size(16, 16)
fn shape_pressure(@builtin(global_invocation_id) g: vec3<u32>) {
    shape_impl(g, true);
}

fn shape_impl(g: vec3<u32>, varying_pressure: bool) {
    let w = pu(0u);
    let h = pu(1u);
    if (g.x >= w || g.y >= h) {
        return;
    }
    let i = g.y * w + g.x;
    let kind = pu(2u);
    var v = 0.0;
    if (kind == 0u) {
        let p = pos(g.x, g.y);
        let a = vec2<f32>(pf(10u), pf(11u));
        let d = vec2<f32>(pf(12u), pf(13u));
        let t = dot(p - a, d) / pf(14u);
        v = 1.0 - sstep(0.0, 1.0, t);
    } else if (kind == 1u) {
        let p = pos(g.x, g.y);
        let d = p - vec2<f32>(pf(10u), pf(11u));
        let co = pf(12u);
        let s = pf(13u);
        let x = d.x * co - d.y * s;
        let y = d.x * s + d.y * co;
        let qx = x / pf(14u);
        let qy = y / pf(15u);
        let r = sqrt(qx * qx + qy * qy);
        let f = pf(16u);
        v = 1.0 - sstep(1.0 - max(f, 0.01), 1.0, r);
        if (pu(17u) != 0u) {
            v = 1.0 - v;
        }
    } else if (kind == 2u) {
        let lo = pf(10u);
        let hi = pf(11u);
        let y = clamp((log_l[i] + pf(14u) + 8.0) / 12.0, 0.0, 1.0);
        v = sstep(lo - pf(12u), lo, y) * (1.0 - sstep(hi, hi + pf(13u), y));
    } else if (kind == 3u) {
        let tol = pf(10u);
        let gain = pf(11u);
        let c = vec3<f32>(img[3u * i], img[3u * i + 1u], img[3u * i + 2u]) * gain;
        let lab = oklab(c / (1.0 + c));
        var best = 3.402823e38;
        for (var k = 0u; k < pu(12u); k++) {
            best = min(best, range_dist(lab, vec3<f32>(aux[3u * k], aux[3u * k + 1u], aux[3u * k + 2u])));
        }
        if (pu(13u) != 0u && best > tol * 0.5) {
            // the pixel as it is or without its grain, whichever is nearer
            let soft = grain_free(lab, g.x, g.y, pu(14u), pf(15u));
            for (var k = 0u; k < pu(12u); k++) {
                best = min(best, range_dist(soft, vec3<f32>(aux[3u * k], aux[3u * k + 1u], aux[3u * k + 2u])));
            }
        }
        v = 1.0 - sstep(tol * 0.5, tol, best);
    } else if (kind == 4u) {
        // stroke record: dab offset, dab count, r, hard, density, erase, bbox x0 y0 x1 y1, auto,
        // the edge feathered by stroke (process V16: build-up times the highest dab falloff)
        let px = f32(g.x) + 0.5;
        let py = f32(g.y) + 0.5;
        let lp = log_l[i];
        let chp = chroma_at(i);
        let stride = select(3u, 5u, varying_pressure);
        for (var k = 0u; k < pu(10u); k++) {
            let o = 12u * k;
            let auto_mask = aux[o + 10u] != 0.0;
            let by_stroke = aux[o + 11u] != 0.0;
            if (px < aux[o + 6u] || py < aux[o + 7u] || px > aux[o + 8u] || py > aux[o + 9u]) {
                continue;
            }
            let off = u32(aux[o]);
            let cnt = u32(aux[o + 1u]);
            let stroke_r = aux[o + 2u];
            let stroke_hard = aux[o + 3u];
            var keep = 1.0;
            var edge = 0.0;
            for (var dab = 0u; dab < cnt; dab++) {
                // dab record: centre x, y, flow, and (with varying pressure) radius and hard core
                let j = off + stride * dab;
                let x = aux[j];
                let y = aux[j + 1u];
                let dx = px - x;
                let dy = py - y;
                let flow = aux[j + 2u];
                var r = stroke_r;
                var hard = stroke_hard;
                if (varying_pressure) {
                    r = aux[j + 3u];
                    hard = aux[j + 4u];
                }
                let dd = sqrt(dx * dx + dy * dy);
                if (dd > r) {
                    continue;
                }
                var a = 1.0;
                if (dd > hard) {
                    a = 1.0 - sstep(hard, r, dd);
                }
                var sim = 1.0;
                if (auto_mask) {
                    let rx = min(u32(max(floor(x), 0.0)), w - 1u);
                    let ry = min(u32(max(floor(y), 0.0)), h - 1u);
                    let ri = ry * w + rx;
                    sim = auto_similarity(lp, chp, log_l[ri], chroma_at(ri));
                }
                if (by_stroke) {
                    // masks::feather_dab (never an Auto Mask stroke): the build-up grows by the flow,
                    // the edge keeps the highest falloff; a dab with no Flow changes neither
                    if (flow > 0.0) {
                        keep *= 1.0 - flow;
                        edge = max(edge, a);
                    }
                } else {
                    keep *= 1.0 - a * sim * flow;
                }
            }
            var sa = min(1.0 - keep, aux[o + 4u]);
            if (by_stroke) {
                // masks::stroke_coverage
                sa = min((1.0 - keep) * edge, aux[o + 4u]);
            }
            if (aux[o + 5u] != 0.0) {
                v = v * (1.0 - sa);
            } else {
                v = max(v, sa);
            }
        }
    }
    if (pu(3u) != 0u) {
        v = 1.0 - v;
    }
    c[i] = v;
}

// Combine `c` into mask plane P[2]: P[3] = 0 copy, 1 add (max), 2 subtract, 3 intersect.
@compute @workgroup_size(256)
fn combine(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = lin_index(g, nw);
    let n = pu(0u);
    if (i >= n) {
        return;
    }
    let j = pu(2u) * n + i;
    let op = pu(3u);
    let a = alpha[j];
    let v = c[i];
    if (op == 0u) {
        alpha[j] = v;
    } else if (op == 1u) {
        alpha[j] = max(a, v);
    } else if (op == 2u) {
        alpha[j] = a * (1.0 - v);
    } else {
        alpha[j] = a * v;
    }
}

// `masks::color_range_distance`: a, b at full weight, L at a quarter.
fn range_dist(c: vec3<f32>, s: vec3<f32>) -> f32 {
    let d = c - s;
    return sqrt(d.y * d.y + d.z * d.z + 0.25 * (d.x * d.x));
}

// The variance of the `masks::RangePlanes` window centred on (x, y), clamped to the frame (log_l: the
// mean colours, three floats a pixel, then the mean squares).
fn window_variance(x: i32, y: i32) -> f32 {
    let i = u32(clamp(y, 0, i32(pu(1u)) - 1)) * pu(0u) + u32(clamp(x, 0, i32(pu(0u)) - 1));
    let m = vec3<f32>(log_l[3u * i], log_l[3u * i + 1u], log_l[3u * i + 2u]);
    return max(log_l[3u * pu(0u) * pu(1u) + i] - dot(m, m), 0.0);
}

// `masks::RangePlanes::grain_free`: pixel (x, y) of selection colour `lab` without its grain, `o` the grain
// step, `flat` the flat window's variance.
fn grain_free(lab: vec3<f32>, x: u32, y: u32, o: u32, flat: f32) -> vec3<f32> {
    let xi = i32(x);
    let yi = i32(y);
    let oi = i32(o);
    let own = window_variance(xi, yi);
    // (bounded by the photo's grain level, after the planes)
    let level = log_l[4u * pu(0u) * pu(1u)];
    let sides = min(min(min(window_variance(xi - oi, yi), window_variance(xi + oi, yi)), min(window_variance(xi, yi - oi), window_variance(xi, yi + oi))), level);
    let keep = (own - min(own, sides)) / (own + flat);
    let i = y * pu(0u) + x;
    let soft = vec3<f32>(log_l[3u * i] + 0.5, log_l[3u * i + 1u], log_l[3u * i + 2u]);
    return soft + keep * (lab - soft);
}

// `masks::RangePlanes::level`: the photo's grain level → alpha[0], from the planes in log_l (one workgroup).
// P: w, h, grid (windows across and down), the share to reach (f32), lowest bin (`f32` bits >> 21), bins (at most
// 192), bound (f32), black (f32: windows whose mean lightness is no more are left out).
var<workgroup> level_bins: array<atomic<u32>, 192>;

@compute @workgroup_size(256)
fn range_level(@builtin(local_invocation_index) t: u32) {
    if (t < 192u) {
        atomicStore(&level_bins[t], 0u);
    }
    workgroupBarrier();
    let n = pu(2u);
    let low = pu(4u);
    let last = min(pu(5u), 192u) - 1u;
    for (var k = t; k < n * n; k += 256u) {
        let x = (2u * (k % n) + 1u) * pu(0u) / (2u * n);
        let y = (2u * (k / n) + 1u) * pu(1u) / (2u * n);
        let i = y * pu(0u) + x;
        if (log_l[3u * i] + 0.5 <= pf(7u)) {
            continue;
        }
        let b = min(max(bitcast<u32>(window_variance(i32(x), i32(y))) >> 21u, low) - low, last);
        atomicAdd(&level_bins[b], 1u);
    }
    workgroupBarrier();
    if (t == 0u) {
        var total = 0u;
        for (var b = 0u; b <= last; b++) {
            total += atomicLoad(&level_bins[b]);
        }
        let want = max(u32(ceil(f32(total) * pf(3u))), 1u);
        var seen = 0u;
        var level = 0.0;
        for (var b = 0u; b <= last; b++) {
            seen += atomicLoad(&level_bins[b]);
            if (seen >= want) {
                if (b > 0u) {
                    level = pf(6u) * bitcast<f32>((b + low + 1u) << 21u);
                }
                break;
            }
        }
        alpha[0] = level;
    }
}

// The selection-space OkLab a colour range compares (`masks::RangePlanes`: L less 0.5) → `alpha`, three
// floats a pixel, and its squared norm → `c`: P[0] = pixel count, P[1] = exposure gain.
@compute @workgroup_size(256)
fn select_lab(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = lin_index(g, nw);
    if (i >= pu(0u)) {
        return;
    }
    let rgb = vec3<f32>(img[3u * i], img[3u * i + 1u], img[3u * i + 2u]) * pf(1u);
    let lab = oklab(rgb / (1.0 + rgb)) - vec3<f32>(0.5, 0.0, 0.0);
    alpha[3u * i] = lab.x;
    alpha[3u * i + 1u] = lab.y;
    alpha[3u * i + 2u] = lab.z;
    c[i] = dot(lab, lab);
}

// Finish mask plane P[2]: P[3] = invert, P[4] = amount (applied when ≠ 1).
@compute @workgroup_size(256)
fn finalize(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = lin_index(g, nw);
    let n = pu(0u);
    if (i >= n) {
        return;
    }
    let j = pu(2u) * n + i;
    var a = alpha[j];
    if (pu(3u) != 0u) {
        a = 1.0 - a;
    }
    let amt = pf(4u);
    if (abs(amt - 1.0) > 1e-6) {
        a = a * amt;
    }
    alpha[j] = a;
}
