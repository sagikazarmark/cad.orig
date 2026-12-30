// Rust owns the sketch. Only the camera and an uncommitted pointer gesture
// live here. All screen distances (including the pick radius) are CSS pixels.
const planes = {
    xy: ['X', 'Y', '+Z'],
    xz: ['X', 'Z', '-Y'],
    yz: ['Y', 'Z', '+X'],
};
const clamp = (x, min, max) => Math.min(max, Math.max(min, x));
const distance = ([x, y], [u, v]) => Math.hypot(x - u, y - v);
const zoomLimit = s => clamp(s, 0.02, 2000);

function segmentDistance([x, y], [a, b], [c, d]) {
    const dx = c - a, dy = d - b;
    const t = clamp(((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy || 1), 0, 1);
    return Math.hypot(x - a - t * dx, y - b - t * dy);
}

function palette(canvas) {
    const style = getComputedStyle(canvas);
    const color = (name, fallback) => style.getPropertyValue(`--color-${name}`).trim() || fallback;
    const ink = color('base-content', '#253240');
    const accent = name => `color-mix(in srgb, ${color(name, '#1970cc')} 75%, ${ink})`;
    return {
        paper: color('base-100', '#fff'), ruler: color('base-200', '#f4f6f8'),
        border: color('base-300', '#d2d7de'), ink,
        selected: accent('primary'), guide: accent('info'),
    };
}

export class DrawingView {
    constructor(canvas, emit) {
        this.canvas = canvas;
        this.dialog = canvas.closest('dialog#drawing');
        if (!this.dialog) return;
        this.ctx = canvas.getContext('2d');
        if (!this.ctx) throw new Error('Drawing requires a 2D canvas.');
        this.emit = emit;
        this.readout = this.dialog.querySelector('#draw-readout');
        this.addedTabIndex = !canvas.hasAttribute('tabindex');
        if (this.addedTabIndex) canvas.tabIndex = 0;
        this.events = new AbortController();
        const listen = (target, type, fn, options) =>
            target.addEventListener(type, fn, {...options, signal: this.events.signal});
        const interrupt = () => this.refresh(true);
        listen(window, 'blur', interrupt);
        listen(window, 'resize', interrupt);
        listen(window, 'pagehide', interrupt);
        listen(document, 'visibilitychange', interrupt);
        listen(this.dialog, 'close', interrupt);
        listen(this.dialog, 'cancel', interrupt);
        listen(canvas, 'blur', interrupt);
        // A second pointer can land on a control outside the canvas.
        listen(window, 'pointerdown', e => {
            if (this.drag) {
                interrupt();
                return;
            }
            if (e.target === canvas) this.down(e);
        }, {capture: true});
        listen(canvas, 'pointermove', e => this.tracker(e, false));
        listen(canvas, 'pointerup', e => this.tracker(e, true));
        for (const type of ['pointercancel', 'lostpointercapture']) {
            listen(canvas, type, e => {
                if (!this.drag || this.drag.pointer === e.pointerId) interrupt();
            });
        }
        listen(canvas, 'pointerleave', () => {
            if (!this.drag && this.hover) interrupt();
        });
        listen(canvas, 'wheel', e => {
            if (!this.refresh()) return;
            e.preventDefault();
            const units = [1, 16, this.height][e.deltaMode] || 1;
            this.reset();
            this.zoom(this.local(e), Math.exp(-clamp(e.deltaY * units * 0.002, -1, 1)));
            this.paint();
        }, {passive: false});
        listen(canvas, 'keydown', e => this.key(e));

        this.resize = new ResizeObserver(() => this.refresh());
        this.resize.observe(canvas);
        // Watch only the chain to the document. In particular, changing the
        // readout text on pointermove must not trigger a view update.
        this.tree = new MutationObserver(records => this.refresh(false, records));
        this.ancestors = new Set();
        for (let node = canvas; node; node = node.parentNode) {
            this.ancestors.add(node);
            this.tree.observe(node, {childList: true, attributeFilter: ['open', 'data-theme']});
        }
    }

    update(json) {
        if (!this.emit) return;
        const key = typeof json === 'string' ? json : JSON.stringify(json);
        if (key === this.keyJSON) {
            this.refresh();
            return;
        }
        const state = JSON.parse(key);
        const old = this.state;
        if (!old || old.sketch.plane !== state.sketch.plane) {
            this.camera = state.sketch.points.length ? 'fit' : 'initial';
        } else if (old.fit !== state.fit) this.camera = 'fit';
        this.keyJSON = key;
        this.state = state;
        this.points = new Map(state.sketch.points.map(p => [p.id, [p.u, p.v]]));
        this.axes = planes[state.sketch.plane];
        this.colors = palette(this.canvas);
        this.refresh(true);
    }

    reset() {
        const current = this.drag;
        this.drag = this.hover = null;
        if (current && this.canvas.hasPointerCapture(current.pointer)) {
            this.canvas.releasePointerCapture(current.pointer);
        }
    }

    clear() {
        this.ctx.resetTransform();
        this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
        if (this.readout) this.readout.textContent = '';
    }

    dispose() {
        if (!this.emit) return;
        this.emit = null;
        this.events.abort();
        this.resize.disconnect();
        this.tree.disconnect();
        this.reset();
        this.clear();
        if (this.addedTabIndex) this.canvas.removeAttribute('tabindex');
    }

    // Also check synchronously before using an event: a resize or removal
    // can precede delivery of the observer notification (even on pointerup).
    refresh(interrupt = false, records = this.tree.takeRecords()) {
        if (!this.emit) return false;
        const {canvas, dialog} = this;
        if (!canvas.isConnected || !dialog.contains(canvas) ||
            records.some(r => Array.from(r.removedNodes).some(n => this.ancestors.has(n)))) {
            this.dispose();
            return false;
        }
        for (const r of records) {
            if (r.attributeName === 'open') interrupt = true;
            if (r.attributeName === 'data-theme') {
                this.colors = palette(canvas);
                interrupt = true;
            }
        }
        const box = canvas.getBoundingClientRect();
        const dpr = window.devicePixelRatio || 1;
        if (!this.state || document.hidden || !dialog.matches('dialog#drawing[open]:modal') ||
            document.getElementById('drawing') !== dialog || !box.width || !box.height) {
            this.reset();
            this.clear();
            this.box = null;
            return false;
        }
        const resized = !this.box || box.width !== this.width || box.height !== this.height ||
            dpr !== this.dpr;
        if (this.drag && (box.left !== this.box.left || box.top !== this.box.top)) interrupt = true;
        this.box = box;
        if (interrupt || resized) this.reset();
        if (resized) {
            // A switch to a smaller sheet can leave every edge outside
            // the canvas. Preserve a manual view on ordinary resizes.
            if (this.width && (box.width < this.width * .7 || box.height < this.height * .7)
                && this.points.size) this.camera = 'fit';
            this.width = box.width;
            this.height = box.height;
            this.dpr = dpr;
            canvas.width = Math.max(1, Math.round(box.width * dpr));
            canvas.height = Math.max(1, Math.round(box.height * dpr));
        }
        if (resized || interrupt) {
            if (this.camera === 'initial') this.initial();
            if (this.camera === 'fit') this.fit();
            this.paint();
        }
        return true;
    }

    initial() {
        this.u = this.v = 0;
        this.scale = Math.max(1, Math.floor(Math.min(this.width / 100, this.height / 68)));
    }

    fit() {
        this.camera = 'manual';
        if (!this.points.size) return this.initial();
        const us = [], vs = [];
        for (const [u, v] of this.points.values()) {
            us.push(u);
            vs.push(v);
        }
        for (const {center, radius} of this.state.sketch.circles) {
            const [u, v] = this.points.get(center);
            us.push(u - radius, u + radius);
            vs.push(v - radius, v + radius);
        }
        const left = Math.min(...us), right = Math.max(...us);
        const low = Math.min(...vs), high = Math.max(...vs);
        this.initial();
        this.u = (left + right) / 2;
        this.v = (low + high) / 2;
        if (left !== right || low !== high) {
            this.scale = zoomLimit(Math.min(
                Math.max(this.width - 116, this.width * 0.55) / (right - left),
                Math.max(this.height - 80, this.height * 0.55) / (high - low)));
        }
    }

    local(e) {
        return [e.clientX - this.box.left, e.clientY - this.box.top];
    }

    screen([u, v]) {
        return [this.width / 2 + (u - this.u) * this.scale,
            this.height / 2 - (v - this.v) * this.scale];
    }

    plane([x, y]) {
        return [this.u + (x - this.width / 2) / this.scale,
            this.v - (y - this.height / 2) / this.scale];
    }

    zoom(pixel, factor) {
        const [u, v] = this.plane(pixel);
        this.camera = 'manual';
        this.scale = zoomLimit(this.scale * factor);
        const [a, b] = this.plane(pixel);
        this.u += u - a;
        this.v += v - b;
    }

    key(e) {
        if (e.altKey || e.ctrlKey || e.metaKey || !this.refresh()) return;
        const center = [this.width / 2, this.height / 2];
        const step = 40 / this.scale;
        switch (e.key) {
            case 'ArrowLeft': this.u -= step; break;
            case 'ArrowRight': this.u += step; break;
            case 'ArrowDown': this.v -= step; break;
            case 'ArrowUp': this.v += step; break;
            case '+': case '=': this.zoom(center, 1.25); break;
            case '-': this.zoom(center, 0.8); break;
            case 'Home': this.fit(); break;
            case 'Escape':
                if (!this.drag) return;
                break;
            default: return;
        }
        e.preventDefault();
        e.stopPropagation();
        this.camera = 'manual';
        this.reset();
        this.paint();
    }

    locate(pixel, snap, exclude) {
        const uv = this.plane(pixel);
        let best = 8 / this.scale, hit = null;
        if (snap) {
            const consider = p => {
                const d = distance(p, uv);
                if (d <= best) { best = d; hit = p; }
            };
            consider([0, 0]);
            for (const [id, point] of this.points) if (id !== exclude) consider(point);
        }
        const rounded = x => Math.abs(x - Math.round(x)) * this.scale <= 0.6
            ? Math.round(x) : Math.round(x * 1000) / 1000;
        return {uv: hit || uv.map(rounded), snapped: !!hit};
    }

    pick(pixel) {
        const p = this.plane(pixel);
        let best = 8 / this.scale, id = '';
        const consider = (candidate, d) => {
            if (d <= best) { id = candidate; best = d; }
        };
        for (const [name, point] of this.points) consider(name, distance(p, point));
        if (id) return id; // Allow grabbing the endpoint of a selected edge.
        for (const line of this.state.sketch.lines) {
            consider(line.id, segmentDistance(p, this.points.get(line.start), this.points.get(line.end)));
        }
        for (const circle of this.state.sketch.circles) {
            consider(circle.id, Math.abs(distance(p, this.points.get(circle.center)) - circle.radius));
        }
        return id;
    }

    down(e) {
        if (!e.isPrimary || (e.button !== 0 && e.button !== 1) || !this.refresh()) return;
        e.preventDefault();
        const scene = this.state;
        this.canvas.focus({preventScroll: true});
        // Moving focus out of a numeric field can commit a different sketch.
        if (!this.refresh() || this.state !== scene) return;
        const pixel = this.local(e);
        const {tool, stamp} = this.state;
        const pan = tool === 'pan' || e.button === 1;
        const id = !pan && tool === 'select' ? this.pick(pixel) : '';
        const start = this.locate(pixel, !pan && tool !== 'select');
        try {
            this.canvas.setPointerCapture(e.pointerId);
        } catch {
            if (this.refresh(true)) {
                this.emit?.(JSON.stringify({stamp, kind: 'error', message: 'Pointer capture failed. Try dragging again.'}));
            }
            return;
        }
        this.drag = {
            pointer: e.pointerId, time: e.timeStamp, button: e.button, stamp,
            pixel, u: this.u, v: this.v, pan, id, a: start.uv,
        };
        this.hover = start;
        this.paint();
    }

    tracker(e, finish) {
        if (!this.refresh()) return;
        const pixel = this.local(e);
        const d = this.drag;
        const {tool, stamp} = this.state;
        if (!d) {
            if (finish || e.buttons || !e.isPrimary) return;
            this.hover = this.locate(pixel, tool !== 'pan' && tool !== 'select');
            if (tool === 'select') this.hover.id = this.pick(pixel);
            this.paint();
            return;
        }
        if (d.pointer !== e.pointerId || e.timeStamp < d.time) return;
        if (d.stamp !== stamp || !this.canvas.hasPointerCapture(d.pointer) ||
            (finish ? e.button !== d.button || e.buttons : e.buttons !== (d.button ? 4 : 1))) {
            this.refresh(true);
            return;
        }
        if (d.pan) {
            this.camera = 'manual';
            this.u = d.u - (pixel[0] - d.pixel[0]) / this.scale;
            this.v = d.v + (pixel[1] - d.pixel[1]) / this.scale;
        }
        const moved = distance(pixel, d.pixel) >= 2;
        d.moving = moved && this.points.has(d.id);
        this.hover = this.locate(pixel, !d.pan && (tool !== 'select' || d.moving), d.id);
        if (!finish) {
            this.paint();
            return;
        }
        const b = this.hover.uv;
        this.reset();
        this.paint();
        if (d.pan || pixel[0] < 0 || pixel[0] > this.width || pixel[1] < 0 || pixel[1] > this.height) return;
        let event;
        if (tool === 'select') {
            event = d.moving ? {kind: 'move', id: d.id, b} : {kind: 'select', id: d.id};
        } else if (moved) {
            event = {kind: 'draw', a: d.a, b};
        }
        // Last operation: Rust may update or dispose the view synchronously.
        if (event) this.emit?.(JSON.stringify({stamp, ...event}));
    }

    paint() {
        const {canvas, ctx, width, height, colors, axes, hover, drag} = this;
        const data = canvas.dataset;
        if (data.scale !== String(this.scale)) data.scale = this.scale;
        if (data.u !== String(this.u)) data.u = this.u;
        if (data.v !== String(this.v)) data.v = this.v;
        if (data.normal !== axes[2]) [data.axisU, data.axisV, data.normal] = axes;
        ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
        ctx.fillStyle = colors.paper;
        ctx.fillRect(0, 0, width, height);
        this.grid();
        this.geometry();
        if (hover?.snapped) {
            const [x, y] = this.screen(hover.uv);
            ctx.lineWidth = 2;
            ctx.strokeStyle = colors.guide;
            ctx.strokeRect(x - 7, y - 7, 14, 14);
        }
        if (this.readout) {
            const [u, v] = hover?.uv || [this.u, this.v];
            const coord = n => (Math.abs(n) < .0005 ? 0 : n).toFixed(3);
            const location = `${axes[0]} ${coord(u)}  ${axes[1]} ${coord(v)} mm`;
            const text = hover && !drag?.pan ? location : `Center: ${location}`;
            if (this.readout.textContent !== text) this.readout.textContent = text;
        }
    }

    grid() {
        const {ctx, width: w, height: h, scale, colors: c, axes} = this;
        const [ox, oy] = this.screen([0, 0]);
        // Five subdivisions per major tick; the 1/2/5 sequence keeps the
        // spacing useful across the full zoom range.
        const target = 64 / scale;
        const decade = 10 ** Math.floor(Math.log10(target));
        const major = [1, 2, 5, 10].find(n => n * decade >= target) * decade;
        const step = major * scale / 5;
        // Align the grid to backing pixels without quantizing the sketch.
        const weight = Math.max(1, Math.round(this.dpr));
        const ticks = (origin, extent, pixels, sign) => {
            const result = [];
            const start = Math.ceil(-origin / step);
            const ratio = pixels / extent;
            for (let j = 0; j <= Math.ceil(extent / step); j++) {
                const i = start + j;
                const center = (origin + i * step) * ratio;
                const pos = (Math.round(center - weight / 2) + weight / 2) / ratio;
                result.push({pos, major: i % 5 === 0, value: +(sign * i * major / 5).toFixed(3)});
            }
            return result;
        };
        const xs = ticks(ox, w, ctx.canvas.width, 1);
        const ys = ticks(oy, h, ctx.canvas.height, -1);
        const line = (x, y, a, b) => { ctx.moveTo(x, y); ctx.lineTo(a, b); };
        ctx.save();
        ctx.lineWidth = weight / this.dpr;
        ctx.strokeStyle = c.ink;
        for (const strong of [false, true]) {
            ctx.beginPath();
            ctx.globalAlpha = strong ? 0.16 : 0.065;
            for (const t of xs) if (t.major === strong) line(t.pos, 0, t.pos, h);
            for (const t of ys) if (t.major === strong) line(0, t.pos, w, t.pos);
            ctx.stroke();
        }
        ctx.globalAlpha = 0.55;
        ctx.beginPath();
        line(0, oy, w, oy);
        line(ox, 0, ox, h);
        ctx.stroke();
        ctx.globalAlpha = 1;
        ctx.fillStyle = c.ruler;
        ctx.fillRect(0, h - 23, w, 23);
        ctx.fillRect(0, 0, 46, h);
        ctx.strokeStyle = c.border;
        ctx.beginPath();
        line(46, 0, 46, h - 23);
        line(46, h - 23, w, h - 23);
        ctx.stroke();
        ctx.strokeStyle = ctx.fillStyle = c.ink;
        ctx.font = '11px ui-monospace, monospace';
        ctx.textBaseline = 'middle';
        ctx.textAlign = 'center';
        ctx.beginPath();
        for (const {pos, major, value} of xs) {
            if (pos < 46) continue;
            line(pos, h - 23, pos, h - (major ? 17 : 20));
            if (major && pos > 66 && pos < w - 42) ctx.fillText(value, pos, h - 9);
        }
        ctx.textAlign = 'right';
        for (const {pos, major, value} of ys) {
            if (pos > h - 23) continue;
            line(46, pos, major ? 40 : 43, pos);
            if (major && pos > 32 && pos < h - 32) ctx.fillText(value, 37, pos, 34);
        }
        ctx.globalAlpha = 0.55;
        ctx.stroke();
        ctx.globalAlpha = 1;
        ctx.textAlign = 'center';
        ctx.font = 'bold 12px system-ui, sans-serif';
        ctx.fillText(`+${axes[0]}`, w - 17, h - 10);
        ctx.fillText(`+${axes[1]}`, 22, 14);
        ctx.fillText('mm', 22, h - 10);
        ctx.strokeStyle = c.guide;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(ox, oy, 6, 0, Math.PI * 2);
        line(ox - 10, oy, ox + 10, oy);
        line(ox, oy - 10, ox, oy + 10);
        ctx.stroke();
        ctx.restore();
    }

    geometry() {
        const {ctx, colors: c, drag, hover, state, scale} = this;
        const {lines, circles} = state.sketch;
        const points = new Map();
        const group = drag?.moving && state.groups?.[drag.id];
        const origin = group && this.points.get(drag.id);
        for (const [id, uv] of this.points) {
            const position = group ? uv.map((n, axis) =>
                group[axis] != null && state.groups[id][axis] === group[axis]
                    ? n + (hover.uv[axis] - origin[axis]) : n) : uv;
            points.set(id, this.screen(position));
        }
        const edge = (path, line) => {
            path.moveTo(...points.get(line.start));
            path.lineTo(...points.get(line.end));
        };
        const circle = (path, item) => {
            path.arc(...points.get(item.center), item.radius * scale, 0, Math.PI * 2);
        };
        ctx.save();
        ctx.lineJoin = 'round';
        if (state.closed && !drag?.moving) {
            // Rust has established closure. Even-odd triangles share a pivot
            // so the display fill is independent of edge order and direction.
            const path = new Path2D();
            const pivot = lines.find(l => !l.construction)?.start;
            for (const l of lines) {
                if (l.construction) continue;
                edge(path, l);
                path.lineTo(...points.get(pivot));
                path.closePath();
            }
            for (const item of circles) {
                if (item.construction) continue;
                const [x, y] = points.get(item.center);
                path.moveTo(x + item.radius * scale, y);
                circle(path, item);
            }
            ctx.fillStyle = c.guide;
            ctx.globalAlpha = 0.09;
            ctx.fill(path, 'evenodd');
            ctx.globalAlpha = 1;
        }
        const active = id => id === state.selected || id === state.highlight || id === hover?.id || id === drag?.id;
        const stroke = (item, trace) => {
            ctx.beginPath();
            trace(ctx, item);
            ctx.setLineDash(item.construction ? [7, 5] : []);
            ctx.strokeStyle = active(item.id) ? c.selected : item.construction ? c.guide : c.ink;
            ctx.lineWidth = active(item.id) ? 3.5 : item.construction ? 1.6 : 2;
            ctx.stroke();
        };
        for (const l of lines) stroke(l, edge);
        for (const item of circles) stroke(item, circle);
        if (drag && !drag.pan && state.tool !== 'select') {
            const [x, y] = this.screen(drag.a), [a, b] = this.screen(hover.uv);
            ctx.beginPath();
            if (state.tool === 'rectangle') ctx.rect(x, y, a - x, b - y);
            if (state.tool === 'circle') ctx.arc(x, y, Math.hypot(a - x, b - y), 0, Math.PI * 2);
            if (state.tool === 'line') { ctx.moveTo(x, y); ctx.lineTo(a, b); }
            ctx.lineWidth = 2;
            ctx.setLineDash(state.construction ? [7, 5] : []);
            ctx.strokeStyle = c.guide;
            ctx.stroke();
        }
        ctx.setLineDash([]);
        for (const [id, pixel] of points) {
            if (state.ends?.includes(id)) {
                ctx.beginPath();
                ctx.arc(...pixel, 10, 0, Math.PI * 2);
                ctx.strokeStyle = c.selected;
                ctx.lineWidth = 2;
                ctx.stroke();
            }
            ctx.beginPath();
            ctx.arc(...pixel, active(id) ? 5 : 3.3, 0, Math.PI * 2);
            ctx.fillStyle = active(id) ? c.selected : c.paper;
            ctx.strokeStyle = active(id) ? c.ink : c.selected;
            ctx.lineWidth = 1.8;
            ctx.fill();
            ctx.stroke();
        }
        if (!drag && state.selected) {
            const {selected, rules} = state;
            const edge = lines.find(l => l.id === selected);
            const ring = circles.find(item => item.id === selected);
            const at = edge ? points.get(edge.start).map((v,i)=>(v+points.get(edge.end)[i])/2)
                : points.get(ring?.center ?? selected);
            const labels = rules.filter(([a,b])=>a===selected||b===selected).map(r=>r[2]);
            if (at && labels.length && this.width > 100) {
                ctx.font = '600 12px system-ui, sans-serif';
                ctx.textAlign = 'left';
                ctx.textBaseline = 'middle';
                const text = labels.join(' · ');
                const width = Math.min(this.width - 64, ctx.measureText(text).width + 16);
                const x = clamp(at[0] + 9, 48, this.width - width - 6);
                const y = clamp(at[1] - 34, 4, this.height - 54);
                ctx.fillStyle = c.ruler;
                ctx.fillRect(x,y,width,24);
                ctx.fillStyle = c.ink;
                ctx.fillText(text,x+8,y+12,width-16);
            }
        }
        ctx.restore();
    }
}
