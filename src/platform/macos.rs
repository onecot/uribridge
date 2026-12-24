use crate::config::{load_bridge_config, BridgeConfig, SELF_BUNDLE_ID};
use crate::router::{resolve_route, RouteResult, UrlDeduplicator};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "Foundation", kind = "framework")]
extern "C" {}

#[link(name = "objc", kind = "dylib")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_allocateClassPair(
        superclass: *mut c_void,
        name: *const c_char,
        extra_bytes: usize,
    ) -> *mut c_void;
    fn class_addMethod(
        cls: *mut c_void,
        name: *mut c_void,
        imp: *const c_void,
        types: *const c_char,
    ) -> i8;
    fn objc_registerClassPair(cls: *mut c_void);
    fn objc_msgSend();
}

type Id = *mut c_void;
type Sel = *mut c_void;

// FourCC constants from Carbon / AppleEvents
const K_INTERNET_EVENT_CLASS: u32 = 0x4755_524C; // 'GURL'
const K_AE_GET_URL: u32 = 0x4755_524C; // 'GURL'
const KEY_DIRECT_OBJECT: u32 = 0x2D2D_2D2D; // '----'
const KEY_SENDER_PID_ATTR: u32 = 0x7370_6964; // 'spid'
const NS_APPLICATION_ACTIVATION_POLICY_PROHIBITED: isize = 2;

static DEDUPLICATOR: OnceLock<Mutex<UrlDeduplicator>> = OnceLock::new();
static HANDLED_ANY_URL: AtomicBool = AtomicBool::new(false);
static IDLE_TIMER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static DELEGATE_INSTANCE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

fn deduplicator() -> &'static Mutex<UrlDeduplicator> {
    DEDUPLICATOR.get_or_init(|| Mutex::new(UrlDeduplicator::new()))
}

unsafe fn cls(name: &[u8]) -> Id {
    objc_getClass(name.as_ptr() as *const c_char)
}

unsafe fn sel(name: &[u8]) -> Sel {
    sel_registerName(name.as_ptr() as *const c_char)
}

unsafe fn msg0(obj: Id, selector: Sel) -> Id {
    let f: extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector)
}

unsafe fn msg1_id(obj: Id, selector: Sel, a1: Id) -> Id {
    let f: extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1)
}

unsafe fn msg1_u32(obj: Id, selector: Sel, a1: u32) -> Id {
    let f: extern "C" fn(Id, Sel, u32) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1)
}

unsafe fn msg1_i32(obj: Id, selector: Sel, a1: i32) -> Id {
    let f: extern "C" fn(Id, Sel, i32) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1)
}

unsafe fn msg1_isize_bool(obj: Id, selector: Sel, a1: isize) -> i8 {
    let f: extern "C" fn(Id, Sel, isize) -> i8 = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1)
}

unsafe fn msg1_bool_void(obj: Id, selector: Sel, a1: i8) {
    let f: extern "C" fn(Id, Sel, i8) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1);
}

unsafe fn msg0_void(obj: Id, selector: Sel) {
    let f: extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector);
}

unsafe fn msg1_id_void(obj: Id, selector: Sel, a1: Id) {
    let f: extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, a1);
}

unsafe fn msg0_i32(obj: Id, selector: Sel) -> i32 {
    let f: extern "C" fn(Id, Sel) -> i32 = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector)
}

unsafe fn msg0_usize(obj: Id, selector: Sel) -> usize {
    let f: extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector)
}

unsafe fn msg1_usize(obj: Id, selector: Sel, idx: usize) -> Id {
    let f: extern "C" fn(Id, Sel, usize) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, selector, idx)
}

unsafe fn nsstring(s: &str) -> Id {
    let Ok(cstr) = CString::new(s) else {
        return std::ptr::null_mut();
    };
    let ns_str_cls = cls(b"NSString\0");
    let f: extern "C" fn(Id, Sel, *const c_char) -> Id =
        std::mem::transmute(objc_msgSend as *const c_void);
    f(ns_str_cls, sel(b"stringWithUTF8String:\0"), cstr.as_ptr())
}

