import catVertSrc from '../shaders/cat.vert?raw';
import catFragSrc from '../shaders/cat.frag?raw';

export interface BuiltinStyle {
  id: string;
  name: string;
  animal?: string;
  fur?: string;
  accent?: string;
  power?: string;
}

export interface PetTheme {
  id: string;
  label: string;
  tagline: string;
  defaultAct: number;
  clickAct: number;
  bgA: string;
  bgB: string;
  accent: string;
  accentHover: string;
  orbA: string;
  orbB: string;
  cardTint: string;
}

// Act IDs matching crates/catcursor-core/src/pose.rs
export const ACT = {
  Idle: 0,
  Walk: 1,
  Run: 2,
  Sit: 3,
  Loading: 4,
  Sleep: 5,
  Wake: 6,
  LeftPaw: 7,
  RightPaw: 8,
  BothPaws: 9,
  Drag: 10,
  Fall: 11,
  Purr: 12,
  Stretch: 13,
  Meow: 14,
  Roll: 15,
  Play: 16,
} as const;

export const PET_THEMES: PetTheme[] = [
  {
    id: 'voltpaw',
    label: 'Voltpaw',
    tagline: 'Lightning hero in full sprint',
    defaultAct: ACT.Run,
    clickAct: ACT.BothPaws,
    bgA: '#FFF7DA',
    bgB: '#E2EAFF',
    accent: '#3B4CC4',
    accentHover: '#2E3CA8',
    orbA: '#FCE181',
    orbB: '#B8CCFF',
    cardTint: '#EEF2FF',
  },
  {
    id: 'emberfox',
    label: 'Emberfox',
    tagline: 'Flame fox with playful pounce',
    defaultAct: ACT.Play,
    clickAct: ACT.RightPaw,
    bgA: '#FFE9DE',
    bgB: '#FFD8CE',
    accent: '#C23F27',
    accentHover: '#A3321D',
    orbA: '#FFB694',
    orbB: '#F8A9C2',
    cardTint: '#FFF0E8',
  },
  {
    id: 'frostbun',
    label: 'Frostbun',
    tagline: 'Glacier bunny with crisp ice roll',
    defaultAct: ACT.Roll,
    clickAct: ACT.Purr,
    bgA: '#E3F6F9',
    bgB: '#E7E2FC',
    accent: '#286A9E',
    accentHover: '#1F5682',
    orbA: '#A6E3F0',
    orbB: '#C7BCF7',
    cardTint: '#EDF8FC',
  },
  {
    id: 'marmalade',
    label: 'Marmalade',
    tagline: 'Classic ginger cat on desktop stroll',
    defaultAct: ACT.Walk,
    clickAct: ACT.Purr,
    bgA: '#FFF1E0',
    bgB: '#FADCC6',
    accent: '#B55130',
    accentHover: '#964125',
    orbA: '#F7C299',
    orbB: '#F9E0A8',
    cardTint: '#FDF4EA',
  },
  {
    id: 'manitas',
    label: 'Manitas',
    tagline: 'Chonky raccoon waving hello',
    defaultAct: ACT.LeftPaw,
    clickAct: ACT.Meow,
    bgA: '#E4F2E8',
    bgB: '#E8E3D5',
    accent: '#2B694D',
    accentHover: '#21533C',
    orbA: '#B5DFC4',
    orbB: '#E2D0B1',
    cardTint: '#EFF7F1',
  },
  {
    id: 'duskclaw',
    label: 'Duskclaw',
    tagline: 'Shadow hero prowling at twilight',
    defaultAct: ACT.Run,
    clickAct: ACT.Meow,
    bgA: '#EFE6FC',
    bgB: '#F7DCF0',
    accent: '#64379B',
    accentHover: '#502A7E',
    orbA: '#CEB6F5',
    orbB: '#F0B6DF',
    cardTint: '#F5EEFD',
  },
  {
    id: 'roky',
    label: 'Roky',
    tagline: 'Stoic pet rock that rolls when poked',
    defaultAct: ACT.Idle,
    clickAct: ACT.Roll,
    bgA: '#F4EAE3',
    bgB: '#E8D9D2',
    accent: '#66483C',
    accentHover: '#4F372E',
    orbA: '#DFC5B4',
    orbB: '#D8B7C2',
    cardTint: '#F7F1EC',
  },
  {
    id: 'mise',
    label: 'Mise',
    tagline: 'Tiny cartoon rat darting fast',
    defaultAct: ACT.Run,
    clickAct: ACT.Play,
    bgA: '#FDE8F0',
    bgB: '#F3D6E8',
    accent: '#A33868',
    accentHover: '#872C55',
    orbA: '#F6B5D0',
    orbB: '#D8BEF5',
    cardTint: '#FDF0F5',
  },
];

