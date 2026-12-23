//! Linux compatibility shim exposing the subset of the `soup3` (libsoup 3)
//! API that `webkit2gtk` 2.0.2 and `wry` 0.55.1 use, implemented on top of
//! libsoup-2.4 so the Tauri 2 stack can run on WebKitGTK 4.0 systems
//! (e.g. Kylin V10 SP1 / Ubuntu 20.04 base).
use glib::translate::*;
use std::ffi::CStr;

pub use soup3_sys as ffi;

/// `SoupSameSitePolicy` (libsoup 2.70+).
#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Copy)]
pub enum SameSitePolicy {
    None,
    Lax,
    Strict,
    #[doc(hidden)]
    __Unknown(i32),
}

impl SameSitePolicy {
    fn from_raw(v: i32) -> Self {
        match v {
            ffi::SOUP_SAME_SITE_POLICY_NONE => Self::None,
            ffi::SOUP_SAME_SITE_POLICY_LAX => Self::Lax,
            ffi::SOUP_SAME_SITE_POLICY_STRICT => Self::Strict,
            other => Self::__Unknown(other),
        }
    }
    fn into_raw(self) -> i32 {
        match self {
            Self::None => ffi::SOUP_SAME_SITE_POLICY_NONE,
            Self::Lax => ffi::SOUP_SAME_SITE_POLICY_LAX,
            Self::Strict => ffi::SOUP_SAME_SITE_POLICY_STRICT,
            Self::__Unknown(v) => v,
        }
    }
}

/// `SoupMessageHeadersType`.
#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Copy)]
pub enum MessageHeadersType {
    Request,
    Response,
    Multipart,
    #[doc(hidden)]
    __Unknown(i32),
}

impl MessageHeadersType {
    fn into_raw(self) -> i32 {
        match self {
            Self::Request => ffi::SOUP_MESSAGE_HEADERS_REQUEST,
            Self::Response => ffi::SOUP_MESSAGE_HEADERS_RESPONSE,
            Self::Multipart => ffi::SOUP_MESSAGE_HEADERS_MULTIPART,
            Self::__Unknown(v) => v,
        }
    }
}

glib::wrapper! {
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Cookie(Boxed<ffi::SoupCookie>);

    match fn {
        copy => |ptr| ffi::soup_cookie_copy(mut_override(ptr)),
        free => |ptr| ffi::soup_cookie_free(ptr),
        type_ => || ffi::soup_cookie_get_type(),
    }
}

impl Cookie {
    pub fn new(name: &str, value: &str, domain: &str, path: &str, max_age: i32) -> Cookie {
        unsafe {
            let cookie: Cookie = from_glib_full(ffi::soup_cookie_new(
                name.to_glib_none().0,
                value.to_glib_none().0,
                domain.to_glib_none().0,
                path.to_glib_none().0,
            ));
            if max_age >= 0 {
                ffi::soup_cookie_set_max_age(cookie.to_glib_none().0, max_age);
            }
            cookie
        }
    }

    pub fn domain(&mut self) -> Option<glib::GString> {
        unsafe { from_glib_none(ffi::soup_cookie_get_domain(self.to_glib_none().0)) }
    }

    pub fn expires(&mut self) -> Option<glib::DateTime> {
        unsafe {
            let ptr = ffi::soup_cookie_get_expires(self.to_glib_none().0);
            if ptr.is_null() {
                None
            } else {
                Some(from_glib_none(ptr as *mut glib::ffi::GDateTime))
            }
        }
    }

    pub fn is_http_only(&mut self) -> bool {
        unsafe { from_glib(ffi::soup_cookie_get_http_only(self.to_glib_none().0)) }
    }

    pub fn name(&mut self) -> Option<glib::GString> {
        unsafe { from_glib_none(ffi::soup_cookie_get_name(self.to_glib_none().0)) }
    }

