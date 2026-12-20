import init, {Workload} from './cad_worker.js';

self.onmessage = async ({data}) => {
  try {
    const {memory} = await init();
    const samples = [];
    let rack = new Uint8Array();
    for (const [i, [name, quality, strategy]] of data.entries()) {
      const start = memory.buffer.byteLength;
      let job;
      let row;
      try {
        job = new Workload(name, quality, strategy, name === 'modify' ? rack : new Uint8Array());
        row = JSON.parse(job.report());
        for (const ext of ['step','stl','glb']) {
          const bytes = job.take(ext);
          if (ext === 'step' && name === 'rack' && quality === 'normal' && strategy === 'batch') rack = bytes;
          const response = await fetch(`/${i}.${ext}`,{method:'POST',body:bytes});
          if (!response.ok) throw Error(`save ${i}.${ext}`);
        }
      } catch (error) {
        row = {error:String(error)};
      } finally {
        job?.free();
      }
      samples.push({...row, wasm_bytes_before:start, wasm_bytes_after:memory.buffer.byteLength});
    }
    postMessage(samples);
  } catch (error) {
    postMessage({fatal:String(error)});
  }
};
