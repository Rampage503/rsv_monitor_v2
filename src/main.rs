// Copyright (c) 2026 Rampage503. All rights reserved.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Shape, Stroke};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::System;
use windows::Win32::Foundation::{CloseHandle, POINT};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, FindWindowW, GetCursorPos, GetMessageW, HMENU,
    MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG,
    SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_HOTKEY,
};
use windows::core::{PCWSTR, w};

const AZUL: Color32 = Color32::from_rgb(51, 153, 255);
const NARANJA: Color32 = Color32::from_rgb(255, 149, 0);
const ROJO: Color32 = Color32::from_rgb(255, 59, 48);
const PISTA: Color32 = Color32::from_rgb(45, 45, 45);

const URL_DONAR: &str = "https://paypal.me/RampageSv";
const TITULO: &str = "rsv_monitor v2";

const TEMP_ADVERTENCIA: f32 = 80.0;
const TEMP_CRITICA: f32 = 90.0;

const BASE_ANCHO: f32 = 560.0;
const BASE_ALTO: f32 = 190.0;

const OPACIDADES: [f32; 5] = [1.0, 0.9, 0.75, 0.6, 0.45];
const TAMANOS: [f32; 5] = [0.5, 0.75, 1.0, 1.25, 1.5];

fn main() -> eframe::Result {
    let imagen = image::load_from_memory(include_bytes!("../assets/rsv-monitor-logo.png"))
        .expect("No se pudo cargar el logo de RSV Monitor")
        .into_rgba8();
    let (icono_ancho, icono_alto) = imagen.dimensions();
    let icono = Arc::new(egui::IconData {
        rgba: imagen.into_raw(),
        width: icono_ancho,
        height: icono_alto,
    });

    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITULO)
            .with_icon(icono)
            .with_inner_size([BASE_ANCHO, BASE_ALTO])
            .with_min_inner_size([200.0, 70.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        TITULO,
        opciones,
        Box::new(|cc| Ok(Box::new(App::new(cc.egui_ctx.clone())))),
    )
}

#[derive(Default, Clone, Copy)]
struct Datos {
    cpu_temp: Option<f32>,
    gpu_temp: Option<f32>,
    fps: Option<f32>,
    lhm_ok: bool,
}

struct App {
    sys: System,
    ram: f32,
    ultima: Instant,
    datos: Arc<Mutex<Datos>>,

    opacidad: f32,
    siempre_visible: bool,
    click_through: Arc<AtomicBool>,
    error_atajo: Arc<AtomicBool>,
}

impl App {
    fn new(ctx: egui::Context) -> Self {
        let mut sys = System::new().expect("No se pudo iniciar sysinfo");
        sys.refresh_memory();

        let datos = Arc::new(Mutex::new(Datos::default()));
        let compartido = Arc::clone(&datos);

        // Lee LibreHardwareMonitor y RTSS en un hilo aparte.
        std::thread::spawn(move || {
            loop {
                let lhm = leer_lhm();
                let lhm_ok = lhm.is_some();
                let (cpu, gpu) = lhm.unwrap_or((None, None));
                let fps = leer_rtss();

                if let Ok(mut d) = compartido.lock() {
                    d.cpu_temp = cpu;
                    d.gpu_temp = gpu;
                    d.fps = fps;
                    d.lhm_ok = lhm_ok;
                }

                std::thread::sleep(Duration::from_secs(1));
            }
        });

        let click_through = Arc::new(AtomicBool::new(false));
        let error_atajo = Arc::new(AtomicBool::new(false));

        hilo_atajo(Arc::clone(&click_through), Arc::clone(&error_atajo), ctx);

        Self {
            sys,
            ram: 0.0,
            ultima: Instant::now(),
            datos,
            opacidad: 1.0,
            siempre_visible: true,
            click_through,
            error_atajo,
        }
    }

