// queue.onSubmittedWorkDone() throws "A valid external Instance reference no longer exists" in the
// Chromium 158 headless/SwiftShader build used here once real GPU work was submitted. A buffer-map fence is
// used instead for BOTH engines: submit a tiny copy into a MAP_READ buffer and await mapAsync, which only
// resolves after all earlier queue work is complete (queue order). Cost is identical for both engines.
if (typeof GPUAdapter !== 'undefined' && !GPUAdapter.prototype.__fencePatched) {
  const orig = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (desc) {
    const d = await orig.call(this, desc);
    window.__lastDevice = d;
    window.__fence = null;
    return d;
  };
  GPUAdapter.prototype.__fencePatched = true;
}
export async function gpuWait() {
  const d = window.__lastDevice;
  if (!window.__fence) {
    window.__fence = {
      src: d.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST }),
      dst: d.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ }),
    };
  }
  const { src, dst } = window.__fence;
  const e = d.createCommandEncoder();
  e.copyBufferToBuffer(src, 0, dst, 0, 4);
  d.queue.submit([e.finish()]);
  await dst.mapAsync(GPUMapMode.READ, 0, 4);
  dst.unmap();
}
