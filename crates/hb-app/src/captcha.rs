use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub enum Challenge {
    Recaptcha(String),
    Turnstile(String),
    HeadlessToken,
}

impl Challenge {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn sitekey(&self) -> &str {
        match self {
            Self::Recaptcha(key) | Self::Turnstile(key) => key,
            Self::HeadlessToken => "",
        }
    }
}

pub struct CaptchaSession {
    pub cancel: Sender<()>,
}

#[cfg(not(target_os = "windows"))]
pub fn solve(
    _challenge: Challenge,
    result: Sender<Result<String, String>>,
) -> Result<CaptchaSession, String> {
    let _ = result;
    Err("el captcha automático sólo está disponible en Windows con WebView2".into())
}

pub fn cleanup_legacy_profiles() {
    #[cfg(target_os = "windows")]
    {
        windows_impl::cleanup_legacy_webview_profiles();
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::cell::{Cell, RefCell};
    use std::ptr;
    use std::rc::{Rc, Weak};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::Duration;

    use serde_json::Value;
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
    use windows::{
        Win32::{
            Foundation::{E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
            Graphics::Gdi,
            System::{Com::*, LibraryLoader},
            UI::{
                Input::KeyboardAndMouse,
                WindowsAndMessaging::{self, MSG, WNDCLASSW},
            },
        },
        core::*,
    };

    use super::{CaptchaSession, Challenge};

    type WebViewResult<T> = std::result::Result<T, String>;

    pub fn solve(
        challenge: Challenge,
        result: Sender<WebViewResult<String>>,
    ) -> WebViewResult<CaptchaSession> {
        let (cancel_tx, cancel_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let outcome = run(challenge, cancel_rx);
            let _ = result.send(outcome);
        });
        Ok(CaptchaSession { cancel: cancel_tx })
    }

    struct ComApartment;

    impl Drop for ComApartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    fn webview_user_data_dir() -> Option<std::path::PathBuf> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("panda-hb-webview2-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    pub fn cleanup_legacy_webview_profiles() {
        if let Ok(exe) = std::env::current_exe() {
            let legacy = exe.with_extension("exe.WebView2");
            let _ = std::fs::remove_dir_all(&legacy);
            let legacy = std::path::PathBuf::from(format!("{}.WebView2", exe.display()));
            let _ = std::fs::remove_dir_all(&legacy);
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = std::path::PathBuf::from(local)
                .join("panda-hb")
                .join("EBWebView");
            let _ = std::fs::remove_dir_all(p);
        }
    }

    fn cleanup_user_data_dir(dir: &std::path::Path) {
        for _ in 0..5 {
            if std::fs::remove_dir_all(dir).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    fn run(challenge: Challenge, cancel: Receiver<()>) -> WebViewResult<String> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|e| e.to_string())?
        };
        let _apartment = ComApartment;
        cleanup_legacy_webview_profiles();
        let user_data_dir = webview_user_data_dir();

        let webview = WebView::create(None, user_data_dir.clone()).map_err(|e| e.to_string())?;
        webview
            .set_title("Verificación")
            .map_err(|e| e.to_string())?
            .set_size(520, 480)
            .map_err(|e| e.to_string())?;

        let receiver = webview.bind_result().map_err(|e| e.to_string())?;
        webview
            .init(&captcha_script(&challenge))
            .map_err(|e| e.to_string())?;
        let url = if matches!(&challenge, Challenge::HeadlessToken) {
            "https://www.haxball.com/headlesstoken"
        } else {
            "https://www.haxball.com/"
        };
        webview.navigate(url).map_err(|e| e.to_string())?;
        let webview_for_run = webview.clone();
        webview_for_run.run(cancel).map_err(|e| e.to_string())?;
        drop(webview);
        if let Some(dir) = user_data_dir.as_deref() {
            cleanup_user_data_dir(dir);
        }

        match receiver.try_recv() {
            Ok(token) => Ok(token),
            Err(_) => Err("la ventana de verificación se cerró sin un token".into()),
        }
    }

    fn captcha_script(challenge: &Challenge) -> String {
        if matches!(challenge, Challenge::HeadlessToken) {
            return headless_token_script();
        }

        let sitekey = serde_json::to_string(challenge.sitekey()).unwrap_or_else(|_| "\"\"".into());

        let (loader, render, render_call) = match challenge {
            Challenge::Recaptcha(_) => (
                "https://www.google.com/recaptcha/api.js?onload=___recaptchaload&render=explicit",
                "window.___recaptchaload = function() { \
                 try { grecaptcha.render(widget, { sitekey: sitekey, theme: 'dark', callback: wrap, 'expired-callback': function(){ status.textContent='La verificación expiró, reintentá.'; }, 'error-callback': function(){ status.textContent='Error en la verificación, reintentá.'; } }); } catch(e) { status.textContent='No se pudo iniciar la verificación.'; } \
                 };",
                "",
            ),
            Challenge::Turnstile(_) => (
                "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit",
                "script.onload = function() { \
                 try { turnstile.render(widget, { sitekey: sitekey, theme: 'dark', callback: wrap, 'expired-callback': function(){ status.textContent='La verificación expiró, reintentá.'; }, 'error-callback': function(){ status.textContent='Error en la verificación, reintentá.'; } }); } catch(e) { status.textContent='No se pudo iniciar la verificación.'; } \
                 };",
                "",
            ),
            Challenge::HeadlessToken => unreachable!("ya se maneja antes"),
        };
        format!(
            r#"(function() {{
  if (window !== window.top) return;
  var sitekey = {sitekey};
  function post(token) {{
    try {{ window.pandaCaptcha(token); }} catch (e) {{}}
  }}
  function show() {{
    if (!document.head || !document.body) {{ setTimeout(show, 20); return; }}
    if (document.getElementById('panda-captcha-host')) return;
    var host = document.createElement('div');
    host.id = 'panda-captcha-host';
    host.style.cssText = 'position:fixed;inset:0;z-index:2147483000;background:#fff;display:flex;align-items:center;justify-content:center;flex-direction:column;gap:10px';
    var card = document.createElement('div');
    card.style.cssText = 'min-height:78px;padding:16px;text-align:center;font:14px Arial';
    var heading = document.createElement('h2');
    heading.textContent = 'Verificación';
    var status = document.createElement('div');
    status.style.cssText = 'font:12px Arial;color:#555;margin:6px 0 10px 0;min-height:16px';
    status.textContent = 'Cargando verificación...';
    var widget = document.createElement('div');
    var retry = document.createElement('button');
    retry.textContent = 'Reintentar';
    retry.style.cssText = 'padding:8px 12px;font:13px Arial;cursor:pointer';
    retry.onclick = function() {{ location.reload(); }};
    card.appendChild(heading);
    card.appendChild(status);
    card.appendChild(widget);
    card.appendChild(retry);
    host.appendChild(card);
    document.body.appendChild(host);
    var done = false;
    var timeout = setTimeout(function() {{
      if (done) return;
      status.textContent = 'Si no aparece, tocá Reintentar.';
    }}, 6000);
    setTimeout(function() {{
      if (done) return;
      status.textContent = 'Reintentando verificación...';
      try {{ location.reload(); }} catch(e) {{}}
    }}, 18000);
    var wrap = function(token) {{ done = true; clearTimeout(timeout); post(token); }};
    var script = document.createElement('script');
    script.src = '{loader}';
    script.async = true;
    script.defer = true;
    script.onerror = function() {{ clearTimeout(timeout); status.textContent = 'No se pudo cargar la verificación.'; }};
    {render}
    document.head.appendChild(script);
    {render_call}
  }}
  show();
}})();"#,
        )
    }

    fn headless_token_script() -> String {
        r#"(function() {
  if (window !== window.top) return;
  function post(token) {
    try { window.pandaCaptcha(token); } catch (e) {}
  }
  function extract(text) {
    const value = (text || '').trim();
    const direct = value.match(/thr1\.[A-Za-z0-9._-]{10,}/);
    if (direct) return direct[0];
    try {
      const data = JSON.parse(value);
      const token = data.token || (data.data && data.data.token) || '';
      if (token) return token;
    } catch (e) {}
    const quoted = value.match(/"(thr1\.[^"]+)"/);
    if (quoted) return quoted[1];
    return '';
  }
  function maybeSend() {
    const path = location.pathname || '';
    const text = (document.body && (document.body.innerText || document.body.textContent) || '').trim();
    const token = extract(text);
    if (token) {
      post(token);
      return true;
    }
    if (path.indexOf('getheadlesstoken') !== -1 && text) {
      let bar = document.getElementById('panda-token-status');
      if (!bar) {
        bar = document.createElement('div');
        bar.id = 'panda-token-status';
        bar.style.cssText = 'position:fixed;left:0;right:0;top:0;z-index:2147483000;padding:8px;text-align:center;font:13px Arial;background:#a33;color:#fff';
        document.body.appendChild(bar);
      }
      bar.textContent = 'No se pudo obtener el token (' + text.slice(0, 160) + '). Volvé e intentá de nuevo.';
      return true;
    }
    return false;
  }
  function show() {
    if (!document.body) { setTimeout(show, 20); return; }
    const path = location.pathname || '';
    if (path.indexOf('getheadlesstoken') !== -1) {
      if (maybeSend()) return;
      setTimeout(show, 100);
      return;
    }
    if (path.indexOf('headlesstoken') === -1) return;
    const status = document.createElement('div');
    status.style.cssText = 'position:fixed;left:0;right:0;top:0;z-index:2147483000;padding:8px;text-align:center;font:13px Arial;background:#222;color:#fff';
    status.textContent = 'Resolvé el captcha y tocá Submit.';
    document.body.appendChild(status);
    const form = document.querySelector('form[action*="getheadlesstoken"]');
    if (form && !form.dataset.pandaBound) {
      form.dataset.pandaBound = '1';
      form.addEventListener('submit', function() {
        const button = form.querySelector('input[type="submit"]');
        if (button) button.disabled = true;
        status.textContent = 'Obteniendo token...';
      });
    }
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', show);
  } else {
    show();
  }
})();"#.to_string()
    }

    struct FrameWindow {
        window: Cell<HWND>,
        size: Cell<SIZE>,
    }

    impl FrameWindow {
        fn new() -> webview2_com::Result<Self> {
            let hwnd = {
                let instance = HINSTANCE(unsafe { LibraryLoader::GetModuleHandleW(None)? }.0);
                let class = WNDCLASSW {
                    hInstance: instance,
                    lpfnWndProc: Some(window_proc),
                    lpszClassName: w!("PandaCaptcha"),
                    ..Default::default()
                };
                unsafe {
                    let _ = WindowsAndMessaging::RegisterClassW(&class);
                    WindowsAndMessaging::CreateWindowExW(
                        Default::default(),
                        w!("PandaCaptcha"),
                        w!("Verificación"),
                        WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                        WindowsAndMessaging::CW_USEDEFAULT,
                        WindowsAndMessaging::CW_USEDEFAULT,
                        WindowsAndMessaging::CW_USEDEFAULT,
                        WindowsAndMessaging::CW_USEDEFAULT,
                        None,
                        None,
                        Some(instance),
                        None,
                    )?
                }
            };
            Ok(Self {
                window: Cell::new(hwnd),
                size: Cell::new(SIZE { cx: 0, cy: 0 }),
            })
        }
    }

    impl Drop for FrameWindow {
        fn drop(&mut self) {
            let hwnd = self.window.take();
            if !hwnd.0.is_null() {
                unsafe {
                    let _ = WindowsAndMessaging::DestroyWindow(hwnd);
                }
            }
        }
    }

    struct WebViewController(ICoreWebView2Controller);

    impl Drop for WebViewController {
        fn drop(&mut self) {
            unsafe {
                let _ = self.0.Close();
            };
        }
    }

    thread_local! { static ACTIVE: RefCell<Weak<WebView>> = const { RefCell::new(Weak::new()) }; }

    struct WebView {
        controller: Rc<WebViewController>,
        webview: Rc<ICoreWebView2>,
        tx: Sender<Box<dyn FnOnce(Rc<WebView>) + Send>>,
        rx: Receiver<Box<dyn FnOnce(Rc<WebView>) + Send>>,
        thread_id: u32,
        bindings: RefCell<
            std::collections::HashMap<
                String,
                Box<dyn FnMut(Vec<Value>) -> webview2_com::Result<Value>>,
            >,
        >,
        frame: Option<FrameWindow>,
        message_token: Cell<Option<i64>>,

        stop: Rc<Cell<bool>>,
    }

    impl WebView {
        fn create(
            parent: Option<HWND>,
            user_data_dir: Option<std::path::PathBuf>,
        ) -> webview2_com::Result<Rc<Self>> {
            let (parent, frame) = match parent {
                Some(hwnd) => (hwnd, None),
                None => {
                    let frame = FrameWindow::new()?;
                    (frame.window.get(), Some(frame))
                }
            };

            let environment = {
                let (tx, rx) = mpsc::channel();
                CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
                    Box::new(move |handler| unsafe {
                        let user_data_owned = user_data_dir
                            .as_ref()
                            .map(|p| CoTaskMemPWSTR::from(p.to_string_lossy().as_ref()));
                        let browser = PCWSTR::null();
                        let user_data = user_data_owned
                            .as_ref()
                            .map(|p| *p.as_ref().as_pcwstr())
                            .unwrap_or(PCWSTR::null());
                        CreateCoreWebView2EnvironmentWithOptions(browser, user_data, None, &handler)
                            .map_err(webview2_com::Error::WindowsError)
                    }),
                    Box::new(move |code, environment| {
                        code?;
                        tx.send(environment.ok_or_else(|| windows::core::Error::from(E_POINTER)))
                            .expect("environment channel");
                        Ok(())
                    }),
                )?;
                rx.recv().map_err(|_| webview2_com::Error::SendError)??
            };

            let controller = Rc::new(WebViewController({
                let (tx, rx) = mpsc::channel();
                CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                    Box::new(move |handler| unsafe {
                        environment
                            .CreateCoreWebView2Controller(parent, &handler)
                            .map_err(webview2_com::Error::WindowsError)
                    }),
                    Box::new(move |code, controller| {
                        code?;
                        tx.send(controller.ok_or_else(|| windows::core::Error::from(E_POINTER)))
                            .expect("controller channel");
                        Ok(())
                    }),
                )?;
                rx.recv().map_err(|_| webview2_com::Error::SendError)??
            }));

            let size = window_size(parent);
            unsafe {
                controller.0.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: size.cx,
                    bottom: size.cy,
                })?;
                controller.0.SetIsVisible(true)?;
            }
            let webview = unsafe { controller.0.CoreWebView2()? };
            unsafe {
                let settings = webview.Settings()?;
                settings.SetAreDefaultContextMenusEnabled(false)?;
                settings.SetAreDevToolsEnabled(false)?;
            }
            if let Some(frame) = frame.as_ref() {
                frame.size.set(size);
            }

            let (tx, rx) = mpsc::channel();
            let thread_id = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
            let view = Rc::new(Self {
                controller,
                webview: Rc::new(webview),
                tx,
                rx,
                thread_id,
                bindings: RefCell::new(std::collections::HashMap::new()),
                frame,
                message_token: Cell::new(None),
                stop: Rc::new(Cell::new(false)),
            });
            view.init("window.external = { invoke: s => window.chrome.webview.postMessage(s) };")?;

            let weak = Rc::downgrade(&view);
            let mut token = 0;
            unsafe {
                view.webview.add_WebMessageReceived(
                    &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                        let (Some(args), Some(bound)) = (args, weak.upgrade()) else {
                            return Ok(());
                        };
                        let mut message = PWSTR(ptr::null_mut());
                        if args.WebMessageAsJson(&mut message).is_ok() {
                            let message = CoTaskMemPWSTR::from(message);
                            if let Value::Object(map) =
                                serde_json::from_str::<Value>(&message.to_string())
                                    .unwrap_or(Value::Null)
                            {
                                let method =
                                    map.get("method").and_then(Value::as_str).unwrap_or("");
                                let params = map
                                    .get("params")
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default();
                                let id = map.get("id").and_then(Value::as_u64).unwrap_or(0);
                                if let Some(callback) = bound.bindings.borrow_mut().get_mut(method)
                                {
                                    let result = callback(params);

                                    if method != "pandaCaptcha" {
                                        match result {
                                            Ok(value) => {
                                                let _ = bound.resolve(id, 0, value);
                                            }
                                            Err(error) => {
                                                let _ = bound.resolve(
                                                    id,
                                                    1,
                                                    Value::String(error.to_string()),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            }

            view.message_token.set(Some(token));
            if view.frame.is_some() {
                ACTIVE.with(|slot| slot.replace(Rc::downgrade(&view)));
            }
            Ok(view)
        }

        fn set_title(&self, title: &str) -> webview2_com::Result<&Self> {
            if let Some(frame) = self.frame.as_ref() {
                let text = CoTaskMemPWSTR::from(title);
                unsafe {
                    let _ = WindowsAndMessaging::SetWindowTextW(
                        frame.window.get(),
                        *text.as_ref().as_pcwstr(),
                    );
                }
            }
            Ok(self)
        }

        fn set_size(&self, width: i32, height: i32) -> webview2_com::Result<&Self> {
            if let Some(frame) = self.frame.as_ref() {
                frame.size.set(SIZE {
                    cx: width,
                    cy: height,
                });
                unsafe {
                    self.controller.0.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: height,
                    })?;
                    let _ = WindowsAndMessaging::SetWindowPos(
                        frame.window.get(),
                        None,
                        0,
                        0,
                        width,
                        height,
                        WindowsAndMessaging::SWP_NOACTIVATE
                            | WindowsAndMessaging::SWP_NOZORDER
                            | WindowsAndMessaging::SWP_NOMOVE,
                    );
                }
            }
            Ok(self)
        }

        fn navigate(&self, url: &str) -> webview2_com::Result<&Self> {
            let url = CoTaskMemPWSTR::from(url);
            unsafe {
                self.webview.Navigate(*url.as_ref().as_pcwstr())?;
            }
            Ok(self)
        }

        fn init(&self, js: &str) -> webview2_com::Result<&Self> {
            let webview = self.webview.clone();
            let js = js.to_string();
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    let js = CoTaskMemPWSTR::from(js.as_str());
                    unsafe {
                        webview
                            .AddScriptToExecuteOnDocumentCreated(*js.as_ref().as_pcwstr(), &handler)
                            .map_err(webview2_com::Error::WindowsError)
                    }
                }),
                Box::new(|code, _| code),
            )?;
            Ok(self)
        }

        fn eval(&self, js: &str) -> webview2_com::Result<&Self> {
            let webview = self.webview.clone();
            let js = js.to_string();
            ExecuteScriptCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    let js = CoTaskMemPWSTR::from(js.as_str());
                    unsafe {
                        webview
                            .ExecuteScript(*js.as_ref().as_pcwstr(), &handler)
                            .map_err(webview2_com::Error::WindowsError)
                    }
                }),
                Box::new(|code, _| code),
            )?;
            Ok(self)
        }

        fn dispatch<F>(&self, f: F) -> webview2_com::Result<&Self>
        where
            F: FnOnce(Rc<WebView>) + Send + 'static,
        {
            self.tx.send(Box::new(f)).expect("dispatch channel");
            unsafe {
                let _ = WindowsAndMessaging::PostThreadMessageW(
                    self.thread_id,
                    WindowsAndMessaging::WM_APP,
                    WPARAM::default(),
                    LPARAM::default(),
                );
            }
            Ok(self)
        }

        fn bind<F>(&self, name: &str, f: F) -> webview2_com::Result<&Self>
        where
            F: FnMut(Vec<Value>) -> webview2_com::Result<Value> + 'static,
        {
            self.bindings
                .borrow_mut()
                .insert(name.to_string(), Box::new(f));
            let js = format!(
                "(function(){{var name='{name}';var RPC=window._rpc=(window._rpc||{{nextSeq:1}});\
                 window[name]=function(){{var seq=RPC.nextSeq++;var promise=new Promise(function(resolve,reject){{RPC[seq]={{resolve:resolve,reject:reject}}}});\
                 window.external.invoke({{id:seq,method:name,params:Array.prototype.slice.call(arguments)}});return promise;}}}})()"
            );
            self.init(&js)
        }

        fn resolve(&self, id: u64, status: i32, result: Value) -> webview2_com::Result<&Self> {
            let method = if status == 0 { "resolve" } else { "reject" };
            let js = format!("window._rpc[{id}].{method}({result});window._rpc[{id}]=undefined;");
            self.dispatch(move |webview| {
                let _ = webview.eval(&js);
            })
        }

        fn bind_result(&self) -> webview2_com::Result<Receiver<String>> {
            let (tx, rx) = mpsc::channel();

            let stop = self.stop.clone();
            self.bind("pandaCaptcha", move |args| {
                if let Some(token) = args.first().and_then(Value::as_str) {
                    let _ = tx.send(token.to_string());
                    stop.set(true);
                }
                Ok(Value::Null)
            })?;
            Ok(rx)
        }

        fn run(self: Rc<Self>, cancel: Receiver<()>) -> webview2_com::Result<()> {
            if let Some(frame) = self.frame.as_ref() {
                let size = frame.size.get();
                let screen_w = unsafe {
                    WindowsAndMessaging::GetSystemMetrics(WindowsAndMessaging::SM_CXSCREEN)
                };
                let screen_h = unsafe {
                    WindowsAndMessaging::GetSystemMetrics(WindowsAndMessaging::SM_CYSCREEN)
                };
                let left = (screen_w - size.cx) / 2;
                let top = (screen_h - size.cy) / 2;
                unsafe {
                    let _ = WindowsAndMessaging::SetWindowPos(
                        frame.window.get(),
                        Some(WindowsAndMessaging::HWND_TOP),
                        left,
                        top,
                        size.cx,
                        size.cy,
                        WindowsAndMessaging::SWP_SHOWWINDOW,
                    );
                    let _ = WindowsAndMessaging::BringWindowToTop(frame.window.get());
                    let _ = WindowsAndMessaging::SetForegroundWindow(frame.window.get());
                    let _ = Gdi::UpdateWindow(frame.window.get());
                    let _ = KeyboardAndMouse::SetFocus(Some(frame.window.get()));
                }
            }

            let mut msg = MSG::default();
            loop {
                while let Ok(f) = self.rx.try_recv() {
                    (f)(self.clone());
                }
                if !matches!(cancel.try_recv(), Err(mpsc::TryRecvError::Empty)) || self.stop.get() {
                    break;
                }
                unsafe {
                    if WindowsAndMessaging::PeekMessageW(
                        &mut msg,
                        None,
                        0,
                        0,
                        WindowsAndMessaging::PM_REMOVE,
                    )
                    .0 != 0
                    {
                        if msg.message == WindowsAndMessaging::WM_QUIT {
                            break;
                        }
                        if msg.message != WindowsAndMessaging::WM_APP {
                            let _ = WindowsAndMessaging::TranslateMessage(&msg);
                            let _ = WindowsAndMessaging::DispatchMessageW(&msg);
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(8));
                    }
                }
            }
            Ok(())
        }
    }

    impl Drop for WebView {
        fn drop(&mut self) {
            let _ = ACTIVE.try_with(|slot| {
                let mut slot = slot.borrow_mut();
                if ptr::eq(slot.as_ptr(), self) {
                    *slot = Weak::new();
                }
            });
            if let Some(token) = self.message_token.take() {
                unsafe {
                    let _ = self.webview.remove_WebMessageReceived(token);
                }
            }
        }
    }

    fn window_size(hwnd: HWND) -> SIZE {
        let mut rect = RECT::default();
        unsafe {
            let _ = WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
        }
        SIZE {
            cx: rect.right - rect.left,
            cy: rect.bottom - rect.top,
        }
    }

    extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> LRESULT {
        let view = ACTIVE
            .try_with(|slot| slot.borrow().upgrade())
            .ok()
            .flatten();
        let Some(view) = view.filter(|v| v.frame.as_ref().is_some_and(|f| f.window.get() == hwnd))
        else {
            return unsafe { WindowsAndMessaging::DefWindowProcW(hwnd, msg, _wparam, _lparam) };
        };
        match msg {
            WindowsAndMessaging::WM_SIZE => {
                let size = window_size(hwnd);
                unsafe {
                    let _ = view.controller.0.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: size.cx,
                        bottom: size.cy,
                    });
                }
                if let Some(frame) = view.frame.as_ref() {
                    frame.size.set(size);
                }
                LRESULT(0)
            }
            WindowsAndMessaging::WM_CLOSE => {
                view.stop.set(true);
                LRESULT(0)
            }
            WindowsAndMessaging::WM_DESTROY => {
                if let Some(frame) = &view.frame {
                    frame.window.set(HWND::default());
                }
                view.stop.set(true);
                LRESULT(0)
            }
            _ => unsafe { WindowsAndMessaging::DefWindowProcW(hwnd, msg, _wparam, _lparam) },
        }
    }
}

#[cfg(target_os = "windows")]
pub use windows_impl::solve;