    fn actualizar(&mut self) {
        self.sys.refresh_memory();
        self.ram = self.sys.used_memory() as f32 / self.sys.total_memory() as f32 * 100.0;
    }
}

// Atajo global Ctrl + H.
fn hilo_atajo(click_through: Arc<AtomicBool>, error_atajo: Arc<AtomicBool>, ctx: egui::Context) {
    std::thread::spawn(move || unsafe {
        // 0x48 es el código de la tecla H.
        if RegisterHotKey(None, 1, MOD_CONTROL | MOD_NOREPEAT, 0x48).is_err() {
            error_atajo.store(true, Ordering::SeqCst);
            ctx.request_repaint();
            return;
        }

        let mut msg = MSG::default();

        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                let nuevo_estado = !click_through.fetch_xor(true, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(nuevo_estado));
                ctx.request_repaint();
            }
        }
    });
}

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn agregar(m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, texto: &str) {
    let t = ancho(texto);
    let _ = unsafe { AppendMenuW(m, flags, id, PCWSTR(t.as_ptr())) };
}

fn marca(activo: bool) -> MENU_ITEM_FLAGS {
    if activo {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    }
}

fn menu_nativo(app: &App, lhm_ok: bool) -> u32 {
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), w!("rsv_monitor v2")) else {
            return 0;
        };

        let (Ok(menu), Ok(sub_op), Ok(sub_tam)) =
            (CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu())
        else {
            return 0;
        };

        for (i, v) in OPACIDADES.iter().enumerate() {
            let pct = (v * 100.0).round() as i32;
            let activo = (app.opacidad * 100.0).round() as i32 == pct;
            agregar(sub_op, marca(activo), 10 + i, &format!("{pct}%"));
        }

        for (i, f) in TAMANOS.iter().enumerate() {
            agregar(
                sub_tam,
                MF_STRING,
                20 + i,
                &format!("{}%", (f * 100.0).round() as i32),
            );
        }

        agregar(menu, MF_STRING, 1, "Donar ❤");
        agregar(menu, marca(app.siempre_visible), 2, "Siempre visible");
        agregar(
            menu,
            marca(app.click_through.load(Ordering::SeqCst)),
            3,
            "Click-through (ignorar mouse)\tCtrl+H",
        );
        agregar(menu, MF_SEPARATOR, 0, "");
        agregar(menu, MF_POPUP | MF_STRING, sub_op.0 as usize, "Opacidad");
        agregar(
            menu,
            MF_POPUP | MF_STRING,
            sub_tam.0 as usize,
            "Ajustar tamaño",
        );
        agregar(menu, MF_SEPARATOR, 0, "");

        let estado = if lhm_ok {
            "LHM: CONECTADO"
        } else {
            "LHM: SIN CONEXIÓN"
        };
        agregar(menu, MF_STRING | MF_GRAYED, 0, estado);
        agregar(menu, MF_SEPARATOR, 0, "");
        agregar(menu, MF_STRING, 99, "Cerrar");

        let mut punto = POINT::default();
        let _ = GetCursorPos(&mut punto);
        let _ = SetForegroundWindow(hwnd);

        let elegido = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            punto.x,
            punto.y,
            Some(0),
            hwnd,
            None,
        );

        let _ = DestroyMenu(menu);
        elegido.0 as u32
    }
}

