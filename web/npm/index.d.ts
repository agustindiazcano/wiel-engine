export type Color = string | number | ArrayLike<number>;
export type Vec3 = [number, number, number] | ArrayLike<number>;
export type Material =
  | 'plain' | 'terrain' | 'stone' | 'wood' | 'cloth' | 'paint' | 'concrete' | 'foliage'
  | 'skin' | 'metal' | 'bark' | 'rock' | 'camo'
  /** Lights up by itself. */
  | 'glow'
  /** Animated and see-through. */
  | 'water' | 'seabed';

export interface SceneOptions {
  /** 'fast' (default) or 'high': PBR, relief and bloom. */
  quality?: 'fast' | 'high';
  /** 'auto' (default) uses WebGPU when there is one and WebGL2 otherwise. */
  backend?: 'auto' | 'webgpu' | 'webgl';
  /** Pixels per CSS pixel. Default: the one of the screen, up to 2. */
  pixelRatio?: number;
  /** Follow the size of the canvas on the page. Default: true. */
  autoResize?: boolean;
}

export interface Look { material?: Material; color?: Color }

export interface Placement {
  position?: Vec3;
  /** Radians around X, Y and Z. */
  rotation?: Vec3;
  /** x, y, z, w */
  quaternion?: [number, number, number, number];
  scale?: number | Vec3;
  /** Multiplies the color of the model. */
  color?: Color;
}

export declare class Model {
  readonly meshes: ArrayLike<number>;
  readonly center: [number, number, number];
  readonly radius: number;
}

export declare class Batch {
  readonly model: Model;
  readonly max: number;
  /** Copies in use, up to `max`. */
  count: number;
  /**
   * Every copy as 13 numbers: position (3), quaternion xyzw (4), scale (3) and linear color (3).
   * Read it again on each use and call `update()` after writing.
   */
  readonly data: Float32Array;
  update(): this;
  set(index: number, placement: Placement): this;
  setPosition(index: number, x: number, y: number, z: number): this;
  setRotation(index: number, x: number, y: number, z: number): this;
  setQuaternion(index: number, x: number, y: number, z: number, w: number): this;
  setScale(index: number, x: number, y?: number, z?: number): this;
  setColor(index: number, color: Color): this;
  remove(): void;
}

export interface PointLight { position: Vec3; radius?: number; color?: Color; intensity?: number }

export interface Stats {
  fps: number;
  /** Time spent in `render` on the CPU. */
  cpuMs: number;
  drawCalls: number;
  drawn: number;
  culled: number;
  triangles: number;
}

export declare class Scene {
  readonly canvas: HTMLCanvasElement;
  camera: { position: Vec3; target: Vec3; /** Vertical, in degrees. */ fov: number; near: number; far: number };
  sun: { /** Towards the sun. */ direction: Vec3; color: Color; intensity: number; ambient: number; sky: Color; ground: Color };
  fog: { color: Color; start: number; end: number };
  /** The 12 most relevant ones are used in each frame. */
  lights: PointLight[];
  quality: 'fast' | 'high';
  set sea(on: boolean);
  /** Height in meters of the waves that move the sea. Use `waveAt` to make things float. */
  set waves(height: number);
  readonly stats: Stats;

  box(options?: Look & { size?: number | Vec3; bevel?: number }): Model;
  sphere(options?: Look & { radius?: number; segments?: number }): Model;
  cylinder(options?: Look & { radius?: number; top?: number; height?: number; sides?: number }): Model;
  cone(options?: Look & { radius?: number; height?: number; sides?: number }): Model;
  plane(options?: Look & { size?: number }): Model;
  terrain(options: Look & { size?: number; height: (x: number, z: number) => number; detail?: number }): Model;
  geometry(options: { positions: ArrayLike<number>; normals?: ArrayLike<number>; colors?: ArrayLike<number>; indices?: ArrayLike<number>; material?: Material }): Model;
  loadGLB(source: string | URL | ArrayBuffer | Uint8Array, options?: { material?: Material }): Promise<Model>;

  add(model: Model, options?: Placement & { count?: number; static?: boolean }): Batch;
  puff(options: { position: Vec3; size?: number; color?: Color; opacity?: number; turn?: number; heat?: number; fade?: number }): void;
  glow(options: { position: Vec3; size?: number; color?: Color; strength?: number }): void;

  start(callback?: (delta: number, time: number) => void): this;
  stop(): this;
  render(seconds?: number): void;
  dispose(): void;
}

export declare function createScene(canvas: HTMLCanvasElement | string, options?: SceneOptions): Promise<Scene>;

/** Height of a sea with waves of `height` meters at a point and time, and its slope: [y, dy/dx, dy/dz]. */
export function waveAt(x: number, z: number, time: number, height: number, out?: [number, number, number]): [number, number, number];
