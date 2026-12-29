// Standalone neutral art material; independent from production scene lighting.
// Local shading coordinates have +Z normal, +X and +Y principal roughness axes.
const ART_PI: f32 = 3.141592653589793;
fn art_fresnel(cosine: f32, ior: f32) -> f32 {
  let c=clamp(cosine,0.,1.);
  let ct=sqrt(max(0.,1.-(1.-c*c)/(ior*ior)));
  let rs=(c-ior*ct)/(c+ior*ct);
  let rp=(ior*c-ct)/(ior*c+ct);
  return 0.5*(rs*rs+rp*rp);
}
fn art_lambda(v:vec3<f32>, alpha:vec2<f32>)->f32 {
  let a=v.xy*alpha;
  return 0.5*(sqrt(1.+dot(a,a)/max(v.z*v.z,1e-12))-1.);
}
fn art_aniso_ggx(v:vec3<f32>,l:vec3<f32>,alpha:vec2<f32>,ior:f32,rho:vec3<f32>)->vec3<f32>{
  if min(v.z,l.z)<=0. {return vec3<f32>(0.);}
  let h=normalize(v+l);
  let hs=vec3<f32>(h.xy/alpha,h.z);
  let d=dot(hs,hs);
  let D=1./(ART_PI*alpha.x*alpha.y*d*d);
  let G=1./(1.+art_lambda(v,alpha)+art_lambda(l,alpha));
  let F=art_fresnel(dot(v,h),ior);
  let spec=F*D*G/(4.*v.z*l.z);
  // A single interface plus conservative diffuse transmission on both paths;
  // no internal multiple-scattering reconstruction, no metal optics.
  let diffuse=(1.-art_fresnel(v.z,ior))*(1.-art_fresnel(l.z,ior))*rho/ART_PI;
  return vec3<f32>(spec)+diffuse;
}