unsafe fn from_nsstring(obj: Id) -> Option<String> {
    if obj.is_null() {
        return None;
    }
    let f: extern "C" fn(Id, Sel) -> *const c_char =
        std::mem::transmute(objc_msgSend as *const c_void);
    let ptr = f(obj, sel(b"UTF8String\0"));
    if ptr.is_null() {
        return None;
    }
    Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

pub fn open_route(result: &RouteResult) {
    unsafe {
        let pool = msg0(msg0(cls(b"NSAutoreleasePool\0"), sel(b"alloc\0")), sel(b"init\0"));

        let ns_url_str = nsstring(&result.url_string);
        if ns_url_str.is_null() {
            msg0_void(pool, sel(b"drain\0"));
            return;
        }
        let target_url = msg1_id(cls(b"NSURL\0"), sel(b"URLWithString:\0"), ns_url_str);
        if target_url.is_null() {
            msg0_void(pool, sel(b"drain\0"));
            return;
        }

        let workspace = msg0(cls(b"NSWorkspace\0"), sel(b"sharedWorkspace\0"));
        if workspace.is_null() {
            msg0_void(pool, sel(b"drain\0"));
            return;
        }

        let Some(target_bundle_id) = result.target_bundle_id.as_deref() else {
            let f: extern "C" fn(Id, Sel, Id) -> i8 =
                std::mem::transmute(objc_msgSend as *const c_void);
            let _ = f(workspace, sel(b"openURL:\0"), target_url);
            msg0_void(pool, sel(b"drain\0"));
            return;
        };

        let ns_bundle = nsstring(target_bundle_id);
        let mut app_url = msg1_id(
            workspace,
            sel(b"URLForApplicationWithBundleIdentifier:\0"),
            ns_bundle,
        );

        if app_url.is_null() && !result.is_custom_scheme {
            let safari = nsstring("com.apple.Safari");
            app_url = msg1_id(
                workspace,
                sel(b"URLForApplicationWithBundleIdentifier:\0"),
                safari,
            );
        }

        if !app_url.is_null() {
            let open_cfg = msg0(
                cls(b"NSWorkspaceOpenConfiguration\0"),
                sel(b"configuration\0"),
            );
            msg1_bool_void(
                open_cfg,
                sel(b"setActivates:\0"),
                if result.open_in_background { 0 } else { 1 },
            );
            let urls_arr = msg1_id(cls(b"NSArray\0"), sel(b"arrayWithObject:\0"), target_url);
            let f: extern "C" fn(Id, Sel, Id, Id, Id, Id) =
                std::mem::transmute(objc_msgSend as *const c_void);
            f(
                workspace,
                sel(b"openURLs:withApplicationAtURL:configuration:completionHandler:\0"),
                urls_arr,
                app_url,
                open_cfg,
                std::ptr::null_mut(),
            );
        } else if result.is_custom_scheme {
            let f: extern "C" fn(Id, Sel, Id) -> i8 =
                std::mem::transmute(objc_msgSend as *const c_void);
            let _ = f(workspace, sel(b"openURL:\0"), target_url);
        }

        msg0_void(pool, sel(b"drain\0"));
    }
}

unsafe fn reset_idle_timer(seconds: f64) {
    let prev = IDLE_TIMER.swap(std::ptr::null_mut(), Ordering::SeqCst);
    if !prev.is_null() {
        msg0_void(prev, sel(b"invalidate\0"));
    }
    let delegate = DELEGATE_INSTANCE.load(Ordering::SeqCst);
    if delegate.is_null() {
        return;
    }
    let clamped = seconds.max(0.1);
    let f: extern "C" fn(Id, Sel, f64, Id, Sel, Id, i8) -> Id =
        std::mem::transmute(objc_msgSend as *const c_void);
    let timer = f(
        cls(b"NSTimer\0"),
        sel(b"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:\0"),
        clamped,
        delegate,
        sel(b"idleTimerFired:\0"),
        std::ptr::null_mut(),
        0,
    );
    IDLE_TIMER.store(timer, Ordering::SeqCst);
}

fn dispatch_url(url_string: &str, source_app: Option<&str>) {
    if let Ok(mut dedupe) = deduplicator().lock() {
        if dedupe.should_skip(url_string) {
            return;
        }
    }
    HANDLED_ANY_URL.store(true, Ordering::SeqCst);

    let config = load_bridge_config(None).unwrap_or_else(|_| BridgeConfig::default());
    let result = resolve_route(url_string, source_app, &config, SELF_BUNDLE_ID);
    open_route(&result);
    unsafe {
        reset_idle_timer(config.idle_exit_seconds);
    }
}

extern "C" fn app_will_finish_launching(this: Id, _cmd: Sel, _notif: Id) {
    unsafe {
        let mgr = msg0(
            cls(b"NSAppleEventManager\0"),
            sel(b"sharedAppleEventManager\0"),
        );
        let f: extern "C" fn(Id, Sel, Id, Sel, u32, u32) =
            std::mem::transmute(objc_msgSend as *const c_void);
        f(
            mgr,
            sel(b"setEventHandler:andSelector:forEventClass:andEventID:\0"),
            this,
            sel(b"handleGetURLEvent:withReplyEvent:\0"),
            K_INTERNET_EVENT_CLASS,
            K_AE_GET_URL,
        );
    }
}

extern "C" fn app_did_finish_launching(_this: Id, _cmd: Sel, _notif: Id) {
    if !HANDLED_ANY_URL.load(Ordering::SeqCst) {
        let config = load_bridge_config(None).unwrap_or_else(|_| BridgeConfig::default());
        unsafe {
            reset_idle_timer(config.idle_exit_seconds);
        }
    }
}

extern "C" fn handle_get_url_event(_this: Id, _cmd: Sel, event: Id, _reply: Id) {
    unsafe {
        let param_desc = msg1_u32(event, sel(b"paramDescriptorForKeyword:\0"), KEY_DIRECT_OBJECT);
        if param_desc.is_null() {
            return;
        }
        let ns_url = msg0(param_desc, sel(b"stringValue\0"));
        let Some(url_string) = from_nsstring(ns_url) else {
            return;
        };

        let sender_desc = msg1_u32(
            event,
            sel(b"attributeDescriptorForKeyword:\0"),
            KEY_SENDER_PID_ATTR,
        );
        let source_app = if !sender_desc.is_null() {
            let pid = msg0_i32(sender_desc, sel(b"int32Value\0"));
            let running_app = msg1_i32(
                cls(b"NSRunningApplication\0"),
                sel(b"runningApplicationWithProcessIdentifier:\0"),
                pid,
            );
            if !running_app.is_null() {
                from_nsstring(msg0(running_app, sel(b"bundleIdentifier\0")))
            } else {
                None
            }
        } else {
            None
        };

        dispatch_url(&url_string, source_app.as_deref());
    }
}

extern "C" fn app_open_urls(_this: Id, _cmd: Sel, _app: Id, urls: Id) {
    unsafe {
        if urls.is_null() {
            return;
        }
        let count = msg0_usize(urls, sel(b"count\0"));
        for i in 0..count {
            let url_obj = msg1_usize(urls, sel(b"objectAtIndex:\0"), i);
            if !url_obj.is_null() {
                if let Some(url_str) = from_nsstring(msg0(url_obj, sel(b"absoluteString\0"))) {
                    dispatch_url(&url_str, None);
                }
            }
        }
    }
}

extern "C" fn idle_timer_fired(_this: Id, _cmd: Sel, _timer: Id) {
    unsafe {
        let app = msg0(cls(b"NSApplication\0"), sel(b"sharedApplication\0"));
        msg1_id_void(app, sel(b"terminate:\0"), std::ptr::null_mut());
    }
}

pub fn run_app_loop() -> i32 {
    unsafe {
        let pool = msg0(msg0(cls(b"NSAutoreleasePool\0"), sel(b"alloc\0")), sel(b"init\0"));

        let super_cls = cls(b"NSObject\0");
        let delegate_cls = objc_allocateClassPair(
            super_cls,
            b"URIBridgeAppDelegate\0".as_ptr() as *const c_char,
            0,
        );
        if !delegate_cls.is_null() {
            class_addMethod(
                delegate_cls,
                sel(b"applicationWillFinishLaunching:\0"),
                app_will_finish_launching as *const c_void,
                b"v@:@\0".as_ptr() as *const c_char,
            );
            class_addMethod(
                delegate_cls,
                sel(b"applicationDidFinishLaunching:\0"),
                app_did_finish_launching as *const c_void,
                b"v@:@\0".as_ptr() as *const c_char,
            );
            class_addMethod(
                delegate_cls,
                sel(b"handleGetURLEvent:withReplyEvent:\0"),
                handle_get_url_event as *const c_void,
                b"v@:@@\0".as_ptr() as *const c_char,
            );
            class_addMethod(
                delegate_cls,
                sel(b"application:openURLs:\0"),
                app_open_urls as *const c_void,
                b"v@:@@\0".as_ptr() as *const c_char,
            );
            class_addMethod(
                delegate_cls,
                sel(b"idleTimerFired:\0"),
                idle_timer_fired as *const c_void,
                b"v@:@\0".as_ptr() as *const c_char,
            );
            objc_registerClassPair(delegate_cls);
        }

        let app = msg0(cls(b"NSApplication\0"), sel(b"sharedApplication\0"));
        let _ = msg1_isize_bool(
            app,
            sel(b"setActivationPolicy:\0"),
            NS_APPLICATION_ACTIVATION_POLICY_PROHIBITED,
        );

        let delegate_cls_ref = cls(b"URIBridgeAppDelegate\0");
        let delegate = msg0(msg0(delegate_cls_ref, sel(b"alloc\0")), sel(b"init\0"));
        DELEGATE_INSTANCE.store(delegate, Ordering::SeqCst);
        msg1_id_void(app, sel(b"setDelegate:\0"), delegate);
        msg0_void(app, sel(b"run\0"));

        msg0_void(pool, sel(b"drain\0"));
        0
    }
}