interface WasmExports {
  memory: WebAssembly.Memory;
  builtins_count: () => number;
  builtins_json_ptr: () => number;
  builtins_json_len: () => number;
  frame_buf_ptr: () => number;
  render_frame: (
    styleIdx: number,
    act: number,
    yaw: number,
    dt: number,
    scale: number,
    shadow: number,
  ) => number;
  render_frame_slot: (
    slotId: number,
    styleIdx: number,
    act: number,
    yaw: number,
    dt: number,
    scale: number,
    shadow: number,
  ) => number;
}

interface WasmRuntime {
  exports: WasmExports;
  builtins: BuiltinStyle[];
  indexById: Map<string, number>;
}

let wasmPromise: Promise<WasmRuntime> | null = null;

export function loadCatWasm(wasmUrl: string): Promise<WasmRuntime> {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const response = await fetch(wasmUrl);
      if (!response.ok) {
        throw new Error(`Failed to load WASM (${response.status})`);
      }
      const bytes = await response.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(bytes, {});
      const exports = instance.exports as unknown as WasmExports;

      const ptr = exports.builtins_json_ptr();
      const len = exports.builtins_json_len();
      const jsonBytes = new Uint8Array(exports.memory.buffer, ptr, len);
      const jsonStr = new TextDecoder().decode(jsonBytes);
      const builtins = JSON.parse(jsonStr) as BuiltinStyle[];

      const indexById = new Map<string, number>();
      builtins.forEach((b, idx) => {
        indexById.set(b.id.toLowerCase(), idx);
      });

      return { exports, builtins, indexById };
    })();
  }
  return wasmPromise;
}

export class WebGLCatCanvas {
  private canvas: HTMLCanvasElement;
  private gl: WebGL2RenderingContext;
  private prog: WebGLProgram;
  private vao: WebGLVertexArrayObject;
  private vbo: WebGLBuffer;
  private primsTex: WebGLTexture;
  private locs: {
    mvp: WebGLUniformLocation | null;
    u: WebGLUniformLocation | null;
    bounds: WebGLUniformLocation | null;
    tex: WebGLUniformLocation | null;
    alpha: WebGLUniformLocation | null;
  };

  private runtime: WasmRuntime;
  private slotId = 0;
  private styleIdx = 0;
  private act: number = ACT.Idle;
  private tempAct: number | null = null;
  private tempActUntil = 0;
  private yaw = -1.85;
  private targetYaw = -1.85;
  private scale = 2.0;
  private shadow = 1.0;
  private paused = false;
  private visible = true;
  private dragging = false;
  private lastDragX = 0;
  private autoSpin = false;
  private lastFrameMs = performance.now();
  private rafId = 0;
  private readonly verts = new Float32Array(24);
  private readonly mvp = new Float32Array(16);

  constructor(
    canvas: HTMLCanvasElement,
    runtime: WasmRuntime,
    options?: {
      slotId?: number;
      petId?: string;
      act?: number;
      yaw?: number;
      scale?: number;
      shadow?: number;
      interactive?: boolean;
      autoSpin?: boolean;
    },
  ) {
    const gl = canvas.getContext('webgl2', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: true,
    });
    if (!gl) {
      throw new Error('WebGL2 not supported');
    }