// Lee FPS de RivaTuner (RTSSSharedMemoryV2).
fn leer_rtss() -> Option<f32> {
    unsafe {
        let mapeo = OpenFileMappingW(FILE_MAP_READ.0, false, w!("RTSSSharedMemoryV2")).ok()?;
        let vista = MapViewOfFile(mapeo, FILE_MAP_READ, 0, 0, 0);

        if vista.Value.is_null() {
            let _ = CloseHandle(mapeo);
            return None;
        }

        let base = vista.Value as *const u8;
        let leer = |desp: usize| -> u32 { std::ptr::read_unaligned(base.add(desp) as *const u32) };

        let mut fps = None;
        let firma = leer(0);
        let version = leer(4);

        if (firma == 0x5254_5353 || firma == 0x5353_5452) && version >= 0x0002_0000 {
            let tam_entrada = leer(8) as usize;
            let desp_entradas = leer(12) as usize;
            let cantidad = leer(16) as usize;

            let mut mejor_t1 = 0u32;

            for i in 0..cantidad.min(256) {
                let e = desp_entradas + i * tam_entrada;

                if leer(e) == 0 {
                    continue;
                }

                let t0 = leer(e + 268);
                let t1 = leer(e + 272);
                let cuadros = leer(e + 276);

                if t1 > t0 && cuadros > 0 && t1 >= mejor_t1 {
                    mejor_t1 = t1;
                    fps = Some(1000.0 * cuadros as f32 / (t1 - t0) as f32);
                }
            }
        }

        let _ = UnmapViewOfFile(vista);
        let _ = CloseHandle(mapeo);
        fps
    }
}

// Lee http://localhost:8085/data.json y devuelve las temperaturas de CPU y GPU.
fn leer_lhm() -> Option<(Option<f32>, Option<f32>)> {
    let mut resp = ureq::get("http://localhost:8085/data.json").call().ok()?;

    let texto = resp.body_mut().read_to_string().ok()?;
    let json: Value = serde_json::from_str(&texto).ok()?;

    let mut temps = Vec::new();
    recorrer(&json, &mut temps);

    let cpu = temps
        .iter()
        .find(|(n, _)| n.contains("Package") || n.contains("Tctl") || n.contains("Tdie"))
        .or_else(|| temps.iter().find(|(n, _)| n.contains("CPU")))
        .map(|(_, t)| *t);

    let gpu = temps
        .iter()
        .find(|(n, _)| n.starts_with("GPU Core"))
        .or_else(|| temps.iter().find(|(n, _)| n.contains("GPU")))
        .map(|(_, t)| *t);

    Some((cpu, gpu))
}

fn recorrer(n: &Value, out: &mut Vec<(String, f32)>) {
    if let (Some(valor), Some(nombre)) = (
        n.get("Value").and_then(|v| v.as_str()),
        n.get("Text").and_then(|t| t.as_str()),
    ) {
        if valor.contains("°C") {
            let num = valor.replace("°C", "").replace(',', ".");

            if let Ok(t) = num.trim().parse::<f32>() {
                out.push((nombre.to_string(), t));
            }
        }
    }

    if let Some(hijos) = n.get("Children").and_then(|c| c.as_array()) {
        for h in hijos {
            recorrer(h, out);
        }
    }
}

fn fmt_temp(t: Option<f32>) -> String {
    t.map_or("--".to_string(), |v| format!("{:.0}°", v))
}

fn color_temperatura(temp: Option<f32>) -> Color32 {
    match temp {
        Some(t) if t >= TEMP_CRITICA => ROJO,
        Some(t) if t >= TEMP_ADVERTENCIA => NARANJA,
        _ => AZUL,
    }
}

