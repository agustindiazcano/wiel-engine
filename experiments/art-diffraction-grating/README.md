# Finite-groove decorative optical study

This isolated scientific illustration adds no dependencies to the Rust engine and does not alter gameplay, renderer defaults or engine runtime. It models a reflective decorative plate with twelve equal coherent groove amplitudes, pitch 1320 nm and width fraction 0.31, a uniform white spectrum, finite angular source approximation (five samples). It is not a measured material, a full Maxwell solver, a general BRDF, or a calibrated photorealism claim.

For phase in cycles q, the normalized wave intensity is |sum exp(i2πjq)/N|². For integral orders the limit is exactly 1. Reducing q to its fractional distance from the nearest integer and using sinc(Nr)/sinc(r) avoids the removable singularities. A finite-width sinc² envelope supplies the rectangular groove form factor. Directional phase is d(l+v)·t/λ using radial grating normals. Wavelength integration uses the Wyman et al analytic CIE fits; negative RGB is compressed toward neutral luminance rather than clipped. The neutral control has precisely the same linear luminance before tone mapping; geometry, studio and light angles match. Cycles receives a baked outgoing light-color proxy, not a dynamic spectral BSDF. Its metal/lighting otherwise use the same standard physically based renderer.

Primary context:
- KAIST SIGGRAPH Asia 2025, *Designing and Fabricating Color BRDFs with Differentiable Wave Optics*: https://www.vclab.kaist.ac.kr/siggraphasia2025p1/index.html
- Werner et al., SIGGRAPH Asia 2017, *Scratch Iridescence*: https://rgl.epfl.ch/publications/Werner2017Scratch
- Wyman et al., JCGT 2013: https://www.jcgt.org/published/0002/02/01/

Run with Python 3, NumPy, Pillow and optional Blender 4.3.2:
    OPENBLAS_NUM_THREADS=1 python diffraction.py /tmp/diffraction
    for angle in 30 145; do
      for mode in gray spectral; do
        OPENBLAS_NUM_THREADS=1 blender -b --factory-startup -t 3 --python render_blender.py -- /tmp/diffraction "$mode" "$angle"
      done
    done

The finite-array expression is checked against explicit complex amplitudes (65,586 cases including singular orders). The direct and LUT spectral integration is compared against 401-bin independent quadrature at 8,192 held-out path differences. Timings are local CPU kernels, not engine performance or GPU results. The numerical study is separate from artistic image evaluation.

Observed: 65,586 array cases, maximum error 2.19e-14; median local CPU 22.67 ms vs 1.983 ms (11.43×). The 81- vs 401-bin RGB mean absolute deviation is 2.69e-6 and the 8,192-entry Float32 LUT (96 KiB) has mean absolute deviation 3.73e-7, maximum 0.000175 versus direct 81-bin evaluation at 8,192 held-out samples. An independent seed exposed a 0.001077 maximum error with the original 4,096-entry table, so it was doubled and the four Cycles stills rerendered. Three independent unittest cases also cover different groove counts, integral limits and nonnegative spectral output with luminance conservation. Actual four 900×720 Cycles CPU stills at 64 samples inspected: the colored diffraction lobes follow the key angle, whereas the matched neutral control remains achromatic. Initial 2-D mock-up and blown-out Cycles pilot were rejected; the final model uses a finite source average and controlled studio exposure. Fine noise remains; no photography or GPU performance claim.
