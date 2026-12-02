# RSV Monitor v2

![Logo de RSV Monitor](assets/rsv-monitor-logo.png)

<img width="2048" height="1152" alt="file332 (2)" src="https://github.com/user-attachments/assets/4c821697-16c1-4640-bae5-f5d562f7ae5a" />
<img width="2048" height="1152" alt="file3333" src="https://github.com/user-attachments/assets/5d87d08d-11ba-4b98-92fe-71c297315b23" />


Monitor flotante para Windows que muestra temperaturas de CPU y GPU, uso de memoria RAM y FPS. Su interfaz compacta usa el azul del logo de RSV Monitor; los indicadores de temperatura cambian de color al alcanzar los umbrales configurados.

## Funciones

- Temperaturas de CPU y GPU obtenidas de LibreHardwareMonitor.
- Uso de RAM del sistema.
- FPS de RTSS (RivaTuner Statistics Server), cuando está disponible.
- Modo click-through para dejar pasar el mouse, alternable con **Ctrl + H**.
- Menú contextual para opacidad, tamaño, ventana siempre visible y cierre.
- Indicador de temperatura azul por debajo de 80 °C, naranja desde 80 °C y rojo desde 90 °C.

Los umbrales se pueden cambiar en `src/main.rs` con las constantes `TEMP_ADVERTENCIA` y `TEMP_CRITICA`.

## Requisitos

- Windows 10 u 11.
- Rust y Cargo.
- LibreHardwareMonitor con su servidor web habilitado en `http://localhost:8085/data.json` para las temperaturas.
- RTSS para mostrar FPS. Si RTSS no está ejecutándose o no comparte datos, el indicador muestra `--`.

## Ejecutar

Desde la carpeta del repositorio:

```powershell
cargo run --release
```

Para compilar sin abrir la aplicación:

```powershell
cargo check --release
```

El ejecutable se genera en `target/release/rsv_monitor_v2.exe`.

## Uso

- Pulsa el botón derecho sobre la ventana para abrir el menú.
- Usa **Ctrl + H** para activar o desactivar click-through incluso cuando la ventana está ignorando el mouse.
- Las temperaturas cambian a naranja a partir de 80 °C y a rojo a partir de 90 °C.

## Derechos de autor

Copyright (c) 2026 Rampage503. Todos los derechos reservados. Consulta `LICENSE`.
