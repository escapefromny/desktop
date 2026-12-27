/**
 * Whether dropping a key-file group took out nothing but its header.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests and
 * backs the key-file stand-in there too.
 */

/**
 * Whether `after` is `before` less one run of whole lines holding nothing
 * but the `[group]` header and blank lines: the group had no key and no
 * comment. Compared line by line, so the group may sit anywhere in the
 * file. (GLib keeps a comment above a group with the lines before it, so
 * that comment stays either way.)
 */
export function onlyHeaderGone(before: string, after: string, group: string): boolean {
    const was = before.split('\n');
    const now = after.split('\n');
    let head = 0;
    while (head < now.length && was[head] === now[head]) head++;
    let tail = 0;
    while (tail < now.length - head && was[was.length - 1 - tail] === now[now.length - 1 - tail]) tail++;
    // Every line of `after` must be one of `before`'s, in place: only lines went.
    if (head + tail !== now.length) return false;
    const gone = was.slice(head, was.length - tail).filter(l => l.trim() !== '');
    return gone.length === 1 && gone[0].trim() === `[${group}]`;
}
