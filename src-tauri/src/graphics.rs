// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Welche Grafikkarte zeichnet: Laptops haben oft eine sparsame und eine schnelle. Das legt sich beim Öffnen des Fensters fest.

use tauri::{AppHandle, WebviewWindow, WebviewWindowBuilder};

/// Namen der schnellen und der sparsamen Karte; leer, wenn es nur eine gibt.
#[cfg(windows)]
pub fn cards() -> Vec<String> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory6, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, DXGI_GPU_PREFERENCE_MINIMUM_POWER};
    let find = || -> windows::core::Result<Vec<String>> {
        // SAFETY: Abfragen ohne eigene Zeiger; die Bibliothek verwaltet die Objekte
        unsafe {
            let factory: IDXGIFactory6 = CreateDXGIFactory1()?;
            let mut found = vec![];
            for wish in [DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, DXGI_GPU_PREFERENCE_MINIMUM_POWER] { found.push(factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(0, wish)?.GetDesc1()?); }
            let id = |i: usize| (found[i].AdapterLuid.LowPart, found[i].AdapterLuid.HighPart);
            if id(0) == id(1) { return Ok(vec![]); }
            Ok(found.iter().map(|d| String::from_utf16_lossy(&d.Description).trim_end_matches('\0').replace("(R)", "").replace("(TM)", "").replace(" Laptop GPU", "").trim().to_string()).collect())
        }
    };
    find().unwrap_or_default()
}
/// Auf dem Mac wählt das System selbst.
#[cfg(not(windows))]
pub fn cards() -> Vec<String> { vec![] }

/// Öffnet das Fenster des Launchers, noch unsichtbar.
pub fn window(app: &AppHandle, saving: bool) -> tauri::Result<WebviewWindow> {
    let config = app.config().app.windows.first().cloned().unwrap_or_default();
    let window = WebviewWindowBuilder::from_config(app, &config)?;
    #[cfg(windows)]
    let window = {
        use tauri::Manager;
        // Die ersten beiden Angaben setzt sonst Tauri selbst
        let card = if saving { "--force_low_power_gpu" } else { "--force_high_performance_gpu" };
        let window = window.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required {card}"));
        // Eigener Ordner je Karte: Beim Neustart läuft der alte Browser noch kurz, und in einem Ordner gelten nur seine Angaben
        match app.path().app_local_data_dir() { Ok(d) if saving => window.data_directory(d.join("sparsam")), _ => window }
    };
    #[cfg(not(windows))]
    let _ = saving;
    window.build()
}