fn circulo(
    p: &egui::Painter,
    c: Pos2,
    s: f32,
    a: f32,
    pct: f32,
    valor: &str,
    etiqueta: &str,
    color: Color32,
) {
    let radio = 55.0 * s;
    let grosor = 14.0 * s;
    let color = color.gamma_multiply(a);
    let blanco = Color32::WHITE.gamma_multiply(a);

    p.circle_stroke(c, radio, Stroke::new(grosor, PISTA.gamma_multiply(a)));

    let barrido = pct.clamp(0.0, 100.0) / 100.0 * std::f32::consts::TAU;

    if barrido > 0.01 {
        let inicio = -std::f32::consts::FRAC_PI_2;
        let pasos = 64;
        let punto = |ang: f32| Pos2::new(c.x + radio * ang.cos(), c.y + radio * ang.sin());

        let puntos: Vec<Pos2> = (0..=pasos)
            .map(|i| punto(inicio + barrido * i as f32 / pasos as f32))
            .collect();

        p.add(Shape::line(puntos, Stroke::new(grosor, color)));
        p.circle_filled(punto(inicio), grosor / 2.0, color);
        p.circle_filled(punto(inicio + barrido), grosor / 2.0, color);
    }

    p.text(
        c,
        Align2::CENTER_CENTER,
        valor,
        FontId::proportional(34.0 * s),
        blanco,
    );

    p.text(
        Pos2::new(c.x, c.y + radio + 32.0 * s),
        Align2::CENTER_CENTER,
        etiqueta,
        FontId::proportional(20.0 * s),
        blanco,
    );
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if self.ultima.elapsed() >= Duration::from_secs(1) {
            self.actualizar();
            self.ultima = Instant::now();
        }

        if self.error_atajo.load(Ordering::SeqCst) {
            egui::Window::new("Error de atajo")
                .collapsible(false)
                .show(&ctx, |ui| {
                    ui.label("Windows no pudo registrar Ctrl + H.");
                    ui.label("Es posible que otra aplicación use esa combinación.");
                });
        }

        let d = self.datos.lock().map(|g| *g).unwrap_or_default();
        let ram = self.ram;
        let alfa = self.opacidad;
        let mut abrir_menu = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::TRANSPARENT))
            .show(ui, |ui| {
                let rect = ui.max_rect();

                let resp = ui.interact(
                    rect,
                    egui::Id::unique("mover"),
                    egui::Sense::click_and_drag(),
                );

                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                if resp.secondary_clicked() {
                    abrir_menu = true;
                }

                let s = (rect.width() / BASE_ANCHO)
                    .min(rect.height() / BASE_ALTO)
                    .max(0.1);

                let ox = rect.left() + (rect.width() - BASE_ANCHO * s) / 2.0;
                let oy = rect.top() + (rect.height() - BASE_ALTO * s) / 2.0;
                let p = ui.painter();

                let items = [
                    (
                        "CPU",
                        fmt_temp(d.cpu_temp),
                        d.cpu_temp.unwrap_or(0.0),
                        color_temperatura(d.cpu_temp),
                    ),
                    (
                        "GPU",
                        fmt_temp(d.gpu_temp),
                        d.gpu_temp.unwrap_or(0.0),
                        color_temperatura(d.gpu_temp),
                    ),
                    ("RAM", format!("{:.0}%", ram), ram, AZUL),
                    (
                        "FPS",
                        d.fps.map_or("--".to_string(), |f| format!("{:.0}", f)),
                        d.fps.unwrap_or(0.0) / 2.4,
                        AZUL,
                    ),
                ];

                for (i, (etiqueta, valor, pct, color)) in items.iter().enumerate() {
                    let c = Pos2::new(ox + (70.0 + i as f32 * 140.0) * s, oy + 80.0 * s);

                    circulo(p, c, s, alfa, *pct, valor, etiqueta, *color);
                }
            });

        if abrir_menu {
            match menu_nativo(self, d.lhm_ok) {
                1 => ctx.open_url(egui::OpenUrl::new_tab(URL_DONAR)),

                2 => {
                    self.siempre_visible = !self.siempre_visible;

                    let nivel = if self.siempre_visible {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    };

                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(nivel));
                }

                3 => {
                    let nuevo_estado = !self.click_through.fetch_xor(true, Ordering::SeqCst);

                    ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(nuevo_estado));
                }

                id @ 10..=14 => {
                    self.opacidad = OPACIDADES[(id - 10) as usize];
                }

                id @ 20..=24 => {
                    let f = TAMANOS[(id - 20) as usize];

                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                        BASE_ANCHO * f,
                        BASE_ALTO * f,
                    )));
                }

                99 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),

                _ => {}
            }
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
