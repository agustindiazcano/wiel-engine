// Sea surface material for Three.js: TSL port of render/shaders/bench_sea.wgsl (same maths, same constants).
import * as THREE from 'three/webgpu';
import { Fn, vec2, vec3, vec4, float, uniform, positionWorld, cameraPosition, viewportSharedTexture, screenUV, exp, pow, max, mix, normalize, dot, reflect, clamp, attribute, abs } from 'three/tsl';

export function seaMaterial(engine, spec) {
  const S = spec.sea;
  const v3 = (a) => uniform(new THREE.Vector3(a[0], a[1], a[2]));
  const zenith = v3(S.zenith), horizon = v3(S.horizon), absorb = v3(S.absorb), scatter = v3(S.scatter);
  const lightDir = v3(S.light_dir), lightColor = v3(S.light_color), foamColor = v3(S.foam_color);
  const specPow = uniform(S.light_spec_power), orbGain = uniform(S.orb_gain);
  const orbs = [], orbCol = [];
  for (let i = 0; i < 6; i++) { orbs.push(uniform(new THREE.Vector3())); orbCol.push(uniform(new THREE.Vector3(1, 1, 1))); }
  // orb group = group 0 (sphere, emissive). Positions come from the shared sim every frame.
  engine.updateSeaUniforms = (eng) => {
    const g = eng.groups[0];
    const mats = eng.sim.group_mats(g.g);
    for (let i = 0; i < 6; i++) {
      orbs[i].value.set(mats[i * 16 + 12], mats[i * 16 + 13], mats[i * 16 + 14]);
      orbCol[i].value.set(g.colors[i * 4], g.colors[i * 4 + 1], g.colors[i * 4 + 2]);
    }
  };
  const fragment = Fn(() => {
    const data = attribute('color', 'vec3');
    const n = normalize(attribute('normal', 'vec3'));
    const wpos = positionWorld;
    const v = normalize(cameraPosition.sub(wpos));
    const nv = max(dot(n, v), 0.0);
    const depth = data.x, foam = data.y;
    // refraction: offset the lookup by the horizontal tilt of the normal, scaled by depth
    const off = vec2(n.x, n.z).mul(0.05).mul(clamp(depth.mul(0.6), 0.0, 1.0));
    const ruv = clamp(screenUV.add(vec2(off.x, off.y.negate())), 0.001, 0.999); // screenUV is y-up
    const refr = viewportSharedTexture(ruv).rgb;
    const path = depth.div(max(v.y, 0.12));
    const trans = exp(absorb.negate().mul(path));
    const ambientLight = mix(horizon, zenith, 0.5);
    const body = refr.mul(trans).add(scatter.mul(ambientLight).mul(vec3(1.0).sub(trans)));
    const fres = float(0.02).add(float(0.98).mul(pow(float(1.0).sub(nv), 5.0)));
    const rdir = reflect(v.negate(), n);
    const sky = mix(horizon, zenith, pow(clamp(abs(rdir.y), 0.0, 1.0), 0.5));
    const l = normalize(lightDir);
    const glint = pow(max(dot(rdir, l), 0.0), specPow);
    let col = mix(body, sky, fres).add(lightColor.mul(glint).mul(float(0.15).add(float(0.85).mul(fres))));
    for (let i = 0; i < 6; i++) {
      const d = wpos.sub(orbs[i]);
      const d2 = dot(d, d);
      const glow = orbCol[i].mul(orbGain.mul(0.9).div(float(1.0).add(d2.mul(2.2))));
      const rd = normalize(orbs[i].sub(wpos));
      const streak = pow(max(dot(rdir, rd), 0.0), 220.0).mul(1.4);
      col = col.add(glow.mul(float(0.35).add(float(0.65).mul(float(1.0).sub(trans.g))))).add(orbCol[i].mul(streak).mul(fres).mul(orbGain));
    }
    const foamLit = foamColor.mul(float(0.35).add(float(0.65).mul(max(dot(n, l), 0.0)).mul(0.5)).add(0.2));
    col = mix(col, foamLit.mul(float(0.6).add(float(0.4).mul(ambientLight.y))), clamp(foam, 0.0, 1.0).mul(0.85));
    return vec4(col, 1.0);
  });
  const mat = new THREE.MeshBasicNodeMaterial({ side: THREE.DoubleSide, transparent: true, depthWrite: true });
  mat.colorNode = fragment();
  return mat;
}
