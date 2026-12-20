// Dedicated module worker. Rust schedules commands; only this realm owns Job.
import init, {Job, smoke} from '../cad/cad_worker.js';

let wasm, job, built;
self.onmessage = async ({data}) => {
    const {epoch, revision, request, kind, design, ext, part} = data;
    const send = (fields, bytes) => {
        const capacity = wasm?.memory.buffer.byteLength ?? 0;
        const meta = JSON.stringify({...fields, capacity});
        const sent = performance.timeOrigin + performance.now();
        self.postMessage({epoch, revision, request, meta, sent, bytes},
                         bytes ? [bytes.buffer] : []);
    };
    let building = false;
    try {
        if (kind === 'start' && !wasm) {
            wasm = await init();
            send({kind: 'ready', coupon: smoke().length});
        } else if (kind === 'build') {
            job?.free();
            job = null;
            building = true;
            job = new Job(design, revision);
            building = false;
            built = {epoch, revision};
            const manifest = job.manifest();
            const start = performance.now();
            const bytes = job.scene();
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
        } else if (building && typeof error === 'string') {
            send({kind: 'modeling', diagnostics: JSON.parse(error)});
        } else {
            send({kind: 'error', message: String(error)});
        }
    }
};
