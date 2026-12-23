// The same scene on Three.js, written for speed: WebGPU, one draw per shape, instances packed in 11
// floats, culling and detail levels by hand, one shadow pass with low-poly casters, and materials that
// compute only what the scene needs. The lighting is the one of wiel3d (src/shaders) in TSL, so that both
// pay for the same picture.
import * as THREE from 'three/webgpu';
import {
  Fn, If, Loop, abs, attribute, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dFdx, dFdy, distance, dot, exp, float, floor, fract, int, inverseSqrt,
  length, log2, max, min, mix, normalize, positionGeometry, normalGeometry, pow, reflect, renderGroup, round, screenUV, select, sin, smoothstep, sqrt, sRGBTransferOETF, step, texture, uniform,
  uniformArray, varying, vec2, vec3, vec4, positionLocal,
} from 'three/tsl';
import { LOOK, MAX, ORBS, ORB_COLORS, BOX, HALF, boxMesh, cubeMesh, ballMesh, seaMesh, seabedMesh, toLinear, asIs } from './scene.js';

const SHADOW = 1024, REACH = 42, WOOD = 0, PAINT = 1, SAND = 2, ROCK = 3, RIPPLE = 4;
const LAYERS = ['wood', 'paint', 'terrain', 'rock', 'ripple'];

// Values that change once per frame share one buffer.
const frame = (v) => uniform(v).setGroup(renderGroup);
const fixed = (hex, k = 1) => vec3(...toLinear(hex).map((v) => v * k));

