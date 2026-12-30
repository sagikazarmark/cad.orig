// Small request boundary. Tests can substitute an IDB factory or interrupt
// the transaction after the last put. Never log inputs or database records.
export class Library {
    constructor(factory, beforeCommit = () => {}) {
        this.factory = factory;
        this.beforeCommit = beforeCommit;
    }

    async run(write, action) {
        const db = await new Promise((resolve, reject) => {
            const r = this.factory.open('part-studio', 1);
            r.onupgradeneeded = () => {
                r.result.createObjectStore('projects');
                r.result.createObjectStore('index');
            };
            r.onerror = () => reject(r.error);
            r.onblocked = () => reject(new Error('blocked'));
            r.onsuccess = () => resolve(r.result);
        });
        try {
            return await new Promise((resolve, reject) => {
                const tx = db.transaction(['projects', 'index'], write ? 'readwrite' : 'readonly',
                    write ? {durability: 'strict'} : {});
                let result, failure;
                tx.oncomplete = () => resolve(result);
                tx.onabort = () => reject(failure || tx.error || new Error('aborted'));
                // Continue in the success event while the transaction is active.
                const read = (req, next) => {
                    req.onsuccess = () => {
                        try {
                            result = next(req.result);
                            if (write) this.beforeCommit(tx);
                        } catch (e) {
                            failure = e;
                            tx.abort();
                        }
                    };
                };
                action(tx.objectStore('projects'), tx.objectStore('index'), read);
            });
        } finally { db.close(); }
    }

    list() {
        return this.run(false, (_, index, read) => read(index.getAll(), rows => {
            const names = rows.filter(r => r.id).map(r => [r.id, r.name]);
            return JSON.stringify([rows.find(r => r.last)?.last || '', names]);
        }));
    }

    load(id, previous) {
        return this.run(false, (store, _, read) => read(store.get(id), row => {
            const body = previous ? row?.previous : row?.body;
            if (typeof body !== 'string' || (!previous &&
                (!Number.isSafeInteger(row?.revision) || row.revision < 1))) {
                throw previous ? 'No readable previous save' : 'Missing or damaged local record';
            }
            return [body, row.revision, previous ? undefined : row.selected];
        }));
    }

    change(id, expected, body, name, remove) {
        return this.run(true, (store, index, read) => read(store.get(id), row => {
            if (expected ? row?.revision !== expected[1] || row?.body !== expected[0]
                         : row !== undefined) throw 'Conflict';
            if (remove) {
                if (!expected) throw 'Conflict';
                store.delete(id);
                index.delete(id);
                const last = index.get('last');
                last.onsuccess = () => { if (last.result?.last === id) index.delete('last'); };
                return null;
            }
            // Merely opening a project updates the launcher, never evicts
            // the previous distinct body or invalidates other tabs.
            if (row && sameContents(row.body, body)) {
                if (row.body !== body || row.selected) {
                    // Keep the exact compare-and-swap token and recovery body.
                    // Only the launch preference is shared across tabs.
                    store.put({...row, selected: JSON.parse(body).active}, id);
                }
                index.put({last: id}, 'last');
                return expected;
            }
            const revision = (row?.revision || 0) + 1;
            if (!Number.isSafeInteger(revision)) throw 'Conflict';
            store.put({revision, body, previous: row?.body}, id);
            index.put({id, name}, id);
            index.put({last: id}, 'last');
            return [body, revision];
        }));
    }
}

function sameContents(before, after) {
    if (before === after) return true;
    // Rust writes a canonical project. Compare the original bytes except for
    // the active ID (round-tripping via JS could round numeric fields).
    const active = /"active"\s*:\s*"[0-9a-f]{32}"/;
    return active.test(before) && active.test(after) &&
        before.replace(active, '') === after.replace(active, '');
}

// A change notification is only a hint. Compare the saved record again
// at the output boundary even if the other window has already closed.
let changes;
if (typeof window !== 'undefined') {
    const refresh = () => document.getElementById('check-project-head')?.click();
    window.addEventListener('focus', refresh);
    try {
        changes = new BroadcastChannel('part-studio-saves');
        changes.onmessage = refresh;
    } catch { /* Storage checks still work without BroadcastChannel. */ }
}

export async function storage(op, id, expected, body, name) {
    try {
        const db = new Library(indexedDB);
        if (op === 'list') return await db.list();
        if (op === 'load' || op === 'previous') return await db.load(id, op === 'previous');
        if (op !== 'save' && op !== 'delete') throw 'Unknown storage operation';
        const head = await db.change(id, expected, body, name, op === 'delete');
        if (head !== expected) changes?.postMessage('changed');
        return head;
    } catch (error) {
        if (typeof error === 'string') throw error;
        throw error?.name === 'QuotaExceededError' ? 'Quota exceeded' : 'Storage unavailable';
    }
}
