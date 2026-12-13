use crate::{Goal, SegmentShape, Stadium, Vec2};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Basis {
    a: Vec2,
    t: Vec2,
    n: Vec2,
    len: f64,
}
impl Basis {
    fn local(self, p: Vec2) -> Vec2 {
        let v = p - self.a;
        Vec2::new(v.dot(self.t), v.dot(self.n))
    }
    fn world(self, p: Vec2) -> Vec2 {
        self.a + self.t * p.x + self.n * p.y
    }
}
struct Shape {
    points: Vec<Vec2>,
    corners: Vec<Vec2>,
    segments: Vec<usize>,
}

fn edge(map: &Stadium, index: usize, from: usize) -> Vec<Vec2> {
    let s = &map.segments[index];
    let (a, b) = match s.shape {
        SegmentShape::Line { v0, v1, .. } | SegmentShape::Arc { v0, v1, .. } => (v0, v1),
    };
    let mut out = vec![a, b];
    if let SegmentShape::Arc { center, radius, .. } = s.shape {
        let start = (a - center).angle();
        let mut da = (b - center).angle() - start;
        if da < 0. {
            da += std::f64::consts::TAU;
        }
        if radius < 1e5 && da <= 6.28 {
            let n = ((da * radius / 5.).ceil() as usize).clamp(2, 48);
            out = (0..=n)
                .map(|i| center + Vec2::from_angle(start + da * i as f64 / n as f64) * radius)
                .collect();
            out[0] = a;
            out[n] = b;
        }
    }
    if map.vertexes[from].position != a {
        out.reverse();
    }
    out
}

