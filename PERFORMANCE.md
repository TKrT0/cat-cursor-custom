# Optimización y Rendimiento — Cat Cursor (Linux KDE Plasma 6 & Windows 10/11)

Este documento resume la arquitectura de rendimiento de **Cat Cursor** en **Linux (KDE Plasma 6 / Wayland)** y **Windows 10/11**, las optimizaciones ya implementadas en el código, cómo medir el consumo real y las mejoras recomendadas para mantener uso mínimo de CPU, GPU y batería.

---

## 1. Presupuesto de rendimiento (Resumen comparativo)

| Métrica / Aspecto | Núcleo Rust (`catcursor-core`) | Linux (KDE Plasma 6 / KWin) | Windows 10/11 (Win32 Nativo) |
|---|---|---|---|
| **Simulación por frame** | **< 50 µs** (verificado en test `engine_frame_budget_under_50us`) | Compartido (FFI C directo) | Compartido (FFI C directo) |
| **Render del compañero** | SDF analítico (máx. 96 primitivas en textura `5×96 RGBA32F`) | Nativo dentro del pase GL de KWin (sin ventana extra) | Overlay `512×512` WGL OpenGL 3.3 Core → `UpdateLayeredWindow` |
| **Partículas de superhéroe** | Máx. 512 partículas (`3×512 RGBA32F`) | **1 draw call** por lote (`spark.vert/frag`) | **1 draw call** por lote (`spark.vert/frag`) |
| **Repintado de pantalla** | AABB estricto por frame (`canvas_bounds`, `spark_bounds`) | Solo *dirty rect* exacto (nunca pantalla completa) | Solo DIB de `512×512` (~1 MB vs ~33 MB en 4K fullscreen) |
| **Studio cerrado en bandeja** | — | **0 MB VRAM de GPUI** (sale de `Application::run()`) | **0 MB VRAM de GPUI** (sale de `Application::run()`) |
| **En juegos / videos fullscreen** | — | **0% GPU** (`isSuppressed()`, restaura cursor nativo) | **0% GPU** (`SW_HIDE` + restaura cursor + reposo 45 ms) |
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

### C. Linux — KDE Plasma 6 / Wayland (`kwin-effect`)
- **Integración directa en el compositor:** no crea ventanas overlay ni hace *readback* CPU↔GPU; dibuja el shader SDF y las partículas directamente sobre el framebuffer de KWin.
- **Dirty rects mínimos:** `scheduleRepaint()` solo marca como sucia la unión exacta del personaje, las partículas activas y el ovillo, reduciendo drásticamente el trabajo del compositor en monitores 1440p/4K/144Hz.
- **Caché de texturas 2D:** los efectos 2D (globos de texto, juguetes, ovillo, stickers) solo se vuelven a rasterizar cuando cambian de estado, giro, tema o DPI.
- **Auto-supresión limpia:** si la pantalla está bloqueada, el selector de color está activo, la app oculta el cursor o la ventana activa está en pantalla completa (`isFullScreen()`), KWin omite el render por completo y devuelve el cursor nativo.

### D. Windows 10 / 11 (`win_backend.rs` + `stage_gl.rs`)
- **Ventana *layered* compacta (`512×512`):** en lugar de copiar un buffer de toda la pantalla (que en 4K o multimonitor consumiría decenas de MB por frame), el overlay usa un DIB top-down de `512×512` centrado en el compañero (~1 MB por actualización con `UpdateLayeredWindow` + `AC_SRC_ALPHA`).
- **Un único pase FBO para 3 capas:** en el mismo contexto WGL OpenGL 3.3 Core se dibujan en orden las partículas de superhéroe (1 draw call), el cuerpo SDF y el punto guía de clic, con un solo `glReadPixels`.
- **FPS adaptativo (`want_fps`) en el overlay:** el bucle nativo de Windows respeta automáticamente la cadencia del motor (**60 FPS** activo / `16 ms`, **30 FPS** en calma / `33 ms`, **15 FPS** dormido / `66 ms`), ahorrando ~75% de CPU/GPU en reposo.
- **Auto-ocultado en juegos y videos (3 capas de detección):**
  1. `SHQueryUserNotificationState` (juegos D3D/Vulkan fullscreen, `QUNS_BUSY`, modo presentación, bloqueo `Win+L`).
  2. `GetCursorInfo` (`!CURSOR_SHOWING` cuando un juego o reproductor oculta el puntero).
  3. Detección de ventanas *Borderless Fullscreen* cubriendo el 100% del monitor activo.
  - Al activarse, oculta la ventana (`SW_HIDE`), restaura el cursor nativo (`SPI_SETCURSORS`) y entra en reposo de baja frecuencia (**0% GPU**).

---

## 3. Cómo medir el rendimiento en ambos sistemas

### Linux (KDE Plasma 6)
```bash
# 1. Benchmark unitario del motor Rust (< 50 µs por frame)
cargo test --release -p catcursor-core -- --nocapture

# 2. Estado y contadores en vivo del efecto KWin
./catcursor-ctl.sh debug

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
2. **Render 2D de globos de texto, juguetes y ovillo en el overlay de Windows:** añadir un pase ligero equivalente a `shared/cat2d` para mostrar también el ovillo y los globos de voz (`¡MIAU!`) en el escritorio de Windows con caché por suciedad.