export async function open(canvas, pixels) {
  const renderer = new THREE.WebGPURenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  // The materials write the final color, so Three.js does not need its own output pass.
  renderer.outputColorSpace = THREE.LinearSRGBColorSpace;
  renderer.toneMapping = THREE.NoToneMapping;
  renderer.autoClear = true;
  renderer.setPixelRatio(1);
  await renderer.init();
  if (!renderer.backend.isWebGPUBackend) throw new Error('Three.js no pudo abrir WebGPU');

  const time = frame(0), eye = frame(new THREE.Vector3()), lightMatrix = frame(new THREE.Matrix4());
  const sunDir = new THREE.Vector3(...LOOK.sun.direction).normalize();
  const sun = vec3(sunDir.x, sunDir.y, sunDir.z), sunColor = fixed(LOOK.sun.color, LOOK.sun.intensity);
  const sky = fixed(LOOK.sun.sky), ground = fixed(LOOK.sun.ground), fog = fixed(LOOK.fog.color), ambient = float(LOOK.sun.ambient);
  const lamps = uniformArray(ORB_COLORS.map(() => new THREE.Vector4(0, 0, 0, LOOK.light.radius))).setGroup(renderGroup);
  const lampColors = uniformArray(ORB_COLORS.map((c) => new THREE.Vector3(...toLinear(c))));

  // ---------------------------------------------------------------- textures: the ones of wiel3d
  const array = (offset) => {
    const bytes = 512 * 512 * 4, data = new Uint8Array(bytes * LAYERS.length);
    LAYERS.forEach((name, i) => data.set(pixels(name).subarray(offset * bytes, (offset + 1) * bytes), i * bytes));
    const t = new THREE.DataArrayTexture(data, 512, 512, LAYERS.length);
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true; t.needsUpdate = true;
    return t;
  };
  const albedoMap = array(0), reliefMap = array(1);
  const albedo = (uv, layer, lod) => texture(albedoMap, uv).depth(int(layer)).level(lod);
  const relief = (uv, layer) => texture(reliefMap, uv).depth(int(layer));

  // ---------------------------------------------------------------- shadows
  const shadowTarget = new THREE.RenderTarget(SHADOW, SHADOW, { format: THREE.RedFormat, type: THREE.UnsignedByteType, generateMipmaps: false });
  const shadowMap = shadowTarget.depthTexture = new THREE.DepthTexture(SHADOW, SHADOW, THREE.UnsignedShortType);
  shadowMap.compareFunction = THREE.LessEqualCompare;
  shadowMap.magFilter = shadowMap.minFilter = THREE.LinearFilter;
  const shadowCamera = new THREE.OrthographicCamera(-REACH, REACH, REACH, -REACH, 1, 140);
  shadowCamera.coordinateSystem = THREE.WebGPUCoordinateSystem;
  shadowCamera.updateProjectionMatrix();

  // ---------------------------------------------------------------- shared shading
  const fogAt = (d) => { const t = clamp(d.sub(LOOK.fog.start).div(LOOK.fog.end - LOOK.fog.start), 0, 1); return t.mul(t).mul(float(3).sub(t.mul(2))); };
  const zenith = sky.mul(vec3(0.36, 0.55, 0.92));
  const skyEnv = (d) => mix(ground.mul(0.6), mix(fog, zenith, sqrt(clamp(d.y, 0, 1))), smoothstep(-0.12, 0.10, d.y));
  const aces = (x) => clamp(x.mul(x.mul(2.51).add(0.03)).div(x.mul(x.mul(2.43).add(0.59)).add(0.14)), 0, 1);
  const finish = (c) => vec4(aces(c), 1);

  const WX = vec4(0.2271, 0.3674, 0.2886, -0.3980), WZ = vec4(0.0827, -0.1713, 0.6190, 1.0934);
  const waves = Fn(([p]) => {
    const phase = WX.mul(p.x).add(WZ.mul(p.y)).sub(vec4(1.539, 1.993, 2.587, 3.377).mul(time)).toVar();
    const share = vec4(0.42, 0.24, 0.13, 0.06).mul(float(LOOK.waves).mul(float(1).sub(smoothstep(120, 360, distance(p, eye.xz))))).toVar();
    const c = cos(phase).mul(share).toVar();
    return vec3(dot(sin(phase), share), dot(c, WX), dot(c, WZ));
  });

  // Shadow map position of a world position, computed per vertex: the light has no perspective.
  const shadowCoord = (world) => { const l = lightMatrix.mul(vec4(world, 1)).xyz; return vec3(l.x.mul(0.5).add(0.5), l.y.mul(-0.5).add(0.5), l.z); };
  // 3x3 PCF in 4 bilinear comparisons.
  const pcf = Fn(([coord, facing]) => {
    const ref = coord.z.sub(max(float(0.0014).mul(float(1).sub(facing)), 0.0003)).toVar();
    const texels = coord.xy.mul(SHADOW).toVar(), nearest = floor(texels.add(0.5)).toVar();
    const f = texels.add(0.5).sub(nearest).toVar(), base = nearest.sub(0.5).div(SHADOW).toVar();
    const w0 = float(3).sub(f.mul(2)).toVar(), w1 = f.mul(2).add(1).toVar(), r = vec2(1).div(w0.mul(w1)).toVar();
    const p0 = base.add(vec2(2).sub(f).mul(w1).mul(r).sub(1).div(SHADOW)).toVar(), p1 = base.add(f.mul(w0).mul(r).add(1).div(SHADOW)).toVar();
    const tap = (u, v) => texture(shadowMap, vec2(u, v)).compare(ref);
    const sum = w0.x.mul(w0.y).mul(tap(p0.x, p0.y)).add(w1.x.mul(w0.y).mul(tap(p1.x, p0.y))).add(w0.x.mul(w1.y).mul(tap(p0.x, p1.y))).add(w1.x.mul(w1.y).mul(tap(p1.x, p1.y)));
    const inside = coord.x.greaterThanEqual(0).and(coord.x.lessThanEqual(1)).and(coord.y.greaterThanEqual(0)).and(coord.y.lessThanEqual(1)).and(coord.z.lessThanEqual(1));
    return select(inside, sum.div(16), float(1));
  });
  const waterShadow = (s, coord) => { const e = abs(coord.xy.sub(0.5)).mul(2); return mix(s, 1, smoothstep(0.70, 0.98, max(e.x, e.y))); };

  const lampLight = Fn(([p, n]) => {
    const acc = vec3(0).toVar();
    Loop(ORBS, ({ i }) => {
      const lamp = lamps.element(i), to = lamp.xyz.sub(p).toVar(), d2 = dot(to, to).toVar(), r2 = lamp.w.mul(lamp.w).toVar();
      If(d2.lessThan(r2), () => {
        const win = float(1).sub(d2.div(r2)).toVar();
        const wrap = clamp(dot(n, to.mul(inverseSqrt(max(d2, 1e-8)))).add(0.25).div(1.25), 0, 1);
        acc.addAssign(lampColors.element(i).mul(win.mul(win).div(d2.mul(10).div(r2).add(1)).mul(wrap).mul(LOOK.light.intensity)));
      });
    });
    return acc;
  });
  // On the water: rgb of the mirror image goes to `mirror`, and what the lights spill is returned.
  // One dot product rules out most lights, since each one shines on few pixels.
  const waterLamps = (p, n, r, spill, mirror) => Loop(ORBS, ({ i }) => {
    const lamp = lamps.element(i), to = lamp.xyz.sub(p).toVar(), d2 = dot(to, to).toVar(), along = dot(r, to).toVar(), along2 = along.mul(along).toVar();
    If(along.greaterThan(0).and(along2.greaterThan(d2.mul(0.93))), () => {
      mirror.addAssign(lampColors.element(i).mul(pow(along2.div(d2), 90).mul(LOOK.light.intensity).div(d2.mul(0.004).add(1))));
    });
    const q = d2.div(lamp.w.mul(lamp.w)).toVar();
    If(q.lessThan(1), () => {
      const win = float(1).sub(q).toVar(), wrap = clamp(dot(n, to).mul(inverseSqrt(max(d2, 1e-8))).add(0.25).div(1.25), 0, 1);
      spill.addAssign(lampColors.element(i).mul(win.mul(win).div(q.mul(10).add(1)).mul(wrap).mul(LOOK.light.intensity)));
    });
  });

  // ---------------------------------------------------------------- water
  const scatter = vec3(0.010, 0.115, 0.170);
  const waterLight = (s) => sunColor.mul(sun.y.mul(s)).add(sky.mul(ambient));
  const swell = Fn(([p]) => {
    const a = cos(dot(p, vec2(0.115, 0.062)).add(time.mul(0.75))).toVar();
    const b = cos(dot(p, vec2(-0.071, 0.153)).add(time.mul(0.95)).add(a.mul(0.6)));
    return vec2(0.88, 0.47).mul(a.mul(0.035)).add(vec2(-0.42, 0.91).mul(b.mul(0.035)));
  });
  const refraction = Fn(([p]) => {
    const out = vec2(0).toVar();
    If(p.y.lessThan(0), () => {
      const to = eye.sub(p), s = p.xz.add(to.xz.mul(p.y.negate().div(max(to.y, 0.1)))).toVar();
      const w = vec2(sin(s.y.mul(1.9).add(time.mul(1.7))).add(sin(s.x.mul(0.9).sub(time.mul(1.1)))), sin(s.x.mul(1.7).sub(time.mul(1.5))).add(sin(s.y.mul(0.8).add(time.mul(1.2)))));
      out.assign(swell(s).mul(2).add(w.mul(0.045)).mul(min(p.y.negate(), 6)));
    });
    return out;
  });
  const caustics = Fn(([p]) => {
    const q = p.mul(0.62).toVar(), t = time;
    const a = sin(q.x.mul(1.9).add(sin(q.y.mul(1.3).add(t.mul(0.8))).mul(1.5))).add(sin(q.y.mul(2.1).add(sin(q.x.mul(1.1).sub(t.mul(0.7))).mul(1.5))));
    const b = sin(q.x.mul(1.3).sub(q.y.mul(1.6)).add(sin(q.x.mul(1.7).add(t.mul(0.9))).mul(1.3))).add(sin(q.x.mul(1.8).add(q.y.mul(1.1)).sub(t.mul(0.6))));
    const k = clamp(float(1).sub(min(abs(a), abs(b)).mul(0.75)), 0, 1).toVar(), k2 = k.mul(k).toVar();
    return k2.mul(k2);
  });
  const submerge = Fn(([lit, p, shadow]) => {
    const col = lit.toVar();
    If(p.y.lessThan(LOOK.waves), () => {
      const depth = waves(p.xz).x.sub(p.y).toVar();
      If(depth.greaterThan(0), () => {
        const vy = normalize(eye.sub(p)).y;
        const path = depth.mul(inverseSqrt(float(1).sub(float(0.565).mul(float(1).sub(vy.mul(vy))))).add(1));
        const clear = exp(path.negate().mul(vec3(0.290, 0.066, 0.050))).toVar();
        const web = caustics(p.xz).mul(float(1).sub(exp(depth.mul(-1.6)))).mul(exp(depth.mul(-0.16))).mul(shadow);
        col.assign(lit.mul(clear).mul(web.mul(1.25 * sunDir.y).add(0.86)));
        col.addAssign(scatter.mul(waterLight(shadow.mul(0.65).add(0.35))).mul(vec3(1).sub(clear)));
        const run = float(0.34).add(sin(time.mul(0.9).add(p.x.mul(0.21)).add(p.z.mul(0.17))).mul(0.16)).add(sin(p.x.mul(1.3).add(p.z.mul(1.7)).add(time.mul(1.3))).mul(0.10)).toVar();
        If(depth.lessThan(run), () => {
          const near = clamp(log2(length(eye.sub(p)).mul(0.03)), -2, 5).add(2).toVar();
          const a = relief(p.xz.mul(0.13).add(time.mul(0.012)), RIPPLE).level(near).a, b = relief(p.zx.mul(0.31).sub(time.mul(0.017)), RIPPLE).level(near).a;
          const foam = smoothstep(0, 0.35, a.add(b).mul(0.5).sub(0.35).sub(depth.mul(0.45).div(run)));
          col.assign(mix(col, waterLight(shadow).mul(0.85), foam.mul(0.80)));
        });
      });
    });
    return col;
  });

  // ---------------------------------------------------------------- materials
  const place = () => {
    const at = attribute('at', 'vec3'), q = attribute('turn', 'vec4');
    const rotate = (v) => { const t = cross(q.xyz, v).mul(2).toVar(); return v.add(t.mul(q.w)).add(cross(q.xyz, t)); };
    return { world: rotate(positionGeometry).add(at), normal: rotate(normalGeometry) };
  };
  const clip = (world) => cameraProjectionMatrix.mul(cameraViewMatrix.mul(vec4(world, 1)));
  const blank = (options = {}) => { const m = new THREE.NodeMaterial(); Object.assign(m, { lights: false, fog: false, toneMapped: false }, options); return m; };

  /** Boxes and balls. `tile` in repeats per meter; `f0` and `metal` as in the table of the engine. */
  const solid = (layer, tile, metal, f0) => {
    const m = blank(), { world, normal } = place();
    const vWorld = varying(world), vNormal = varying(normal), vObj = varying(positionGeometry), vObjN = varying(normalGeometry), vTint = varying(attribute('tint', 'vec3'));
    const vFog = varying(fogAt(distance(eye, world))), vShadow = varying(shadowCoord(world));
    m.vertexNode = clip(world);
    m.fragmentNode = Fn(() => {
      const p = vWorld, n = normalize(vNormal).toVar(), v = normalize(eye.sub(p)).toVar(), nl = max(dot(n, sun), 0).toVar();
      const dx = dFdx(vObj).mul(tile).toVar(), dy = dFdy(vObj).mul(tile).toVar(), a = abs(vObjN).toVar(), q = vObj.mul(tile).toVar();
      const top = a.y.greaterThanEqual(a.x).and(a.y.greaterThanEqual(a.z)), side = a.x.greaterThanEqual(a.z);
      const pick = (w) => select(top, w.xz, select(side, w.zy, w.xy));
      const ux = pick(dx).toVar(), uy = pick(dy).toVar();
      const lod = round(clamp(log2(max(dot(ux, ux).mul(dot(uy, uy)), 1e-24)).mul(0.25).add(9), 0, 9));
      const ar = albedo(pick(q).add(refraction(p).mul(tile)), layer, lod).toVar(), base = vTint.mul(ar.rgb).mul(2).toVar();
      const shadow = pcf(vShadow, nl).mul(step(0.001, nl)).toVar(), direct = sunColor.mul(nl.mul(shadow)).toVar();
      const gloss = float(1).sub(ar.a).mul(float(1).sub(ar.a)).toVar(), lampsHere = lampLight(p, n).toVar();
      const amb = mix(ground, sky, n.y.mul(0.5).add(0.5)).mul(ambient);
      const f = float(1).sub(max(dot(n, v), 0)).toVar(), f2 = f.mul(f).toVar(), fres = f2.mul(f2).toVar();
      const spec = float(0).toVar(), sheen = vec3(0).toVar();
      If(gloss.greaterThan(0.05), () => {
        const k = smoothstep(0.05, 0.16, gloss).toVar();
        spec.assign(pow(max(dot(n, normalize(sun.add(v))), 0), gloss.mul(110).add(8)).mul(gloss.mul(2.2).add(0.15)).mul(k));
        sheen.assign(skyEnv(reflect(v.negate(), n)).mul(gloss.mul(fres.add(0.25)).mul(ambient).mul(k)));
      });
      const rim = mix(sky, sunColor, 0.45).mul(fres.mul(nl.mul(0.65).add(0.35)).mul(0.14));
      const lit = base.mul(amb.add(direct).add(lampsHere)).add(mix(vec3(f0 * 6), base.mul(3).add(0.10), metal).mul(direct.add(lampsHere.mul(0.5))).mul(spec)).add(sheen).add(rim.mul(base.add(0.25)));
      return finish(mix(submerge(lit, p, max(shadow, step(nl, 0.001))), fog, vFog));
    })();
    return m;
  };

  const caster = blank({ side: THREE.BackSide, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 2, colorWrite: false });
  caster.vertexNode = clip(place().world);
  caster.fragmentNode = vec4(1);

  const glowing = blank();
  { const { world } = place(); glowing.vertexNode = clip(world); glowing.fragmentNode = finish(mix(varying(attribute('tint', 'vec3')).mul(1.7), fog, varying(fogAt(distance(eye, world))).mul(0.35))); }

  const bed = blank();
  {
    const vWorld = varying(positionGeometry), vShadow = varying(shadowCoord(positionGeometry));
    bed.vertexNode = clip(positionGeometry);
    bed.fragmentNode = Fn(() => {
      const p = vWorld, shadow = waterShadow(pcf(vShadow, 1), vShadow).toVar(), dist = length(eye.sub(p)).toVar(), col = scatter.mul(waterLight(1)).toVar();
      If(dist.lessThan(320), () => {
        const q = p.xz.add(refraction(p)).toVar(), lod = clamp(log2(dist.mul(0.045)), 0, 9).toVar();
        const grain = albedo(q.mul(0.09), SAND, lod).g.mul(2), patches = albedo(q.mul(0.011), ROCK, max(lod.sub(3), 4.5)).g.mul(2);
        const sand = mix(vec3(0.10, 0.13, 0.09), vec3(0.58, 0.52, 0.38), smoothstep(0.55, 1.05, patches)).mul(grain);
        col.assign(mix(submerge(sand.mul(waterLight(shadow)), p, shadow), col, smoothstep(180, 320, dist)));
      });
      return finish(mix(col, fog, fogAt(dist)));
    })();
  }

  const PREMULTIPLIED = { transparent: true, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor };
  const water = blank(PREMULTIPLIED);
  {
    const world = vec3(positionGeometry.x, waves(positionGeometry.xz).x, positionGeometry.z).toVar();
    const vWorld = varying(world), vShadow = varying(shadowCoord(world));
    water.vertexNode = clip(world);
    water.fragmentNode = Fn(() => {
      const p = vWorld, shadow = waterShadow(pcf(vShadow, 1), vShadow).toVar(), to = eye.sub(p).toVar(), dist = length(to).toVar(), v = to.div(max(dist, 1e-4)).toVar();
      const q2 = vec2(p.x.mul(0.80).sub(p.z.mul(0.60)), p.x.mul(0.60).add(p.z.mul(0.80))), q3 = vec2(p.x.mul(0.34).add(p.z.mul(0.94)), p.z.mul(0.34).sub(p.x.mul(0.94)));
      const r1 = relief(p.xz.mul(0.017).add(vec2(0.0070, 0.0045).mul(time)), RIPPLE).toVar();
      const r2 = relief(q2.mul(0.061).add(vec2(-0.014, 0.017).mul(time)), RIPPLE).toVar();
      const r3 = relief(q3.mul(0.213).add(vec2(0.050, 0.022).mul(time)), RIPPLE).toVar();
      const s2 = r2.xy.sub(0.5).mul(2).toVar(), s3 = r3.xy.sub(0.5).mul(2).toVar();
      const slope = r1.xy.sub(0.5).mul(0.62)
        .add(vec2(s2.x.mul(0.80).add(s2.y.mul(0.60)), s2.y.mul(0.80).sub(s2.x.mul(0.60))).mul(0.20))
        .add(vec2(s3.x.mul(0.34).sub(s3.y.mul(0.94)), s3.x.mul(0.94).add(s3.y.mul(0.34))).mul(0.12));
      const bend = slope.sub(swell(p.xz)).sub(waves(p.xz).yz).toVar(), n = normalize(vec3(bend.x, 1, bend.y)).toVar();
      const mirrored = reflect(v.negate(), n).toVar(), r = vec3(mirrored.x, abs(mirrored.y), mirrored.z).toVar();
      const f = float(1).sub(clamp(dot(n, v), 0.16, 1)).toVar(), f2 = f.mul(f).toVar(), fres = float(0.022).add(f2.mul(f2).mul(f).mul(0.72)).toVar();
      const light = waterLight(shadow).toVar(), a = fres.toVar();
      const crest = max(r1.a.mul(0.65).add(r2.a.mul(0.35)).sub(0.55), 0);
      const col = skyEnv(r).mul(fres).add(vec3(0.004, 0.060, 0.055).mul(light).mul(crest)).toVar();
      a.addAssign(float(1).sub(a).mul(float(1).sub(shadow)).mul(0.30));
      const s = max(dot(r, sun), 0).toVar(), far = clamp(dist.div(420), 0, 1).toVar();
      const glint = pow(s, mix(900, 160, far)).mul(mix(3.2, 0.9, far)).add(pow(s, 48).mul(0.07)).mul(shadow).toVar();
      col.addAssign(sunColor.mul(glint));
      a.assign(max(a, clamp(glint, 0, 1)));
      const cap = smoothstep(0.80, 0.92, r1.a.mul(0.60).add(r2.a.mul(0.40))).mul(smoothstep(0.50, 0.85, r3.a)).mul(0.60).toVar();
      col.assign(mix(col, light.mul(0.90), cap));
      a.assign(mix(a, 1, cap));
      const spill = vec3(0).toVar(), streak = vec3(0).toVar();
      waterLamps(p, n, r, spill, streak);
      col.addAssign(spill.mul(0.05).add(streak));
      a.assign(max(a, clamp(streak.x.add(streak.y).add(streak.z), 0, 1)));
      const haze = fogAt(dist).toVar(), alpha = mix(a, 1, haze).toVar();
      return vec4(aces(mix(col, fog, haze).div(max(alpha, 1e-3))).mul(alpha), alpha);
    })();
  }

  const dome = blank({ depthWrite: false, depthFunc: THREE.LessEqualDepth });
  {
    const inverse = frame(new THREE.Matrix4());
    dome.inverse = inverse;
    const farPoint = varying(inverse.mul(vec4(positionGeometry.xy, 1, 1)));
    const hash = (p) => { const q = fract(vec3(p.x, p.y, p.x).mul(0.1031)).toVar(); q.addAssign(dot(q, q.yzx.add(33.33))); return fract(q.x.add(q.y).mul(q.z)); };
    const noise = Fn(([p]) => {
      const i = floor(p).toVar(), f = fract(p).toVar(), u = f.mul(f).mul(vec2(3).sub(f.mul(2))).toVar();
      return mix(mix(hash(i), hash(i.add(vec2(1, 0))), u.x), mix(hash(i.add(vec2(0, 1))), hash(i.add(vec2(1, 1))), u.x), u.y);
    });
    dome.vertexNode = vec4(positionGeometry.xy, 1, 1);
    dome.fragmentNode = Fn(() => {
      const d = normalize(farPoint.xyz.div(farPoint.w).sub(eye)).toVar(), col = mix(fog, zenith, smoothstep(0, 0.62, clamp(d.y, 0, 1))).toVar();
      If(d.y.greaterThan(0), () => {
        const s = max(dot(d, sun), 0).toVar();
        col.addAssign(sunColor.mul(pow(s, 10).mul(0.16).add(pow(s, 900).mul(5))));
        const drift = time.mul(0.006), p = d.xz.div(d.y.add(0.16)).mul(1.15).add(vec2(drift, drift.mul(0.4))).mul(1.35).toVar();
        const cover = smoothstep(0.46, 0.74, noise(p).mul(0.60).add(noise(vec2(p.x.mul(2.4).sub(p.y.mul(1.8)), p.x.mul(1.8).add(p.y.mul(2.4))).add(vec2(3.1, 7.7))).mul(0.36))).toVar();
        const cloud = mix(sky.mul(0.55), sunColor.mul(0.95).add(sky.mul(0.15)), float(1.05).sub(cover.mul(0.35)));
        col.assign(mix(col, cloud, cover.mul(smoothstep(0.015, 0.22, d.y)).mul(0.85)));
      });
      return finish(col);
    })();
  }

  const halo = blank({ ...PREMULTIPLIED, blendDst: THREE.OneFactor });
  {
    const m = cameraViewMatrix, right = vec3(m.element(0).x, m.element(1).x, m.element(2).x), up = vec3(m.element(0).y, m.element(1).y, m.element(2).y);
    const uv = varying(positionGeometry.xy), world = attribute('at', 'vec3').add(right.mul(positionGeometry.x).add(up.mul(positionGeometry.y)).mul(LOOK.halo.size));
    const vTint = varying(attribute('tint', 'vec3')), vDist = varying(distance(world, eye));
    halo.vertexNode = clip(world);
    halo.fragmentNode = Fn(() => {
      const k = max(float(1).sub(dot(uv, uv)), 0).toVar();
      return vec4(aces(vTint.mul(k.mul(k).mul(LOOK.halo.strength)).mul(float(1).sub(fogAt(vDist).mul(0.7)))), 0);
    })();
  }

  // ---------------------------------------------------------------- objects
  const geometry = ({ positions, normals, indices }) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(Float32Array.from(positions), 3));
    if (normals) g.setAttribute('normal', new THREE.BufferAttribute(Float32Array.from(normals), 3));
    if (indices) g.setIndex(new THREE.BufferAttribute(positions.length / 3 > 65535 ? Uint32Array.from(indices) : Uint16Array.from(indices), 1));
    return g;
  };
  const still = (scene, g, material, order) => {
    const mesh = new THREE.Mesh(g, material);
    mesh.frustumCulled = false; mesh.matrixAutoUpdate = false; mesh.renderOrder = order;
    scene.add(mesh);
    return mesh;
  };
  const STRIDE = 11;
  /** Many copies in one draw: position, rotation, color. */
  const crowd = (scene, shape, material, order, max) => {
    const base = geometry(shape), g = new THREE.InstancedBufferGeometry();
    g.setIndex(base.index);
    for (const name in base.attributes) g.setAttribute(name, base.attributes[name]);
    const buffer = new THREE.InstancedInterleavedBuffer(new Float32Array(max * STRIDE), STRIDE);
    buffer.setUsage(THREE.DynamicDrawUsage);
    g.setAttribute('at', new THREE.InterleavedBufferAttribute(buffer, 3, 0));
    g.setAttribute('turn', new THREE.InterleavedBufferAttribute(buffer, 4, 3));
    g.setAttribute('tint', new THREE.InterleavedBufferAttribute(buffer, 3, 7));
    const mesh = still(scene, g, material, order);
    return {
      data: buffer.array, n: 0,
      flush() {
        g.instanceCount = this.n; mesh.visible = this.n > 0;
        buffer.clearUpdateRanges(); buffer.addUpdateRange(0, this.n * STRIDE); buffer.needsUpdate = this.n > 0;
      },
    };
  };
  const scene = new THREE.Scene(), shadowScene = new THREE.Scene();
  scene.matrixWorldAutoUpdate = shadowScene.matrixWorldAutoUpdate = false;
  const wood = solid(WOOD, 0.85, 0, 0.04), paint = solid(PAINT, 0.55, 0.10, 0.05);
  // Levels of detail made by hand. Each one starts where it is off by less than a pixel and a half, the
  // tolerance of wiel3d; the casters may be off by 8 cm, about a texel of the shadow map, as they are there.
  const levels = [ballMesh(HALF, 24, 16), ballMesh(HALF, 14, 9), ballMesh(HALF, 9, 6), ballMesh(HALF, 6, 4)];
  const offBy = [0, ...[14, 9, 6].map((around) => HALF * (1 - Math.cos(Math.PI / around)))], CUBE = 0.07 * (Math.sqrt(3) - 1);
  const boxes = [boxMesh(), cubeMesh()].map((l) => crowd(scene, l, wood, 0, MAX)), balls = levels.map((l) => crowd(scene, l, paint, 0, MAX));
  const boxShadows = crowd(shadowScene, cubeMesh(), caster, 0, MAX), ballShadows = crowd(shadowScene, levels[2], caster, 0, MAX);
  const orbs = crowd(scene, ballMesh(0.45, 24, 16), glowing, 0, ORBS);
  const bedMesh = still(scene, geometry(seabedMesh()), bed, 1);
  still(scene, geometry({ positions: [-1, -1, 0, 3, -1, 0, -1, 3, 0] }), dome, 2);
  const seaSurface = still(scene, geometry(seaMesh()), water, 3);
  const halos = crowd(scene, { positions: [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], indices: [0, 1, 2, 0, 2, 3] }, halo, 4, ORBS);
  // The engine takes the colors of sprites as they come, without converting them.
  ORB_COLORS.forEach((c, i) => { orbs.data.set([0, 0, 0, 0, 0, 0, 1, ...toLinear(c)], i * STRIDE); halos.data.set([0, 0, 0, 0, 0, 0, 1, ...asIs(c)], i * STRIDE); });
  orbs.n = halos.n = ORBS;

  // Blending has to happen in linear light, as in wiel3d, and the canvas of Three.js cannot: the scene goes
  // to an sRGB texture that is then copied. It is cheaper than the half-float pass that Three.js adds by itself.
  const target = new THREE.RenderTarget(1, 1, { type: THREE.UnsignedByteType, colorSpace: THREE.SRGBColorSpace, generateMipmaps: false });
  const copy = blank({ depthTest: false, depthWrite: false });
  copy.vertexNode = vec4(positionGeometry.xy, 0, 1);
  copy.fragmentNode = vec4(sRGBTransferOETF(texture(target.texture, screenUV).rgb), 1);
  const copyScene = new THREE.Scene();
  still(copyScene, geometry({ positions: [-1, -1, 0, 3, -1, 0, -1, 3, 0] }), copy, 0);

  const camera = new THREE.PerspectiveCamera(LOOK.fov, 1, LOOK.near, LOOK.far);
  camera.coordinateSystem = THREE.WebGPUCoordinateSystem;
  const frustum = new THREE.Frustum(), viewProjection = new THREE.Matrix4(), anchor = new THREE.Vector3(), planes = new Float32Array(24);
  const order = new Uint32Array(MAX), steps = new Uint8Array(MAX), starts = new Uint32Array(257), look = new THREE.Vector3();
  const last = { draws: 0, triangles: 0 };
  const resize = () => {
    const w = Math.max(1, canvas.clientWidth), h = Math.max(1, canvas.clientHeight);
    renderer.setSize(w, h, false); target.setSize(w, h);
    camera.aspect = w / h; camera.updateProjectionMatrix();
  };
  resize();

  return {
    renderer, sea: seaSurface, bed: bedMesh, order,
    resize,
    draw(world, view) {
      const { pos, rot, color, kind, count } = world;
      camera.position.set(...view.eye); camera.lookAt(...view.target); camera.updateMatrixWorld(true);
      viewProjection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      frustum.setFromProjectionMatrix(viewProjection, THREE.WebGPUCoordinateSystem);
      frustum.planes.forEach((p, i) => planes.set([p.normal.x, p.normal.y, p.normal.z, p.constant], i * 4));
      dome.inverse.value.copy(viewProjection).invert();
      time.value = world.time; eye.value.copy(camera.position);

      // The shadow box follows the target in steps of a texel, so edges do not crawl.
      anchor.set(Math.round(view.target[0] / 4) * 4, 1, Math.round(view.target[2] / 4) * 4);
      shadowCamera.position.copy(anchor).addScaledVector(sunDir, 65); shadowCamera.lookAt(anchor); shadowCamera.updateMatrixWorld(true);
      lightMatrix.value.multiplyMatrices(shadowCamera.projectionMatrix, shadowCamera.matrixWorldInverse);

      boxShadows.n = ballShadows.n = 0;
      for (const b of [...boxes, ...balls]) b.n = 0;
      const pixels = canvas.clientHeight / 2 / Math.tan((LOOK.fov * Math.PI) / 360) / 1.5;
      const from = (error) => (error * pixels + HALF) ** 2;
      const [, near, middle, far] = offBy.map(from), plain = from(CUBE);
      const put = (to, p, q) => {
        const d = to.data, o = to.n++ * STRIDE;
        d[o] = pos[p]; d[o + 1] = pos[p + 1]; d[o + 2] = pos[p + 2];
        d[o + 3] = rot[q]; d[o + 4] = rot[q + 1]; d[o + 5] = rot[q + 2]; d[o + 6] = rot[q + 3];
        d[o + 7] = color[p]; d[o + 8] = color[p + 1]; d[o + 9] = color[p + 2];
      };
      const [ex, ey, ez] = view.eye;
      // From near to far, in coarse steps: the GPU then skips the lighting of what ends up hidden.
      camera.getWorldDirection(look); starts.fill(0);
      for (let i = 0; i < count; i++) {
        const p = i * 3, d = (pos[p] - ex) * look.x + (pos[p + 1] - ey) * look.y + (pos[p + 2] - ez) * look.z;
        const s = steps[i] = Math.min(Math.sqrt(Math.max(d, 0)) * 12, 255) | 0;
        starts[s + 1]++;
      }
      for (let k = 0; k < 256; k++) starts[k + 1] += starts[k];
      for (let i = 0; i < count; i++) order[starts[steps[i]]++] = i;
      for (let k = 0; k < count; k++) {
        const i = order[k], p = i * 3, q = i * 4, x = pos[p], y = pos[p + 1], z = pos[p + 2], box = kind[i] === BOX, r = box ? 1.126 : HALF;
        let seen = true;
        for (let k = 0; k < 24; k += 4) if (planes[k] * x + planes[k + 1] * y + planes[k + 2] * z + planes[k + 3] < -r) { seen = false; break; }
        if (seen) {
          const d2 = (x - ex) ** 2 + (y - ey) ** 2 + (z - ez) ** 2;
          put(box ? boxes[d2 < plain ? 0 : 1] : balls[d2 < near ? 0 : d2 < middle ? 1 : d2 < far ? 2 : 3], p, q);
        }
        if (Math.abs(x - anchor.x) < REACH + r && Math.abs(z - anchor.z) < REACH + r) put(box ? boxShadows : ballShadows, p, q);
      }
      boxShadows.flush(); ballShadows.flush();
      for (const b of [...boxes, ...balls]) b.flush();
      for (let i = 0; i < ORBS; i++) for (const o of [orbs, halos]) for (let k = 0; k < 3; k++) o.data[i * STRIDE + k] = world.orbs[i * 3 + k];
      orbs.flush(); halos.flush();
      for (let i = 0; i < ORBS; i++) lamps.array[i].set(world.orbs[i * 3], world.orbs[i * 3 + 1], world.orbs[i * 3 + 2], LOOK.light.radius);

      last.draws = last.triangles = 0;
      const pass = (to, what, from) => {
        renderer.setRenderTarget(to); renderer.render(what, from);
        last.draws += renderer.info.render.drawCalls; last.triangles += renderer.info.render.triangles;
      };
      renderer.info.autoReset = false;
      renderer.info.reset(); pass(shadowTarget, shadowScene, shadowCamera);
      renderer.info.reset(); pass(target, scene, camera);
      renderer.info.reset(); pass(null, copyScene, camera);
    },
    stats: () => last,
  };
}
