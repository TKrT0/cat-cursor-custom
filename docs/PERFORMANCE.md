# Optimización y Rendimiento — Cat Cursor (Linux KDE Plasma 6 & Windows 10/11)

Este documento resume la arquitectura de rendimiento de **Cat Cursor** en **Linux (KDE Plasma 6 / Wayland)** y **Windows 10/11**, las optimizaciones ya implementadas en el código, cómo medir el consumo real y las mejoras recomendadas para mantener uso mínimo de CPU, GPU y batería.

---

## 1. Presupuesto de rendimiento (Resumen comparativo)

| Métrica / Aspecto | Núcleo Rust (`catcursor-core`) | Linux (KDE Plasma 6 / KWin) | Windows 10/11 (Win32 Nativo) |
|---|---|---|---|
| **Simulación por frame** | **< 50 µs** (verificado en test `engine_frame_budget_under_50us`) | Compartido (FFI C directo) | Compartido (FFI C directo) |
| **Render del compañero** | SDF analítico (máx. 96 primitivas en textura `5×96 RGBA32F`) | Nativo dentro del pase GL de KWin (sin ventana extra) | Overlay dinámico (`~190×180` en reposo hasta `1280×1280` con estelas) WGL OpenGL 3.3 Core → `UpdateLayeredWindow` |
| **Partículas de superhéroe** | Máx. 512 partículas (`3×512 RGBA32F`) | **1 draw call** por lote (`spark.vert/frag`) | **1 draw call** por lote (`spark.vert/frag`) + temporizador 1 ms (`60.0 FPS` constantes) |
| **Repintado de pantalla** | AABB estricto por frame (`canvas_bounds`, `spark_bounds`) | Solo *dirty rect* exacto (nunca pantalla completa) | Solo sub-rectángulo exacto (`gl.scissor` + `UpdateLayeredWindow`) |
| **Studio cerrado en bandeja** | — | **0 MB VRAM de GPUI** (sale de `Application::run()`) | **0 MB VRAM de GPUI** (sale de `Application::run()`) |
| **En juegos / videos fullscreen** | — | **0% GPU** (`isSuppressed()` por monitor, restaura cursor nativo) | **0% GPU y 0 ms input lag** (`SW_HIDE` + desengancha `WH_MOUSE_LL`/`WH_KEYBOARD_LL` + restaura cursor) |
| **Tamaño binario Studio (`release`)** | LTO `thin` + `opt-level = 3` + `strip = "symbols"` | ~22 MB (`cat-cursor`) + ~1.9 MB (`catcursor_effect.so`) | Binario único autocontenido (`cat-cursor.exe`) |

---

## 2. Optimizaciones ya implementadas

### A. Núcleo compartido (`crates/catcursor-core`)
- **Simulación sub-50 µs:** la física de resortes, poses, rig, juguetes, ovillo y partículas corre en Rust puro optimizado (`opt-level = 3`, `lto = "thin"`, `panic = "abort"`), validada por el test unitario `engine_frame_budget_under_50us`.
- **Descarte temprano en GPU (`uBounds`):** `catcursor-core` calcula el rectángulo envolvente exacto (`canvas_bounds`) del cuerpo en cada frame y lo pasa a `shaders/cat.frag`, evitando evaluar las primitivas SDF en píxeles transparentes.
- **FPS adaptativo (`want_fps`):** el motor calcula automáticamente la tasa necesaria según actividad:
  - **60 FPS** en movimiento, clics, partículas o juego.
  - **30 FPS** en reposo tranquilo (> 1.5 s sin movimiento ni partículas).
  - **15 FPS** dormido profundo (> 45 s inactivo).