    pub fn path(&mut self) -> Option<glib::GString> {
        unsafe { from_glib_none(ffi::soup_cookie_get_path(self.to_glib_none().0)) }
    }

    pub fn same_site_policy(&mut self) -> SameSitePolicy {
        unsafe {
            SameSitePolicy::from_raw(ffi::soup_cookie_get_same_site_policy(
                self.to_glib_none().0,
            ))
        }
    }

    pub fn is_secure(&mut self) -> bool {
        unsafe { from_glib(ffi::soup_cookie_get_secure(self.to_glib_none().0)) }
    }

    pub fn value(&mut self) -> Option<glib::GString> {
        unsafe { from_glib_none(ffi::soup_cookie_get_value(self.to_glib_none().0)) }
    }

    pub fn set_domain(&mut self, _domain: &str) {
        // libsoup-2.4 has no setter for the domain; not used by the app.
    }

    pub fn set_expires(&mut self, expires: &glib::DateTime) {
        unsafe {
            let gdt = ffi::g_date_time_new_from_unix_utc(expires.to_unix());
            if !gdt.is_null() {
                ffi::soup_cookie_set_expires(self.to_glib_none().0, gdt);
                ffi::g_date_time_unref(gdt);
            }
        }
    }

    pub fn set_http_only(&mut self, http_only: bool) {
        unsafe {
            ffi::soup_cookie_set_http_only(self.to_glib_none().0, http_only.into_glib());
        }
    }

    pub fn set_max_age(&mut self, max_age: i32) {
        unsafe { ffi::soup_cookie_set_max_age(self.to_glib_none().0, max_age) }
    }

    pub fn set_same_site_policy(&mut self, policy: SameSitePolicy) {
        unsafe {
            ffi::soup_cookie_set_same_site_policy(self.to_glib_none().0, policy.into_raw());
        }
    }

    pub fn set_secure(&mut self, secure: bool) {
        unsafe {
            ffi::soup_cookie_set_secure(self.to_glib_none().0, secure.into_glib());
        }
    }
}

glib::wrapper! {
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MessageHeaders(Boxed<ffi::SoupMessageHeaders>);

    match fn {
        copy => |ptr| ffi::soup_message_headers_copy_impl(mut_override(ptr)),
        free => |ptr| ffi::soup_message_headers_free(ptr),
        type_ => || ffi::soup_message_headers_get_type(),
    }
}

impl MessageHeaders {
    pub fn new(type_: MessageHeadersType) -> MessageHeaders {
        unsafe { from_glib_full(ffi::soup_message_headers_new(type_.into_raw())) }
    }

    pub fn append(&self, name: &str, value: &str) {
        unsafe {
            ffi::soup_message_headers_append(
                self.to_glib_none().0,
                name.to_glib_none().0,
                value.to_glib_none().0,
            );
        }
    }

    pub fn replace(&self, name: &str, value: &str) {
        unsafe {
            ffi::soup_message_headers_replace(
                self.to_glib_none().0,
                name.to_glib_none().0,
                value.to_glib_none().0,
            );
        }
    }

    pub fn remove(&self, name: &str) {
        unsafe {
            ffi::soup_message_headers_remove(self.to_glib_none().0, name.to_glib_none().0);
        }
    }

    pub fn foreach<P: FnMut(&str, &str)>(&self, func: P) {
        unsafe extern "C" fn trampoline<P: FnMut(&str, &str)>(
            name: *const libc::c_char,
            value: *const libc::c_char,
            user_data: ffi::gpointer,
        ) {
            let func = &mut *(user_data as *mut P);
            let name = CStr::from_ptr(name).to_str().unwrap_or("");
            let value = CStr::from_ptr(value).to_str().unwrap_or("");
            func(name, value);
        }
        let mut func = func;
        unsafe {
            ffi::soup_message_headers_foreach(
                self.to_glib_none().0,
                Some(trampoline::<P>),
                &mut func as *mut P as ffi::gpointer,
            );
        }
    }
}
