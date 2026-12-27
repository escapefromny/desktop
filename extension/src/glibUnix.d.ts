/** What we use of GLibUnix (GLib's Unix-only functions), which the @girs packages leave out. */
declare module 'gi://GLibUnix' {
    const GLibUnix: {
        fd_add_full(priority: number, fd: number, condition: number, ready: (fd: number, condition: number) => boolean): number;
        set_fd_nonblocking(fd: number, nonblock: boolean): boolean;
    };
    export default GLibUnix;
}
