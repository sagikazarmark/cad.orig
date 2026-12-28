// One-shot, same-origin handoff. No design data goes in storage or the URL.
const copies = new WeakMap();
export function editCopy(json) {
    const tab = window.open("?parts&model=solid-part&copy", "_blank");
    if (!tab) return false;
    copies.set(tab, json);
    window.takeSolidCopy = child => {
        const data = copies.get(child);
        copies.delete(child);
        return data;
    };
    setTimeout(() => copies.delete(tab), 60000);
    return true;
}

export function receiveCopy() {
    try {
        return window.opener?.takeSolidCopy?.(window);
    } catch {
        return undefined;
    } finally {
        window.opener = null;
    }
}
