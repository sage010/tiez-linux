/*
 * libtiez-x11-compat.so — X11 compatibility shim for Kylin V10 SP1 (kysec).
 *
 * 1. SysV shared memory (MIT-SHM): kysec makes Xorg reject ShmAttach for
 *    unsigned clients (BadAccess), which aborts cairo's XCB backend. cairo
 *    probes shmget() once when the X connection is set up and cleanly falls
 *    back to plain PutImage when it fails, so make that probe fail.
 * 2. Benign X protocol races: GTK/GDK turns every X error into a fatal
 *    Gdk-ERROR. Window managers such as KWin/UKUI briefly race window focus
 *    and frame-extents queries while a window is being mapped, producing
 *    BadMatch / BadImplementation / BadWindow on requests whose outcome is
 *    irrelevant. Log them and keep running; other errors still reach GDK.
 *
 * POSIX shm_open(), and everything else, is left untouched.
 */
#define _GNU_SOURCE
#include <X11/Xlib.h>
#include <dlfcn.h>
#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <sys/shm.h>
#include <sys/types.h>

int shmget(key_t key, size_t size, int shmflg) {
    (void)key; (void)size; (void)shmflg;
    errno = ENOSYS;
    return -1;
}

/* GTK, WebKitGTK and the tray helpers touch Xlib from more than one thread.
 * Without XInitThreads libX11's XCB layer can lose the request sequence and
 * abort with "Unknown sequence number while processing queue", so enable
 * libX11's locking before main() runs. */
__attribute__((constructor))
static void tiez_x11_init_threads(void) {
    XInitThreads();
}

static XErrorHandler g_gdk_handler = NULL;
static int g_in_handler = 0;

static int tiez_x_error_handler(Display *display, XErrorEvent *event) {
    switch (event->error_code) {
        case BadMatch:            /* 8  */
        case BadWindow:           /* 3  */
        case BadDrawable:         /* 9  */
        case BadImplementation:   /* 17 */
            if (g_in_handler) return 0;
            g_in_handler = 1;
            fprintf(stderr,
                    "[tiez-x11-compat] ignored benign X error: code=%d request=%d minor=%d\n",
                    event->error_code, event->request_code, event->minor_code);
            g_in_handler = 0;
            return 0;
        default:
            break;
    }
    if (g_gdk_handler && !g_in_handler) {
        g_in_handler = 1;
        int r = g_gdk_handler(display, event);
        g_in_handler = 0;
        return r;
    }
    return 0;
}

XErrorHandler XSetErrorHandler(XErrorHandler handler) {
    static XErrorHandler (*real_set)(XErrorHandler) = NULL;
    if (!real_set) {
        real_set = (XErrorHandler (*)(XErrorHandler))dlsym(RTLD_NEXT, "XSetErrorHandler");
    }
    if (handler == tiez_x_error_handler) {
        return real_set(handler);
    }
    g_gdk_handler = handler;
    real_set(tiez_x_error_handler);
    return NULL;
}
