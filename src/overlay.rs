//! Layered, click-through overlay windows that sit on top of each taskbar.

use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{bail, Context, Result};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, POINT, RECT, SIZE,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumChildWindows, EnumWindows, GetClassNameW,
    GetWindowRect, IsWindow, IsWindowVisible, RegisterClassExW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GWLP_HWNDPARENT, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::render::{VisualSettings, Visualizer};

const OVERLAY_CLASS: PCWSTR = w!("TaskbarVisualizerOverlay");

pub fn register_class(instance: HINSTANCE) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(overlay_proc),
        hInstance: instance,
        lpszClassName: OVERLAY_CLASS,
        ..Default::default()
    };
    unsafe {
        if RegisterClassExW(&class) == 0 {
            let error = GetLastError();
            if error != ERROR_CLASS_ALREADY_EXISTS {
                bail!("could not register the overlay class: {error:?}");
            }
        }
    }
    Ok(())
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
}

static PRESENT_ERROR_LOGGED: AtomicBool = AtomicBool::new(false);

pub struct GdiSurface {
    pub width: usize,
    pub height: usize,
    screen: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u32,
}

impl GdiSurface {
    pub unsafe fn new(width: usize, height: usize) -> Result<Self> {
        let width = width.max(1);
        let height = height.max(1);

        let screen = GetDC(None);
        if screen.is_invalid() {
            bail!("could not get the screen device context");
        }
        let memory = CreateCompatibleDC(Some(screen));
        if memory.is_invalid() {
            ReleaseDC(None, screen);
            bail!("could not create a memory device context");
        }

        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            bail!("could not allocate the overlay pixel buffer");
        }

        let previous = SelectObject(memory, HGDIOBJ(bitmap.0));
        Ok(Self {
            width,
            height,
            screen,
            memory,
            bitmap,
            previous,
            bits: bits as *mut u32,
        })
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width * self.height) }
    }
}

impl Drop for GdiSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.memory, self.previous);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.memory);
            ReleaseDC(None, self.screen);
        }
    }
}

pub struct Overlay {
    pub taskbar: HWND,
    pub rect: RECT,
    pub span: (i32, i32),
    pub blocked: Vec<(i32, i32)>,
    pub visual: Visualizer,
    hwnd: HWND,
    surface: Option<GdiSurface>,
    shown: bool,
}