### B. Studio GPUI bajo demanda (`crates/catcursor-studio`)
- **Liberación total de GPU al cerrar la ventana:** tanto en Linux como en Windows, al iniciar con `--background` o cerrar el Studio (`×`, `Esc`, `Ctrl+W` o clic en bandeja), `Application::run()` termina por completo y libera el contexto gráfico de GPUI (Vulkan/DirectX 11), el contexto OpenGL offscreen del Stage (EGL/WGL) y toda la VRAM asociada. En segundo plano solo quedan los hilos livianos de bandeja, IPC/D-Bus y audio.
- **VRAM constante y *throttling* inteligente en la vista previa:** `CatStudioView` libera explícitamente las texturas `RenderImage` del frame anterior (`window.drop_image`), convierte RGBA→BGRA en una sola pasada saltando píxeles transparentes (`stage_gl.rs`), y ajusta automáticamente la vista previa a **60 FPS** cuando la ventana está enfocada y **20 FPS** (`50 ms`) cuando queda abierta en segundo plano (reduciendo ~66% el uso de GPU sin cerrarla).
- **Audio bajo demanda:**
  - En Linux (`sound.rs`), el stream de PulseAudio/PipeWire se abre solo cuando suena un efecto y se cierra automáticamente tras **1.5 s** de silencio.
  - En Windows (`sound.rs`), el mezclador polifónico (hasta 8 voces) usa `waveOut` nativo de WinMM con un *ring-buffer* de 4 bloques y queda dormido en `Condvar::wait` (0% CPU) cuando no hay sonido.

### C. Linux — KDE Plasma 6 / Wayland (`platforms/linux/kwin-effect`)
- **Integración directa en el compositor:** no crea ventanas overlay ni hace *readback* CPU↔GPU; dibuja el shader SDF y las partículas directamente sobre el framebuffer de KWin.
- **Dirty rects mínimos:** `scheduleRepaint()` solo marca como sucia la unión exacta del personaje, las partículas activas y el ovillo, reduciendo drásticamente el trabajo del compositor en monitores 1440p/4K/144Hz.
- **Caché de texturas 2D:** los efectos 2D (globos de texto, juguetes, ovillo, stickers) solo se vuelven a rasterizar cuando cambian de estado, giro, tema o DPI.
- **Auto-supresión limpia:** si la pantalla está bloqueada, el selector de color está activo, la app oculta el cursor o la ventana activa está en pantalla completa (`isFullScreen()`), KWin omite el render por completo y devuelve el cursor nativo.

### D. Linux — Hyprland & wlroots (`platform/linux/layer/` + `hyprland_ipc.rs`)
- **Render directo GPU (`wl_egl_window` + GLES 3.0):** sin FBO ni *readback* CPU; limpia el *backbuffer* con `glClear` rápido de hardware y restringe el sombreado con `gl.scissor` al rectángulo sucio.
- **0 MB VRAM en reposo/OFF/fullscreen:** `detach_and_release_egl()` desmapea la superficie (`attach(None)`) y destruye el contexto de ventana EGL en monitores inactivos, en pausa o en pantalla completa.
- **Eventos push en `.socket2.sock`:** los cambios de workspace, monitores y fullscreen bloquean en kernel (**0% CPU en reposo**).
- **Cómo medir RAM, CPU e hilos en Hyprland:**
  ```bash
  # CPU%, RAM física (RSS en KB) e hilos activos
  ps -eo pid,pcpu,pmem,rss,nlwp,comm -C cat-cursor

  # Desglose de hilos (overlay, hypr-ipc-events, evdev, tray)
  ps -L -o pid,tid,pcpu,comm -C cat-cursor

  # Memoria detallada (PSS/RSS)
  grep -E 'VmRSS|VmSwap|Threads' /proc/$(pidof cat-cursor)/status
  ```
- **Oportunidades de optimización identificadas (wlroots):**
  1. **Multiplexar `evdev` en 1 solo hilo (`poll()`):** hoy `evdev_input.rs` abre un hilo por cada `/dev/input/event*` legible (hasta 15–25 hilos en laptops); filtrar solo dispositivos mouse/teclado o usar `poll()` reduce a **1 hilo**.
  2. **Superficie `layer-shell` dinámica acotada (`set_margin` + `set_size`):** pasar de una superficie EGL a pantalla completa (~16–64 MB según resolución/escala) a un recuadro dinámico (`~220×220` en reposo hasta `1024×1024` con estelas) reduciría la VRAM del overlay a **~1–2 MB**.
  3. **Reutilizar buffer de stack en `poll_cursor()` y `tex_sub_image_2d` en `layer/gl.rs`:** evita asignaciones de `String` y reasignaciones de textura 2D FX en cada frame.