    this.canvas = canvas;
    this.gl = gl;
    this.runtime = runtime;

    if (options?.slotId !== undefined) this.slotId = options.slotId;
    if (options?.petId) this.setPetById(options.petId);
    if (options?.act !== undefined) this.act = options.act;
    if (options?.yaw !== undefined) {
      this.yaw = options.yaw;
      this.targetYaw = options.yaw;
    }
    if (options?.scale !== undefined) this.scale = options.scale;
    if (options?.shadow !== undefined) this.shadow = options.shadow;
    if (options?.autoSpin !== undefined) this.autoSpin = options.autoSpin;

    this.prog = this.createProgram();
    this.locs = {
      mvp: gl.getUniformLocation(this.prog, 'modelViewProjectionMatrix'),
      u: gl.getUniformLocation(this.prog, 'u'),
      bounds: gl.getUniformLocation(this.prog, 'uBounds'),
      tex: gl.getUniformLocation(this.prog, 'uPrimsTex'),
      alpha: gl.getUniformLocation(this.prog, 'uAlpha'),
    };

    const vao = gl.createVertexArray();
    const vbo = gl.createBuffer();
    const tex = gl.createTexture();
    if (!vao || !vbo || !tex) {
      throw new Error('Failed to initialize WebGL2 buffers');
    }
    this.vao = vao;
    this.vbo = vbo;
    this.primsTex = tex;

    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 16, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 16, 8);
    gl.bindVertexArray(null);

    gl.bindTexture(gl.TEXTURE_2D, this.primsTex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 5, 96, 0, gl.RGBA, gl.FLOAT, null);

    if (options?.interactive) {
      this.bindInteraction();
    }

    const observer = new IntersectionObserver(
      (entries) => {
        this.visible = entries[0]?.isIntersecting ?? true;
      },
      { rootMargin: '120px' },
    );
    observer.observe(this.canvas);

    this.renderSingleFrame(0);
    this.loop();
  }

  private createProgram(): WebGLProgram {
    const gl = this.gl;
    const header = '#version 300 es\nprecision highp float;\n';
    const vs = this.compileShader(gl.VERTEX_SHADER, header + catVertSrc);
    const fs = this.compileShader(gl.FRAGMENT_SHADER, header + catFragSrc);
    const prog = gl.createProgram();
    if (!prog) throw new Error('WebGLProgram creation failed');
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(prog) ?? 'Shader link error');
    }
    return prog;
  }

  private compileShader(type: number, src: string): WebGLShader {
    const gl = this.gl;
    const shader = gl.createShader(type);
    if (!shader) throw new Error('WebGLShader creation failed');
    gl.shaderSource(shader, src);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(shader) ?? 'Shader compile error';
      gl.deleteShader(shader);
      throw new Error(log);
    }
    return shader;
  }

  private bindInteraction(): void {
    this.canvas.addEventListener('pointerdown', (e) => {
      this.dragging = true;
      this.lastDragX = e.clientX;
      this.canvas.setPointerCapture(e.pointerId);
    });
    this.canvas.addEventListener('pointermove', (e) => {
      if (!this.dragging) return;
      const dx = e.clientX - this.lastDragX;
      this.lastDragX = e.clientX;
      this.yaw += dx * 0.016;
      this.targetYaw = this.yaw;
    });
    const endDrag = () => {
      this.dragging = false;
    };
    this.canvas.addEventListener('pointerup', endDrag);
    this.canvas.addEventListener('pointercancel', endDrag);
  }

  public setPetById(id: string): void {
    const idx = this.runtime.indexById.get(id.toLowerCase());
    if (idx !== undefined) {
      this.styleIdx = idx;
    }
  }

  public setAct(act: number): void {
    this.act = act;
  }

  public triggerTempAct(act: number, durationMs = 1150): void {
    this.tempAct = act;
    this.tempActUntil = performance.now() + durationMs;
  }

  public clearTempAct(): void {
    this.tempAct = null;
    this.tempActUntil = 0;
  }

  public setTargetYaw(yaw: number): void {
    if (!this.dragging) {
      this.targetYaw = yaw;
    }
  }

  public setScale(scale: number): void {
    this.scale = Math.max(0.5, Math.min(3.8, scale));
  }

  public setPaused(paused: boolean): void {
    this.paused = paused;
  }

  public renderSingleFrame(dtSec: number): void {
    const gl = this.gl;
    const { exports } = this.runtime;
    const activeAct =
      this.tempAct !== null && performance.now() < this.tempActUntil ? this.tempAct : this.act;

    const primCount = exports.render_frame_slot(
      this.slotId,
      this.styleIdx,
      activeAct,
      this.yaw,
      dtSec,
      this.scale,
      this.shadow,
    );

    const ptr = exports.frame_buf_ptr();
    const mem = exports.memory.buffer;
    const uFloats = new Float32Array(mem, ptr, 64);
    const bounds = new Float32Array(mem, ptr + 64 * 4, 4);
    const primFloats = new Float32Array(mem, ptr + 69 * 4, primCount * 20);

    const fw = this.canvas.width;
    const fh = this.canvas.height;
    gl.viewport(0, 0, fw, fh);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.primsTex);
    if (primCount > 0) {
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 5, primCount, gl.RGBA, gl.FLOAT, primFloats);
    }

    const qw = 240 * this.scale;
    const qh = 220 * this.scale;
    const ox = (fw - qw) * 0.5;
    const oy = (fh - qh) * 0.5;
    const v = this.verts;
    v[0] = ox;      v[1] = oy;      v[2] = 0;  v[3] = 0;
    v[4] = ox + qw; v[5] = oy;      v[6] = qw; v[7] = 0;
    v[8] = ox + qw; v[9] = oy + qh; v[10] = qw; v[11] = qh;
    v[12] = ox;     v[13] = oy;     v[14] = 0;  v[15] = 0;
    v[16] = ox + qw; v[17] = oy + qh; v[18] = qw; v[19] = qh;
    v[20] = ox;     v[21] = oy + qh; v[22] = 0;  v[23] = qh;

    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.bufferData(gl.ARRAY_BUFFER, v, gl.STREAM_DRAW);

    const m = this.mvp;
    m[0] = 2 / fw; m[1] = 0;       m[2] = 0;  m[3] = 0;
    m[4] = 0;      m[5] = -2 / fh; m[6] = 0;  m[7] = 0;
    m[8] = 0;      m[9] = 0;       m[10] = -1; m[11] = 0;
    m[12] = -1;    m[13] = 1;      m[14] = 0;  m[15] = 1;

    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(this.locs.mvp, false, m);
    gl.uniform4fv(this.locs.u, uFloats);
    gl.uniform4fv(this.locs.bounds, bounds);
    gl.uniform1i(this.locs.tex, 0);
    gl.uniform1f(this.locs.alpha, 1.0);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
  }

  private loop = (): void => {
    this.rafId = requestAnimationFrame(this.loop);
    const now = performance.now();
    const dtSec = Math.min(0.05, Math.max(0.001, (now - this.lastFrameMs) / 1000));
    this.lastFrameMs = now;

    if (!this.visible || this.paused || document.hidden) return;

    if (this.autoSpin && !this.dragging) {
      this.yaw += 0.008;
    } else if (!this.dragging) {
      let diff = this.targetYaw - this.yaw;
      while (diff > Math.PI) diff -= Math.PI * 2;
      while (diff < -Math.PI) diff += Math.PI * 2;
      this.yaw += diff * 0.14;
    }

    this.renderSingleFrame(dtSec);
  };

  public destroy(): void {
    cancelAnimationFrame(this.rafId);
  }
}
