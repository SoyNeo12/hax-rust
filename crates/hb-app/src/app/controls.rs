use hb_core::Input;
use macroquad::prelude::KeyCode;

macro_rules! codes {
    ($($key:ident:$dom:literal),+ $(,)?) => {
        pub fn name(key:KeyCode)->Option<&'static str> {match key { $(KeyCode::$key=>Some($dom),)+ _=>None }}

    }
}
codes! {
    A:"KeyA",
    B:"KeyB",
    C:"KeyC",
    D:"KeyD",
    E:"KeyE",
    F:"KeyF",
    G:"KeyG",
    H:"KeyH",
    I:"KeyI",
    J:"KeyJ",
    K:"KeyK",
    L:"KeyL",
    M:"KeyM",
    N:"KeyN",
    O:"KeyO",
    P:"KeyP",
    Q:"KeyQ",
    R:"KeyR",
    S:"KeyS",
    T:"KeyT",
    U:"KeyU",
    V:"KeyV",
    W:"KeyW",
    X:"KeyX",
    Y:"KeyY",
    Z:"KeyZ",
    Key0:"Digit0",
    Key1:"Digit1",
    Key2:"Digit2",
    Key3:"Digit3",
    Key4:"Digit4",
    Key5:"Digit5",
    Key6:"Digit6",
    Key7:"Digit7",
    Key8:"Digit8",
    Key9:"Digit9",
    Space:"Space",
    Comma:"Comma",
    Minus:"Minus",
    Period:"Period",
    Slash:"Slash",
    Semicolon:"Semicolon",
    Equal:"Equal",
    Backslash:"Backslash",
    Backspace:"Backspace",
    Enter:"Enter",
    Tab:"Tab",
    Insert:"Insert",
    Delete:"Delete",
    Home:"Home",
    End:"End",
    PageUp:"PageUp",
    PageDown:"PageDown",
    Pause:"Pause",
    CapsLock:"CapsLock",
    ScrollLock:"ScrollLock",
    NumLock:"NumLock",
    PrintScreen:"PrintScreen",
    Up:"ArrowUp",
    Down:"ArrowDown",
    Left:"ArrowLeft",
    Right:"ArrowRight",
    LeftBracket:"BracketLeft",
    RightBracket:"BracketRight",
    LeftControl:"ControlLeft",
    RightControl:"ControlRight",
    LeftAlt:"AltLeft",
    RightAlt:"AltRight",
    LeftShift:"ShiftLeft",
    RightShift:"ShiftRight",
    LeftSuper:"MetaLeft",
    RightSuper:"MetaRight",
    Kp0:"Numpad0",
    Kp1:"Numpad1",
    Kp2:"Numpad2",
    Kp3:"Numpad3",
    Kp4:"Numpad4",
    Kp5:"Numpad5",
    Kp6:"Numpad6",
    Kp7:"Numpad7",
    Kp8:"Numpad8",
    Kp9:"Numpad9",
    KpAdd:"NumpadAdd",
    KpSubtract:"NumpadSubtract",
    KpMultiply:"NumpadMultiply",
    KpDivide:"NumpadDivide",
    KpDecimal:"NumpadDecimal",
    KpEnter:"NumpadEnter",
    KpEqual:"NumpadEqual",
    F1:"F1",
    F2:"F2",
    F3:"F3",
    F4:"F4",
    F5:"F5",
    F6:"F6",
    F7:"F7",
    F8:"F8",
    F9:"F9",
    F10:"F10",
    F11:"F11",
    F12:"F12",
    F13:"F13",
    F14:"F14",
    F15:"F15",
    F16:"F16",
    F17:"F17",
    F18:"F18",
    F19:"F19",
    F20:"F20",
    F21:"F21",
    F22:"F22",
    F23:"F23",
    F24:"F24",
    F25:"F25",
    GraveAccent:"Backquote",
    Apostrophe:"Quote",
    World1:"IntlBackslash",
    Menu:"ContextMenu",
}

#[derive(Clone, Copy)]
pub enum Edge {
    Down(KeyCode),
    Up(KeyCode),
    Blur,
    Restore,
}
#[derive(Default)]
pub struct EdgeQueue(pub Vec<Edge>);
impl macroquad::miniquad::EventHandler for EdgeQueue {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn key_down_event(&mut self, key: KeyCode, _: macroquad::miniquad::KeyMods, _repeat: bool) {
        self.0.push(Edge::Down(key));
    }
    fn key_up_event(&mut self, key: KeyCode, _: macroquad::miniquad::KeyMods) {
        self.0.push(Edge::Up(key));
    }
    fn window_minimized_event(&mut self) {
        self.0.push(Edge::Blur);
    }
    fn window_restored_event(&mut self) {
        self.0.push(Edge::Restore);
    }
}
#[derive(Debug, PartialEq)]
pub enum Command {
    Input(Input),
    ToggleChat,
    Pause,
}

#[derive(Default)]
pub struct Held {
    actions: u8,
    blurred: bool,
}
impl Held {
    pub fn clear(&mut self) {
        self.actions = 0;
    }
    pub fn blurred(&self) -> bool {
        self.blurred
    }
    pub fn input(&self) -> Input {
        Input::from_bits(u32::from(self.actions & 31))
    }
    pub fn event(
        &mut self,
        e: Edge,
        bindings: &[Vec<String>; 6],
        enabled: bool,
    ) -> Option<Command> {
        let before = self.actions;
        match e {
            Edge::Blur => {
                self.clear();
                self.blurred = true;
            }
            Edge::Restore => self.blurred = false,
            _ if !enabled || self.blurred => return None,

            Edge::Down(KeyCode::P) => return Some(Command::Pause),
            Edge::Down(k) | Edge::Up(k) => {
                let name = name(k)?;
                let i = bindings
                    .iter()
                    .position(|keys| keys.iter().any(|key| key == name))?;
                let bit = 1 << i;
                if matches!(e, Edge::Down(_)) {
                    self.actions |= bit;
                } else {
                    self.actions &= !bit;
                }
            }
        }
        if (self.actions ^ before) & 31 != 0 {
            Some(Command::Input(self.input()))
        } else if self.actions & !before & 32 != 0 {
            Some(Command::ToggleChat)
        } else {
            None
        }
    }
}

