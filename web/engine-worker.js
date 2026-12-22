// Bump with cad-runtime/web.rs and cad-worker when the protocol changes.
const PROTOCOL = 1;
const RELOAD = 'Reload the page or update the UI and CAD worker together.';

let cad, wasm, job, built;
self.onmessage = async ({data}) => {
    const {epoch, revision, request, kind, design, ext, part} = data;
    const send = (fields, bytes) => {
        const capacity = wasm?.memory.buffer.byteLength ?? 0;
        const meta = JSON.stringify({...fields, protocol: PROTOCOL, capacity});
        const sent = performance.timeOrigin + performance.now();
        self.postMessage({epoch, revision, request, meta, sent, bytes},
                         bytes ? [bytes.buffer] : []);
    };
    const mismatch = (peer, version) => {
        // Keep the error envelope readable by pre-handshake UIs.
        send({kind: 'error', message:
            `CAD protocol mismatch (worker JS ${PROTOCOL}, ${peer} ${version ?? 'unversioned'}). ${RELOAD}`});
        self.close();
    };
    let building = false;
    try {
        if (data.protocol !== PROTOCOL) return mismatch('UI', data.protocol);
        if (kind === 'start' && !wasm) {
            // Load after checking the UI so missing or stale bindings can be
            // reported over the same ticket instead of failing module import.
            cad = await import('../cad/cad_worker.js');
            const instance = await cad.default();
            const version = cad.protocol?.();
            if (version !== PROTOCOL) return mismatch('worker WASM', version);
            const coupon = cad.smoke().length;
            wasm = instance;
            send({kind: 'ready', coupon});
        } else if (kind === 'display-v1' && wasm && !job && typeof data.fine === 'boolean') {
            // Dedicated display worker only. Never assign the export handle.
            if (!cad.Job.display) return mismatch('display', 'missing');
            building = true;
            const temporary = cad.Job.display(design, revision, data.fine);
            building = false;
            try {
                const manifest = temporary.manifest();
                const start = performance.now();
                const bytes = temporary.scene(PROTOCOL);
                send({kind: 'preview', manifest, encoding: performance.now() - start}, bytes);
            } finally { temporary.free(); }
        } else if (kind === 'build' && wasm) {
            job?.free();
            job = null;
            building = true;
            job = new cad.Job(design, revision);
            building = false;
            built = {epoch, revision};
            const manifest = job.manifest();
            const start = performance.now();
            const bytes = job.scene(PROTOCOL);
            send({kind: 'preview', manifest, encoding: performance.now() - start}, bytes);
        } else if (kind === 'export' && job && built.epoch === epoch && built.revision === revision) {
            const start = performance.now();
            const bytes = job.export(ext, part);
            send({kind: 'artifact', ext, part, ms: performance.now() - start}, bytes);
        } else {
            throw Error('Invalid CAD request');
        }
    } catch (error) {
        // A trapped WASM instance must not be used for subsequent jobs.
        if (error instanceof WebAssembly.RuntimeError) {
            self.postMessage({epoch, revision, request, trap:String(error)});
            self.close();
        } else if (kind === 'start') {
            send({kind: 'error', message: `CAD worker JS/WASM startup failed: ${error}. ${RELOAD}`});
            self.close();
        } else if (building && typeof error === 'string') {
            send({kind: 'modeling', diagnostics: JSON.parse(error)});
        } else {
            send({kind: 'error', message: String(error)});
        }
    }
};