### E. Windows 10 / 11 (`platform/windows/backend.rs` + `stage_gl.rs`)
- **Ventana *layered* con rectángulo dinámico (`~190×180` hasta `1280×1280`):** en reposo o sin partículas solo renderiza (`gl.scissor`), lee (`glReadPixels`) y transfiere vía `UpdateLayeredWindow` el cuadro mínimo alrededor del compañero (`~136 KB`). Cuando un superhéroe corre y genera estelas largas, expande el sub-rectángulo automáticamente hasta `1280×1280` sin recortar partículas y sin reasignar el FBO/DIB.
- **Hilo de hooks dedicado (`cat-win-hooks`) sin bloqueos:** `WH_MOUSE_LL`, `WH_KEYBOARD_LL` y `SetWinEventHook` viven en su propio bucle `GetMessageW` puro (cero `sleep`, cero OpenGL) y se **desenganchan completamente (`UnhookWindowsHookEx`)** cuando el compañero está en OFF o suprimido por un juego en pantalla completa — eliminando cualquier latencia o *jitter* de ratón en juegos de Steam.
- **Cadencia exacta de 60.0 FPS + FPS adaptativo:** `timeBeginPeriod(1)` + *deadline pacing* eliminan el tick por defecto de `15.625 ms` de Windows, manteniendo **60.0 FPS** suaves en actividad, **30 FPS** en calma y **15 FPS** dormido.
- **Cursor de hardware Mini-Gato (`48×48`) sobre superficies protegidas de DWM:** cuando el puntero pasa sobre la barra de tareas, previews de aplicaciones (`TaskListThumbnailWnd`), menú Inicio o Administrador de tareas, cambia atómicamente a un cursor de hardware con el avatar actual + punto guía en el hotspot `(5, 5)` y oculta el overlay de fondo.
- **Auto-ocultado multimonitor en juegos y videos (3 capas de detección):**
  1. `SHQueryUserNotificationState` (juegos D3D/Vulkan fullscreen exclusivos, modo presentación, bloqueo `Win+L`).
  2. `GetCursorInfo` (`!CURSOR_SHOWING` cuando un juego o reproductor oculta el puntero).
  3. Detección por monitor de ventanas *Borderless Fullscreen* (`MonitorFromWindow == MonitorFromPoint`: un juego/video en el monitor 2 no oculta al compañero en el monitor 1).
  - Al activarse, oculta la ventana (`SW_HIDE`), desengancha los hooks de entrada, restaura el cursor nativo (`SPI_SETCURSORS`) y entra en reposo de baja frecuencia (**0% GPU / 0 ms input lag**).

---

## 3. Cómo medir el rendimiento en ambos sistemas

### Linux (KDE Plasma 6)
```bash
# 1. Benchmark unitario del motor Rust (< 50 µs por frame)
cargo test --release -p catcursor-core -- --nocapture

# 2. Estado y contadores en vivo del efecto KWin
./scripts/linux/catcursor-ctl.sh debug

# 3. Memoria y CPU del demonio en segundo plano (--background)
ps -o pid,pcpu,pmem,rss,comm -C cat-cursor
```

### Windows 10 / 11
- **Administrador de tareas (`Ctrl+Shift+Esc`):**
  - Con el **Studio cerrado en la bandeja**, `cat-cursor.exe` debe mantenerse en consumo bajo de RAM y ~0% GPU cuando estás en juegos/videos fullscreen.
  - Con el **Studio abierto**, el uso de GPU corresponde a la vista previa interactiva a 60 FPS (`640×580`) y baja inmediatamente al cerrarlo a la bandeja.
- **Benchmark del motor en Windows:**
  ```powershell
  cargo test --release -p catcursor-core -- --nocapture
  ```

---

## 4. Próximas optimizaciones opcionales (Futuro)

1. **DirectComposition + swapchain GPU sin `glReadPixels` en Windows:** reemplazar `glReadPixels` + `UpdateLayeredWindow` por una superficie directa de DirectComposition (`IDCompositionDevice` + `DXGI_ALPHA_MODE_PREMULTIPLIED`) para eliminar la transferencia GPU→CPU del overlay `512×512`.
2. **Render 2D de globos de texto, juguetes y ovillo en el overlay de Windows:** añadir un pase ligero equivalente a `platforms/linux/kwin-effect/src/cat2d.cpp` para mostrar también el ovillo y los globos de voz (`¡MIAU!`) en el escritorio de Windows con caché por suciedad.
