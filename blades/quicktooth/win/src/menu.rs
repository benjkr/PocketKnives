//! Owner-drawn rows in a real popup menu. Windows still owns selection, the Device submenu,
//! keyboard navigation and dismissal. The preview and the tray run the same modal loop.
use alloc::vec::Vec;
use core::cell::Cell;
use core::ptr::{null, null_mut};
use pk::wide::to_wide;
use quicktooth_core::host::MenuItem;
use quicktooth_core::popup::{self, Align, Font, Frame};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, ExcludeClipRect, HBITMAP, InvalidateRect, OUT_DEFAULT_PRECIS,
    SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED, ODT_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, FindWindowExW, GWLP_USERDATA, GetWindowLongPtrW, GetWindowThreadProcessId, HMENU, MENUINFO,
    MENUITEMINFOW, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MFT_OWNERDRAW, MFT_SEPARATOR, MIIM_DATA, MIIM_FTYPE, MIM_BACKGROUND,
    SetForegroundWindow, SetMenuInfo, SetMenuItemInfoW, SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_RETURNCMD, TrackPopupMenuEx,
    WM_MEASUREITEM,
};

fn colorref(c: u32) -> u32 {
    ((c & 0xFF) << 16) | (c & 0xFF00) | (c >> 16)
}

/// Draw text once into the core's pixels. A repaint is a single blit, including during motion.
struct Bitmap(Cell<HBITMAP>);

impl Bitmap {
    fn new(f: &Frame) -> Self {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = f.width;
        bmi.bmiHeader.biHeight = -f.height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bmp.is_null() && !bits.is_null() {
                core::ptr::copy_nonoverlapping(f.bgra.as_ptr(), bits.cast(), f.bgra.len());
                let old_bmp = SelectObject(dc, bmp);
                SetBkMode(dc, TRANSPARENT as i32);
                for t in &f.texts {
                    let family = if t.font == Font::Fluent { pk::w!("Segoe Fluent Icons") } else { pk::w!("Segoe UI") };
                    let font = CreateFontW(
                        -t.size,
                        0,
                        0,
                        0,
                        if t.font == Font::Semibold { 600 } else { 400 },
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        OUT_DEFAULT_PRECIS as u32,
                        CLIP_DEFAULT_PRECIS as u32,
                        CLEARTYPE_QUALITY as u32,
                        DEFAULT_PITCH as u32,
                        family,
                    );
                    let old = SelectObject(dc, font);
                    let mut rect = RECT { left: t.left, top: t.y - t.size, right: t.right, bottom: t.y + t.size };
                    let align = match t.align {
                        Align::Left => DT_LEFT,
                        Align::Center => DT_CENTER,
                        Align::Right => DT_RIGHT,
                    };
                    let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align;
                    SetTextColor(dc, colorref(t.color));
                    DrawTextW(dc, to_wide(&t.text).as_ptr(), -1, &mut rect, flags);
                    SelectObject(dc, old);
                    DeleteObject(font);
                }
                SelectObject(dc, old_bmp);
            }
            DeleteDC(dc);
            Self(Cell::new(bmp))
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0.get()) };
    }
}

struct Row {
    face: Bitmap,
    hover: Option<Bitmap>,
    height: i32,
    submenu: bool,
}

struct Menu {
    rows: Vec<Row>,
    width: i32,
    gutter: i32,
    window: Cell<HWND>,
    border: u32,
}

fn append(menu: HMENU, item: &MenuItem) {
    let mut flags = if item.grayed { MF_GRAYED } else { 0 };
    let mut id = item.id as usize;
    if item.separator {
        flags |= MF_SEPARATOR;
    } else if let Some(children) = &item.submenu {
        let sub = unsafe { CreatePopupMenu() };
        for child in children {
            append(sub, child);
        }
        flags |= MF_POPUP;
        id = sub as usize;
    } else if item.checked {
        flags |= MF_CHECKED;
    }
    let text = item.text.as_deref().map(to_wide);
    unsafe { AppendMenuW(menu, flags, id, text.as_ref().map_or(null(), |t| t.as_ptr())) };
}