impl Overlay {
    pub fn new(
        taskbar: HWND,
        rect: RECT,
        instance: HINSTANCE,
        settings: VisualSettings,
        span: (i32, i32),
        blocked: Vec<(i32, i32)>,
    ) -> Result<Self> {
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        let ex_style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                OVERLAY_CLASS,
                w!("Taskbar Visualizer"),
                WS_POPUP,
                rect.left,
                rect.top,
                width,
                height,
                None,
                None,
                Some(instance),
                None,
            )
            .context("could not create the overlay window")?
        };

        let surface = match unsafe { GdiSurface::new(width as usize, height as usize) } {
            Ok(surface) => surface,
            Err(error) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error);
            }
        };

        unsafe {
            // Owning the overlay by its taskbar keeps it above the Windows 11
            // Start menu backdrop, which sits in a higher window band than a
            // plain topmost window.
            if !taskbar.is_invalid() {
                let _ = SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, taskbar.0 as isize);
            }
            // Stay visible when the user peeks at the desktop.
            let exclude = windows::core::BOOL(1);
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK,
                &exclude as *const _ as *const core::ffi::c_void,
                size_of::<windows::core::BOOL>() as u32,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        Ok(Self {
            taskbar,
            rect,
            span,
            blocked,
            visual: Visualizer::new(settings),
            hwnd,
            surface: Some(surface),
            shown: true,
        })
    }

    pub fn render(&mut self, bands: &[f32], waveform: &[f32], dt: f32) {
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return;
        }
        self.visual.update(bands, waveform, dt);

        if let Some(surface) = &mut self.surface {
            let width = surface.width;
            let height = surface.height;
            self.visual
                .draw(surface.pixels(), width, height, self.span, &self.blocked);
        }
        if let Some(surface) = &self.surface {
            self.present(surface);
        }
    }

    fn present(&self, surface: &GdiSurface) {
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return;
        }
        let size = SIZE {
            cx: surface.width as i32,
            cy: surface.height as i32,
        };
        let destination = POINT {
            x: self.rect.left,
            y: self.rect.top,
        };
        let source = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        if let Err(error) = unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                Some(surface.screen),
                Some(&destination),
                Some(&size),
                Some(surface.memory),
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        } {
            if !PRESENT_ERROR_LOGGED.swap(true, Ordering::Relaxed) {
                crate::log(&format!("UpdateLayeredWindow failed: {error:?}"));
            }
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        if self.shown == visible {
            return;
        }
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return;
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        self.shown = visible;
        if visible {
            self.raise();
        }
        crate::log(&format!("overlay visible={visible}"));
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn alive(&self) -> bool {
        !self.hwnd.is_invalid() && unsafe { IsWindow(Some(self.hwnd)).as_bool() }
    }

    /// Moves/resizes the overlay if the taskbar moved, and recreates the DIB.
    pub fn update_rect(&mut self, rect: RECT) -> Result<()> {
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return Ok(());
        }
        if self.rect.left == rect.left
            && self.rect.top == rect.top
            && self.rect.right == rect.right
            && self.rect.bottom == rect.bottom
        {
            return Ok(());
        }

        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        let surface = unsafe { GdiSurface::new(width as usize, height as usize) }?;

        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.left,
                rect.top,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
        }

        self.rect = rect;
        self.surface = Some(surface);
        Ok(())
    }

    pub fn raise(&self) {
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return;
        }
        unsafe {
            // Some shell transitions hide tool windows out from under us.
            // If we are supposed to be visible, put ourselves back on screen.
            if self.shown && !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                crate::log("overlay re-shown after being hidden externally");
            }

            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
            );
        }
    }

    /// Raises the overlay only when the taskbar has climbed above it. Leaving
    /// the z-order alone the rest of the time lets taskbar previews, menus and
    /// other topmost windows appear normally.
    pub fn ensure_above_taskbar(&self) {
        if self.hwnd.is_invalid() || !unsafe { IsWindow(Some(self.hwnd)).as_bool() } {
            return;
        }
        use windows::Win32::UI::WindowsAndMessaging::{
            GetDesktopWindow, GetTopWindow, GetWindow, GW_HWNDNEXT,
        };

        unsafe {
            let mut current = GetTopWindow(Some(GetDesktopWindow())).unwrap_or_default();
            while !current.is_invalid() {
                if current == self.hwnd {
                    return;
                }
                if current == self.taskbar {
                    break;
                }
                current = GetWindow(current, GW_HWNDNEXT).unwrap_or_default();
            }
        }
        self.raise();
    }

    pub fn close(&mut self) {
        self.surface = None;
        if !self.hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.surface = None;
        if !self.hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

/// Returns the primary taskbar followed by any secondary taskbars.
pub fn find_taskbars() -> Vec<HWND> {
    let mut taskbars = Vec::new();
    unsafe {
        if let Ok(hwnd) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
            w!("Shell_TrayWnd"),
            PCWSTR::null(),
        ) {
            if !hwnd.is_invalid() {
                taskbars.push(hwnd);
            }
        }

        let mut secondary: Vec<HWND> = Vec::new();
        let _ = EnumWindows(
            Some(enum_secondary),
            LPARAM(&mut secondary as *mut Vec<HWND> as isize),
        );
        taskbars.extend(secondary);
    }
    taskbars
}

unsafe extern "system" fn enum_secondary(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() {
        return true.into();
    }
    let mut buffer = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buffer);
    if len > 0 {
        let class = String::from_utf16_lossy(&buffer[..len as usize]);
        if class == "Shell_SecondaryTrayWnd" {
            let list = &mut *(lparam.0 as *mut Vec<HWND>);
            list.push(hwnd);
        }
    }
    true.into()
}

pub fn taskbar_rect(taskbar: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(taskbar, &mut rect).ok()? };
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return None;
    }
    Some(rect)
}

pub fn is_alive(taskbar: HWND) -> bool {
    unsafe { IsWindow(Some(taskbar)).as_bool() }
}

#[derive(Default)]
struct TaskbarChildren {
    start_left: Option<i32>,
    tray_left: Option<i32>,
    battery_left: Option<i32>,
}

unsafe extern "system" fn child_probe(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let info = &mut *(lparam.0 as *mut TaskbarChildren);
    let mut buffer = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buffer);
    if len <= 0 {
        return true.into();
    }
    let class = String::from_utf16_lossy(&buffer[..len as usize]);
    if class != "Start" && class != "TrayNotifyWnd" && class != "WirelessBatteryWidget" {
        return true.into();
    }
    // The battery widget can stay around while hidden; ignore it then.
    if class == "WirelessBatteryWidget" && !IsWindowVisible(hwnd).as_bool() {
        return true.into();
    }

    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() {
        return true.into();
    }
    match class.as_str() {
        "Start" => info.start_left = Some(rect.left),
        "TrayNotifyWnd" => info.tray_left = Some(rect.left),
        "WirelessBatteryWidget" => info.battery_left = Some(rect.left),
        _ => {}
    }
    true.into()
}

