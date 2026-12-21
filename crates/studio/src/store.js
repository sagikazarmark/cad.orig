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
            return [body, row.revision];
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
            if (row?.body === body) {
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

export async function storage(op, id, expected, body, name) {
    try {
        const db = new Library(indexedDB);
        if (op === 'list') return await db.list();
        if (op === 'load' || op === 'previous') return await db.load(id, op === 'previous');
        return await db.change(id, expected, body, name, op === 'delete');
    } catch (error) {
        if (typeof error === 'string') throw error;
        throw error?.name === 'QuotaExceededError' ? 'Quota exceeded' : 'Storage unavailable';
    }
}

export function newId() {
    return Array.from(crypto.getRandomValues(new Uint8Array(16)),
        n => n.toString(16).padStart(2, '0')).join('');
}
export function projectRoute() {
    const url = new URL(location.href);
    url.searchParams.delete('model');
    history.replaceState(null, '', url);
}
export const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
function warn(e) { e.preventDefault(); e.returnValue = true; }
export function protect(on) {
    if (on) window.addEventListener('beforeunload', warn);
    else window.removeEventListener('beforeunload', warn);
}
export function focusProjects() {
    requestAnimationFrame(() => document.getElementById('projects')?.focus());
}
document.addEventListener('keydown', event => {
    if (event.isComposing || event.defaultPrevented || !(event.ctrlKey || event.metaKey)
        || event.key.toLowerCase() !== 's') return;
    const save = document.getElementById('project-shortcut');
    if (save) {
        event.preventDefault();
        save.click();
    }
});
export function downloadProject(text) {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], {type:'application/json'}));
    a.download = 'private.cadproject.json';
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}
