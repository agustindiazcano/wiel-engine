// The scene on wiel3d, through the public API of the package.
import { createScene } from '../../target/wiel3d/index.js';
import { LOOK, MAX, ORBS, ORB_COLORS, BOX, HALF, boxMesh, ballMesh, seaMesh, seabedMesh } from './scene.js';

export async function open(canvas, quality) {
  const scene = await createScene(canvas, { backend: 'webgpu', quality, pixelRatio: 1 });
  Object.assign(scene.sun, LOOK.sun);
  Object.assign(scene.fog, LOOK.fog);
  Object.assign(scene.camera, { fov: LOOK.fov, near: LOOK.near, far: LOOK.far });
  scene.sea = true;
  scene.waves = LOOK.waves;
  const bed = scene.add(scene.geometry({ ...seabedMesh(), material: 'seabed' }), { static: true });
  const sea = scene.add(scene.geometry({ ...seaMesh(), material: 'water' }));
  const boxes = scene.add(scene.geometry({ ...boxMesh(), material: 'wood' }), { count: MAX });
  // The engine makes the simpler levels by itself.
  const balls = scene.add(scene.geometry({ ...ballMesh(HALF, 24, 16), material: 'paint' }), { count: MAX });
  const orbs = scene.add(scene.geometry({ ...ballMesh(0.45, 24, 16), material: 'glow' }), { count: ORBS });
  ORB_COLORS.forEach((color, i) => { orbs.setColor(i, color); scene.lights.push({ position: [0, 0, 0], color, ...LOOK.light }); });
  const halos = ORB_COLORS.map((color) => ({ position: null, color, ...LOOK.halo }));
  boxes.count = balls.count = 0;

  return {
    scene, sea, bed,
    resize() {},
    draw(world, camera) {
      const { pos, rot, color, kind, count } = world, a = boxes.data, b = balls.data;
      let m = 0, n = 0;
      for (let i = 0; i < count; i++) {
        const box = kind[i] === BOX, out = box ? a : b, o = (box ? m++ : n++) * 13, p = i * 3, q = i * 4;
        out[o] = pos[p]; out[o + 1] = pos[p + 1]; out[o + 2] = pos[p + 2];
        out[o + 3] = rot[q]; out[o + 4] = rot[q + 1]; out[o + 5] = rot[q + 2]; out[o + 6] = rot[q + 3];
        out[o + 10] = color[p]; out[o + 11] = color[p + 1]; out[o + 12] = color[p + 2];
      }
      boxes.count = m; balls.count = n;
      boxes.update(); balls.update();
      for (let i = 0; i < ORBS; i++) {
        const at = world.orbs.subarray(i * 3, i * 3 + 3);
        orbs.setPosition(i, at[0], at[1], at[2]);
        scene.lights[i].position = at;
        halos[i].position = at;
        scene.glow(halos[i]);
      }
      scene.camera.position = camera.eye; scene.camera.target = camera.target;
      scene.render(world.time);
    },
    stats() { const s = scene.stats; return { draws: s.drawCalls, triangles: s.triangles }; },
  };
}