/// Works out which horizontal slice of a taskbar is free of buttons and tray.
///
/// Windows 11 draws the taskbar buttons with the compositor, so the legacy
/// child window rectangles are not reliable for locating every icon. The
/// Start button, however, marks one edge of the centred button group, and the
/// tray marks the other side of the bar. Preferring the right-hand gap also
/// keeps the widgets/weather card on the left untouched.
pub fn free_span(taskbar: HWND, rect: &RECT, avoid_icons: bool) -> Option<(i32, i32)> {
    let width = rect.right - rect.left;
    let full = (0, width);
    if !avoid_icons {
        return Some(full);
    }

    let mut info = TaskbarChildren::default();
    unsafe {
        let _ = EnumChildWindows(
            Some(taskbar),
            Some(child_probe),
            LPARAM(&mut info as *mut TaskbarChildren as isize),
        );
    }

    let Some(start_left) = info.start_left else {
        return None;
    };
    let mut tray_left = info.tray_left.unwrap_or(rect.right);
    if let Some(battery_left) = info.battery_left {
        tray_left = tray_left.min(battery_left);
    }
    let centre = (rect.left + rect.right) / 2;

    // A centred button group has Start near (but left of) the middle. In the
    // left-aligned layout Start sits at the far left and there is no left gap.
    let centred = start_left > rect.left + 80 && start_left < centre;
    if centred {
        let group_right = 2 * centre - start_left;
        let left_gap = (4, start_left - rect.left - 10);
        let right_gap = (group_right - rect.left + 10, tray_left - rect.left - 10);

        if span_width(right_gap) >= 200 {
            return Some(right_gap);
        }
        if span_width(left_gap) >= 200 {
            return Some(left_gap);
        }
        // With a very crowded taskbar, use the roomier gap even if it is small
        // rather than spilling over the buttons.
        if span_width(right_gap) >= 60 && span_width(right_gap) >= span_width(left_gap) {
            return Some(right_gap);
        }
        if span_width(left_gap) >= 60 {
            return Some(left_gap);
        }
    }

    let safe = (4, tray_left - rect.left - 10);
    if span_width(safe) >= 120 {
        Some(safe)
    } else {
        Some(full)
    }
}

/// Horizontal ranges of the taskbar that must stay transparent so the real
/// buttons, tray and clock show through the overlay. Coordinates are local to
/// the overlay window.
pub fn blocked_spans(taskbar: HWND, rect: &RECT) -> Option<Vec<(i32, i32)>> {
    let width = rect.right - rect.left;
    let mut info = TaskbarChildren::default();
    unsafe {
        let _ = EnumChildWindows(
            Some(taskbar),
            Some(child_probe),
            LPARAM(&mut info as *mut TaskbarChildren as isize),
        );
    }

    let Some(start_left) = info.start_left else {
        return None;
    };
    let mut tray_left = info.tray_left.unwrap_or(rect.right);
    if let Some(battery_left) = info.battery_left {
        tray_left = tray_left.min(battery_left);
    }
    let centre = (rect.left + rect.right) / 2;
    let mut spans = Vec::new();

    // The weather/widgets card sits at the far left when enabled.
    if widgets_enabled() {
        let inset = ((rect.bottom - rect.top) * 2 + 8).min(width);
        if rect.left + inset < start_left - 8 {
            spans.push((0, inset));
        }
    }

    // The centred button group, or the whole button run on a left-aligned bar.
    let centred = start_left > rect.left + 80 && start_left < centre;
    let group_right = if centred {
        2 * centre - start_left
    } else {
        tray_left
    };
    if group_right > start_left + 20 {
        spans.push((
            (start_left - rect.left).max(0),
            (group_right - rect.left).min(width),
        ));
    }

    // The notification area and clock.
    spans.push(((tray_left - rect.left).max(0), width));

    spans.sort_by_key(|span| span.0);
    let mut merged: Vec<(i32, i32)> = Vec::new();
    for (start, end) in spans {
        let start = start.clamp(0, width);
        let end = end.clamp(0, width);
        if end <= start {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            if start <= last.1 + 2 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }
    Some(merged)
}

fn widgets_enabled() -> bool {
    unsafe {
        let mut value: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            w!("TaskbarDa"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        );
        status.is_ok() && value != 0
    }
}

fn span_width(span: (i32, i32)) -> i32 {
    span.1 - span.0
}
