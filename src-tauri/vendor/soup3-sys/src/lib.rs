//! Linux compatibility shim for `soup3-sys` on systems that only ship
//! WebKitGTK 4.0 (libsoup-2.4). It exposes the handful of types and
//! functions the patched `webkit2gtk` / `wry` crates use, implemented on top
//! of the libsoup-2.4 C API.
#![allow(non_camel_case_types)]

use libc::{c_char, c_int, c_uint};
use std::ffi::c_void;

pub type gboolean = c_int;
pub type gpointer = *mut c_void;

/// Opaque `SoupCookie` (libsoup-2.4).
#[repr(C)]
pub struct SoupCookie {
    _private: [u8; 0],
}

/// Opaque `SoupMessageHeaders` (libsoup-2.4).
#[repr(C)]
pub struct SoupMessageHeaders {
    _private: [u8; 0],
}

/// Opaque `GDateTime` (glib), only used as a pointer here.
#[repr(C)]
pub struct GDateTime {
    _private: [u8; 0],
}

/// `SoupSameSitePolicy` (libsoup 2.70+): NONE = 0, LAX = 1, STRICT = 2.
pub const SOUP_SAME_SITE_POLICY_NONE: c_int = 0;
pub const SOUP_SAME_SITE_POLICY_LAX: c_int = 1;
pub const SOUP_SAME_SITE_POLICY_STRICT: c_int = 2;

/// `SoupMessageHeadersType` (libsoup-2.4): REQUEST = 0, RESPONSE = 1, MULTIPART = 2.
pub const SOUP_MESSAGE_HEADERS_REQUEST: c_int = 0;
pub const SOUP_MESSAGE_HEADERS_RESPONSE: c_int = 1;
pub const SOUP_MESSAGE_HEADERS_MULTIPART: c_int = 2;

pub type SoupMessageHeadersForeachFunc =
    Option<unsafe extern "C" fn(name: *const c_char, value: *const c_char, user_data: gpointer)>;

extern "C" {
    // ---- SoupCookie ----
    pub fn soup_cookie_get_type() -> usize;
    pub fn soup_cookie_new(
        name: *const c_char,
        value: *const c_char,
        domain: *const c_char,
        path: *const c_char,
    ) -> *mut SoupCookie;
    pub fn soup_cookie_copy(cookie: *mut SoupCookie) -> *mut SoupCookie;
    pub fn soup_cookie_free(cookie: *mut SoupCookie);
    pub fn soup_cookie_get_name(cookie: *mut SoupCookie) -> *const c_char;
    pub fn soup_cookie_get_value(cookie: *mut SoupCookie) -> *const c_char;
    pub fn soup_cookie_get_domain(cookie: *mut SoupCookie) -> *const c_char;
    pub fn soup_cookie_get_path(cookie: *mut SoupCookie) -> *const c_char;
    pub fn soup_cookie_get_expires(cookie: *mut SoupCookie) -> *mut GDateTime;
    pub fn soup_cookie_set_expires(cookie: *mut SoupCookie, expires: *mut GDateTime);
    pub fn soup_cookie_get_http_only(cookie: *mut SoupCookie) -> gboolean;
    pub fn soup_cookie_set_http_only(cookie: *mut SoupCookie, http_only: gboolean);
    pub fn soup_cookie_get_secure(cookie: *mut SoupCookie) -> gboolean;
    pub fn soup_cookie_set_secure(cookie: *mut SoupCookie, secure: gboolean);
    pub fn soup_cookie_get_same_site_policy(cookie: *mut SoupCookie) -> c_int;
    pub fn soup_cookie_set_same_site_policy(cookie: *mut SoupCookie, policy: c_int);
    pub fn soup_cookie_set_max_age(cookie: *mut SoupCookie, max_age: c_int);

    // ---- SoupMessageHeaders ----
    pub fn soup_message_headers_get_type() -> usize;
    pub fn soup_message_headers_new(type_: c_int) -> *mut SoupMessageHeaders;
    pub fn soup_message_headers_free(headers: *mut SoupMessageHeaders);
    pub fn soup_message_headers_get_headers_type(headers: *mut SoupMessageHeaders) -> c_int;
    pub fn soup_message_headers_append(
        headers: *mut SoupMessageHeaders,
        name: *const c_char,
        value: *const c_char,
    );
    pub fn soup_message_headers_replace(
        headers: *mut SoupMessageHeaders,
        name: *const c_char,
        value: *const c_char,
    );
    pub fn soup_message_headers_remove(headers: *mut SoupMessageHeaders, name: *const c_char);
    pub fn soup_message_headers_foreach(
        headers: *mut SoupMessageHeaders,
        func: SoupMessageHeadersForeachFunc,
        user_data: gpointer,
    );
    pub fn soup_message_headers_get_one(
        headers: *mut SoupMessageHeaders,
        name: *const c_char,
    ) -> *const c_char;

    // ---- glib ----
    pub fn g_date_time_new_from_unix_utc(t: i64) -> *mut GDateTime;
    pub fn g_date_time_unref(dt: *mut GDateTime);
    pub fn g_date_time_to_unix(dt: *mut GDateTime) -> i64;
}

/// Deep-copies a `SoupMessageHeaders` (libsoup-2.4 headers are not refcounted).
/// Used by the `glib::wrapper!` Boxed glue in the `soup3` shim.
pub unsafe fn soup_message_headers_copy_impl(
    headers: *mut SoupMessageHeaders,
) -> *mut SoupMessageHeaders {
    unsafe extern "C" fn copy_entry(
        name: *const c_char,
        value: *const c_char,
        user_data: gpointer,
    ) {
        soup_message_headers_append(user_data as *mut SoupMessageHeaders, name, value);
    }
    if headers.is_null() {
        return std::ptr::null_mut();
    }
    let new_headers = soup_message_headers_new(soup_message_headers_get_headers_type(headers));
    soup_message_headers_foreach(headers, Some(copy_entry), new_headers as gpointer);
    new_headers
}

// Keep the unused-import warning away on some cfgs.
const _: Option<c_uint> = None;