pub fn track(hwnd: HWND, items: &[MenuItem], scale: f64, light: bool, x: i32, y: i32, flags: u32) -> i32 {
    let menu = unsafe { CreatePopupMenu() };
    let mut rows = Vec::new();
    let mut brush = null_mut();
    let mut width = 0;
    let mut border = 0;
    for (i, item) in items.iter().enumerate() {
        // Keep the string and state on the native item for accessibility. Only the top level
        // uses owner drawing. The item data is an index, never a pointer from a message.
        append(menu, item);
        let info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_DATA | MIIM_FTYPE,
            dwItemData: i,
            fType: MFT_OWNERDRAW | if item.separator { MFT_SEPARATOR } else { 0 },
            ..Default::default()
        };
        unsafe { SetMenuItemInfoW(menu, i as u32, 1, &info) };
        let row = popup::row(item, scale, light);
        if i == 0 {
            width = row.face.width;
            border = colorref(row.face.border);
            brush = unsafe { CreateSolidBrush(colorref(row.face.background)) };
            let mi = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND, hbrBack: brush, ..Default::default() };
            unsafe { SetMenuInfo(menu, &mi) };
        }
        let hover = row.hover.as_ref().map(Bitmap::new);
        rows.push(Row { face: Bitmap::new(&row.face), hover, height: row.face.height, submenu: item.submenu.is_some() });
    }
    // Win32 adds a submenu arrow gutter to the requested width even for owner-drawn menus.
    let gutter = quicktooth_core::math::round(14.0 * scale) as i32;
    let active = Menu { rows, width, gutter, window: Cell::new(null_mut()), border };
    unsafe {
        SetForegroundWindow(hwnd);
        // Both owner windows reserve user data for this scope. The modal call is synchronous
        // on this thread. Restore the enclosing menu even if a nested TrackPopupMenuEx fails.
        let prev = SetWindowLongPtrW(hwnd, GWLP_USERDATA, &active as *const Menu as isize);
        let cmd = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_BOTTOMALIGN | flags, x, y, hwnd, null());
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, prev);
        DestroyMenu(menu);
        DeleteObject(brush);
        cmd
    }
}

/// Called only by our two owner window procedures for WM_MEASUREITEM and WM_DRAWITEM.
pub unsafe fn owner_draw(hwnd: HWND, msg: u32, lp: LPARAM) -> LRESULT {
    unsafe {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Menu;
        let Some(menu) = p.as_ref() else { return 0 };
        if msg == WM_MEASUREITEM {
            let Some(m) = (lp as *mut MEASUREITEMSTRUCT).as_mut() else { return 0 };
            if m.CtlType != ODT_MENU {
                return 0;
            }
            let Some(row) = menu.rows.get(m.itemData) else { return 0 };
            m.itemWidth = (menu.width - menu.gutter) as u32;
            m.itemHeight = row.height as u32;
        } else {
            let Some(d) = (lp as *const DRAWITEMSTRUCT).as_ref() else { return 0 };
            if d.CtlType != ODT_MENU {
                return 0;
            }
            let Some(row) = menu.rows.get(d.itemData) else { return 0 };
            // Owner drawing opts out of the Windows 11 menu theme. Ask DWM to round its frame
            // once the native popup has been created.
            if menu.window.get().is_null()
                && let Some(w) = window()
            {
                menu.window.set(w);
                DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE as _, (&DWMWCP_ROUND as *const i32).cast(), 4);
                DwmSetWindowAttribute(w, DWMWA_BORDER_COLOR as _, (&menu.border as *const u32).cast(), 4);
            }
            let hot = row.hover.as_ref().filter(|_| d.itemState & ODS_SELECTED != 0);
            let bmp = hot.unwrap_or(&row.face);
            let r = d.rcItem;
            let dc = CreateCompatibleDC(d.hDC);
            let old = SelectObject(dc, bmp.0.get());
            BitBlt(d.hDC, r.left + (r.right - r.left - menu.width) / 2, r.top, menu.width, row.height, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteDC(dc);
            if row.submenu {
                // Windows paints a second, always black triangle after WM_DRAWITEM. Exclude
                // just its gutter from this row's DC so only the core's chevron shows.
                ExcludeClipRect(d.hDC, r.right - menu.gutter, r.top, r.right, r.bottom);
            }
        }
        1
    }
}

pub fn update(hwnd: HWND, header: &Frame) {
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Menu;
    let Some(menu) = (unsafe { p.as_ref() }) else { return };
    let Some(row) = menu.rows.first() else { return };
    if header.width != menu.width || header.height != row.height {
        return; // DPI changed during tracking. Windows keeps the original item rectangles.
    }
    let bitmap = Bitmap::new(header);
    if !bitmap.0.get().is_null() {
        row.face.0.swap(&bitmap.0);
        let w = menu.window.get();
        if !w.is_null() {
            let r = RECT { left: 0, top: 0, right: menu.width, bottom: row.height };
            unsafe { InvalidateRect(w, &r, 0) };
        }
    }
}

/// The main menu is below its submenu in Z order. Never capture another thread's popup.
pub fn window() -> Option<HWND> {
    let mut w = null_mut();
    let mut main = None;
    loop {
        w = unsafe { FindWindowExW(null_mut(), w, pk::w!("#32768"), null()) };
        if w.is_null() {
            return main;
        }
        if unsafe { GetWindowThreadProcessId(w, null_mut()) } == unsafe { GetCurrentThreadId() } {
            main = Some(w);
        }
    }
}