fn find(map: &Stadium, g: Basis, tol: f64) -> Option<Shape> {
    let eps = 1.5f64.max(0.02 * g.len);
    let sd = eps.max(tol).max(0.1 * g.len);
    let sr = (0.35 * g.len).min(16f64.max(0.12 * g.len + tol));
    let depth = 80f64.max(1.8 * g.len);
    let mut adj = vec![Vec::new(); map.vertexes.len()];
    let mut starts = Vec::new();
    let uv: Vec<_> = map.vertexes.iter().map(|v| g.local(v.position)).collect();
    for (i, s) in map.segments.iter().enumerate() {
        for (j, id) in [s.v0, s.v1].into_iter().enumerate() {
            if j == 1 && id == s.v0 {
                continue;
            }
            let v = uv[id];
            if adj[id].is_empty()
                && v.y >= -eps
                && v.y <= depth
                && (map.vertexes[id].position.distance_sq(g.a) <= sr * sr
                    || v.x.abs() <= sd
                    || (v.x - g.len).abs() <= sd
                    || (v.y <= sd && v.x >= -sd && v.x <= g.len + sd))
            {
                starts.push(id);
            }
            adj[id].push(i);
        }
    }
    let mut q: VecDeque<_> = starts.iter().copied().collect();
    let mut seen = vec![false; adj.len()];
    for &v in &starts {
        seen[v] = true;
    }
    let mut accepted = vec![false; map.segments.len()];
    let mut segments = Vec::new();
    let mut order = Vec::new();
    let mut linked = vec![false; adj.len()];
    while let Some(v) = q.pop_front() {
        for &i in &adj[v] {
            if accepted[i] {
                continue;
            }
            let s = &map.segments[i];
            let w = if s.v0 == v { s.v1 } else { s.v0 };
            let a = uv[v];
            let b = uv[w];
            if b.y < -eps
                || a.y < -eps
                || (b.y.abs() <= eps && a.y.abs() <= eps)
                || b.y > depth
                || (b.x - 0.5 * g.len).abs() > 1.8 * g.len
            {
                continue;
            }
            accepted[i] = true;
            segments.push(i);
            for id in [s.v0, s.v1] {
                if !linked[id] {
                    order.push(id);
                    linked[id] = true;
                }
            }
            if b.y > eps && !seen[w] {
                seen[w] = true;
                q.push_back(w);
            }
        }
    }
    let closest = |x| {
        starts
            .iter()
            .copied()
            .filter(|&v| linked[v])
            .min_by(|&a, &b| {
                uv[a]
                    .distance_sq(Vec2::new(x, 0.))
                    .total_cmp(&uv[b].distance_sq(Vec2::new(x, 0.)))
            })
    };
    let src = closest(0.)?;
    let dst = closest(g.len)?;
    if src == dst {
        return None;
    }
    let mut dist = vec![f64::INFINITY; adj.len()];
    let mut prev = vec![None; adj.len()];
    let mut done = vec![false; adj.len()];
    dist[src] = 0.;
    loop {
        let u = order
            .iter()
            .copied()
            .filter(|&v| !done[v] && dist[v].is_finite())
            .min_by(|&a, &b| dist[a].total_cmp(&dist[b]))?;
        if u == dst {
            break;
        }
        done[u] = true;
        for &i in &adj[u] {
            if !accepted[i] {
                continue;
            }
            let s = &map.segments[i];
            let v = if s.v0 == u { s.v1 } else { s.v0 };
            let cost =
                dist[u] + (map.vertexes[u].position.distance(map.vertexes[v].position) + 0.001);
            if !done[v] && cost < dist[v] {
                dist[v] = cost;
                prev[v] = Some((u, i));
            }
        }
    }
    let mut chain = Vec::new();
    let mut cur = dst;
    while cur != src {
        let (u, i) = prev[cur]?;
        chain.push((u, i, cur));
        cur = u;
    }
    chain.reverse();
    let mut points: Vec<Vec2> = Vec::new();
    let mut corners = Vec::new();
    for (k, (u, i, v)) in chain.into_iter().enumerate() {
        for p in edge(map, i, u)
            .into_iter()
            .skip(usize::from(k != 0))
            .map(|p| g.local(p))
        {
            if p.is_finite()
                && !points
                    .last()
                    .is_some_and(|q| (q.x - p.x).abs() + (q.y - p.y).abs() < 0.02)
            {
                points.push(p);
            }
        }
        if v != dst {
            corners.push(uv[v]);
        }
    }
    if points.len() < 2 {
        return None;
    }
    if points[0].x > 1. {
        points.insert(0, Vec2::new(0., points[0].y));
    } else {
        points[0].x = 0.;
    }
    let end = points.last_mut()?;
    if end.x < g.len - 1. {
        let y = end.y;
        points.push(Vec2::new(g.len, y));
    } else {
        end.x = g.len;
    }
    Some(Shape {
        points,
        corners,
        segments,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct NetNode {
    pub pos: Vec2,
    pub prev: Vec2,
    pub pinned: bool,
    rest: Vec2,
}
#[derive(Clone, Copy)]
struct Column {
    mouth: Vec2,
    back: Vec2,
}
pub struct GoalNet {
    g: Basis,
    pub nx: usize,
    pub ny: usize,
    pub nodes: Vec<NetNode>,
    cols: Vec<Column>,
    pub contour: Vec<Vec2>,
    pub corners: Vec<Vec2>,
    pub segments: Vec<usize>,
    pub post: f64,
    pub depth: f64,
    umin: f64,
    umax: f64,
    pub sleeping: bool,
}
#[derive(Clone, Copy)]
pub struct NetBall {
    pub pos: Vec2,
    pub delta: Vec2,
    pub radius: f64,
}
impl GoalNet {
    pub fn mouth(&self) -> (Vec2, Vec2) {
        (self.g.a, self.g.a + self.g.t * self.g.len)
    }
    pub fn normal(&self) -> Vec2 {
        self.g.n
    }
    pub fn length(&self) -> f64 {
        self.g.len
    }
    pub fn depth_at(&self, p: Vec2) -> f64 {
        self.g.local(p).y
    }
    pub fn build(map: &Stadium, goal: &Goal) -> Option<Self> {
        let post_near = |p| {
            map.discs
                .iter()
                .filter(|d| {
                    d.radius > 0.
                        && d.inv_mass == 0.
                        && d.radius <= 40.
                        && d.pos.distance_sq(p) <= (d.radius * 2.5).max(8.).powi(2)
                })
                .min_by(|a, b| a.pos.distance_sq(p).total_cmp(&b.pos.distance_sq(p)))
        };
        let p0 = post_near(goal.p0);
        let p1 = post_near(goal.p1);
        let len = goal.p0.distance(goal.p1);
        if len <= 4. || !len.is_finite() {
            return None;
        }
        let r = p0.map_or(0., |p| p.radius).max(p1.map_or(0., |p| p.radius));

        let t = (goal.p1 - goal.p0) / len;
        let n = t.perp();
        let tol = (r + 2.).max(4.).min(len * 0.15);
        let painted = map
            .segments
            .iter()
            .filter(|s| s.vis)
            .filter_map(|s| {
                let SegmentShape::Line { v0, v1, .. } = s.shape else {
                    return None;
                };
                let (v0, v1) = (v0 - goal.p0, v1 - goal.p0);
                let (u, v) = (t.dot(v0), t.dot(v1));
                let (d, e) = (n.dot(v0), n.dot(v1));
                (u.min(v) <= tol
                    && u.max(v) >= len - tol
                    && (e - d).abs() < 0.5
                    && d.abs().max(e.abs()) <= tol)
                    .then_some(0.5 * (d + e))
            })
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let paired = p0.zip(p1).and_then(|(a, b)| {
            let (a, b) = (a.pos - goal.p0, b.pos - goal.p1);
            (a.distance(b) < 1.).then_some(n.dot((a + b) * 0.5))
        });
        let a = goal.p0 + n * painted.or(paired).unwrap_or(0.);
        let post = if r > 0. {
            r
        } else {
            (len * 0.04).clamp(3., 9.)
        };
        let mut n = n;
        if n.dot(a + t * (0.5 * len)) < 0. {
            n = -n;
        }
        let outward = Basis { a, t, n, len };
        let inward = Basis { n: -n, ..outward };
        let tol = if r > 0. { r + 2. } else { (0.04 * len).max(2.) };
        let (g, shape) = if let Some(s) = find(map, outward, tol) {
            (outward, s)
        } else if let Some(s) = find(map, inward, tol) {
            (inward, s)
        } else {
            let d = (len * 0.32).max(12.);
            let corners = vec![Vec2::new(0., d), Vec2::new(len, d)];
            (
                outward,
                Shape {
                    points: vec![Vec2::ZERO, corners[0], corners[1], Vec2::new(len, 0.)],
                    corners,
                    segments: vec![],
                },
            )
        };
        let mut path = vec![Vec2::ZERO];
        path.extend_from_slice(&shape.points);
        path.push(Vec2::new(len, 0.));
        let depth = path.iter().map(|p| p.y).fold(0., f64::max);
        if depth <= 1. || !depth.is_finite() {
            return None;
        }
        let step = (path.windows(2).map(|s| s[0].distance(s[1])).sum::<f64>() / 60.).max(6.);
        let ny = ((depth / 5.).round() + 1.).clamp(6., 16.) as usize;
        let mut samples = Vec::new();
        for seg in path.windows(2) {
            let length = seg[0].distance(seg[1]);
            if length <= 0.001 {
                continue;
            }
            let parts = (length / step).ceil().max(1.) as usize;

            if samples.len() + parts > 2048 {
                return None;
            }
            samples.extend((0..parts).map(|i| seg[0].lerp(seg[1], i as f64 / parts as f64)));
        }
        samples.push(*path.last()?);
        let nx = samples.len();
        if nx < 2 {
            return None;
        }
        let inside = |p: Vec2| {
            let mut last = *path.last().unwrap();
            let mut result = false;
            for &a in &path {
                if (a.y > p.y) != (last.y > p.y)
                    && p.x < (last.x - a.x) * (p.y - a.y) / (last.y - a.y) + a.x
                {
                    result = !result;
                }
                last = a;
            }
            result
        };
        let mut nodes = Vec::with_capacity(nx * ny);
        let mut cols = Vec::with_capacity(nx);
        for (i, p) in samples.into_iter().enumerate() {
            let visible = |x| (1..5).all(|k| inside(Vec2::new(x, 0.).lerp(p, f64::from(k) / 5.)));
            let mut u = p.x.clamp(0., len);
            if p.x != 0. && p.x != len && !visible(u) {
                for k in 1..=64 {
                    let ds = len * f64::from(k) / 64.;
                    if u + ds <= len && visible(u + ds) {
                        u += ds;
                        break;
                    }
                    if u - ds >= 0. && visible(u - ds) {
                        u -= ds;
                        break;
                    }
                }
            }
            let mouth = g.world(Vec2::new(u, 0.));
            let back = g.world(p);
            cols.push(Column { mouth, back });
            for j in 0..ny {
                let pos = mouth.lerp(back, j as f64 / (ny - 1) as f64);
                nodes.push(NetNode {
                    pos,
                    prev: pos,
                    rest: pos,
                    pinned: i == 0 || i + 1 == nx || j == 0 || j + 1 == ny,
                });
            }
        }
        Some(Self {
            g,
            nx,
            ny,
            nodes,
            cols,
            contour: shape.points.into_iter().map(|p| g.world(p)).collect(),
            corners: shape.corners.into_iter().map(|p| g.world(p)).collect(),
            segments: shape.segments,
            post,
            depth,
            umin: path.iter().map(|p| p.x).fold(0., f64::min),
            umax: path.iter().map(|p| p.x).fold(len, f64::max),
            sleeping: true,
        })
    }

    pub fn near(&self, ball: NetBall) -> bool {
        let a = self.g.local(ball.pos);
        let b = self.g.local(ball.pos - ball.delta);
        let r = ball.radius + 8.;
        a.x.max(b.x) > self.umin - r
            && a.x.min(b.x) < self.umax + r
            && a.y.max(b.y) > -r
            && a.y.min(b.y) < self.depth + r
    }
    pub fn step(&mut self, ball: Option<NetBall>, sweep: bool) {
        if self.sleeping && ball.is_none() {
            return;
        }
        for p in self.nodes.iter_mut().filter(|p| !p.pinned) {
            let v = (p.pos - p.prev) * 0.9;
            p.prev = p.pos;
            p.pos += Vec2::new(v.x.clamp(-6., 6.), v.y.clamp(-6., 6.)) + (p.rest - p.pos) * 0.05;
        }
        for _ in 0..2 {
            for i in 1..self.nx - 1 {
                for j in 1..self.ny - 1 {
                    let k = i * self.ny + j;
                    let mut sum = Vec2::ZERO;
                    for q in [k - self.ny, k + self.ny, k - 1, k + 1] {
                        let n = self.nodes[q];
                        sum += n.pos - n.rest;
                    }
                    let p = &mut self.nodes[k];
                    p.pos += (p.rest + sum * 0.25 - p.pos) * 0.16;
                }
            }
        }
        if let Some(ball) = ball {
            let n = self.g.n;
            let start = if sweep {
                ball.pos - ball.delta
            } else {
                ball.pos
            };
            let t = ball.pos - start;
            let tl = t.length_sq();
            let r = ball.radius + 4.;
            let mut dir = if ball.delta.length() > 0.01 {
                ball.delta.normalized()
            } else {
                n
            };
            dir = dir * 0.7 + n * 0.3;
            let od = dir.dot(n);
            if od < 0. {
                dir -= n * od;
                if dir.length() < 0.05 {
                    dir = n;
                }
            }
            dir = dir.normalized();
            for p in self.nodes.iter_mut().filter(|p| !p.pinned) {
                let u = if tl > 0.0001 {
                    ((p.pos - start).dot(t) / tl).clamp(0., 1.)
                } else {
                    0.
                };
                let mut radial = p.pos - (start + t * u);
                let mut d = radial.length();
                if d < r {
                    if d < 0.001 {
                        radial = n;
                        d = 1.;
                    }
                    radial /= d;
                    if radial.dot(n) < 0. {
                        radial = Vec2::ZERO;
                    }
                    let pen = r - d;
                    p.pos += (dir * 0.82 + radial * 0.18) * pen * 0.95;
                    let kick = (pen * 0.5).min(3.);
                    p.prev = p.pos - (ball.delta * 0.3 + dir * kick + radial * kick * 0.25);
                }
            }
        }
        let mut movement = 0f64;
        let max_disp = self.depth * 0.4;
        for (i, col) in self.cols.iter().enumerate() {
            let t = col.back - col.mouth;
            let tl = t.length_sq();
            for p in self.nodes[i * self.ny..(i + 1) * self.ny]
                .iter_mut()
                .filter(|p| !p.pinned)
            {
                if tl > 0.0001 {
                    let u = (p.pos - col.mouth).dot(t) / tl;
                    if u < 0. {
                        p.pos = col.mouth;
                    } else if u > 1. {
                        p.pos = col.back;
                    }
                }
                let d = p.pos - p.rest;
                let dm = d.length();
                if dm > max_disp {
                    p.pos = p.rest + d * (max_disp / dm);
                }
                let v = p.pos - p.prev;
                movement = movement.max(v.x.abs() + v.y.abs()).max(dm * 0.1);
            }
        }
        self.sleeping = ball.is_none() && movement < 0.004;
        if self.sleeping {
            for p in &mut self.nodes {
                p.pos = p.rest;
                p.prev = p.rest;
            }
        }
    }
}
