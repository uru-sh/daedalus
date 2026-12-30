// Uru's world. A scene computed with light (volume clouds, terrain, water), then dithered to a few inks on a coarse grid.
// Everything is grey + one warm channel until the very last step. Units: km for sky, metres for land.
const hash = (n) => {
  n = Math.imul(n ^ (n >>> 15), 0x2c1b3c6d)
  n = Math.imul(n ^ (n >>> 12), 0x297a2d39)
  return ((n ^ (n >>> 15)) >>> 0) / 4294967296
}
export function RNG(s) {
  let a = s | 0
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
export const clamp = (x, a = 0, b = 1) => (x < a ? a : x > b ? b : x),
  mix = (a, b, t) => a + (b - a) * t,
  ss = (a, b, x) => {
    x = clamp((x - a) / (b - a))
    return x * x * (3 - 2 * x)
  }
export const h2 = (x, y, s = 0) =>
  hash((Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 1442695041)) | 0)
export function vn(x, y, s = 0) {
  const X = Math.floor(x),
    Y = Math.floor(y)
  let u = x - X,
    v = y - Y
  u = u * u * (3 - 2 * u)
  v = v * v * (3 - 2 * v)
  return mix(mix(h2(X, Y, s), h2(X + 1, Y, s), u), mix(h2(X, Y + 1, s), h2(X + 1, Y + 1, s), u), v)
}
export function fbm(x, y, o = 4, s = 0) {
  let a = 0.5,
    r = 0,
    n = 0
  for (let i = 0; i < o; i++) {
    r += a * vn(x, y, s + i)
    n += a
    a *= 0.5
    x = x * 2.03 + 17.1
    y = y * 2.03 + 9.7
  }
  return r / n
}

// 3D noise: R = cauliflower (inverted worley, three octaves), G = soft noise
function noise3(N = 96) {
  const out = new Uint8Array(N * N * N * 2),
    W = (cells, seed) => {
      const P = new Float32Array(cells ** 3 * 3)
      for (let i = 0; i < P.length; i++) P[i] = hash(i * 7 + seed * 99991)
      return { cells, P }
    }
  const O = [W(5, 1), W(11, 2), W(23, 3)],
    wt = [0.6, 0.27, 0.13]
  const wor = (o, x, y, z) => {
    const c = o.cells,
      P = o.P
    x *= c
    y *= c
    z *= c
    const X = x | 0,
      Y = y | 0,
      Z = z | 0
    let m = 9
    for (let k = -1; k < 2; k++)
      for (let j = -1; j < 2; j++)
        for (let i = -1; i < 2; i++) {
          const q = (((Z + k + c) % c) * c + ((Y + j + c) % c)) * c + ((X + i + c) % c)
          const a = X + i + P[q * 3] - x,
            b = Y + j + P[q * 3 + 1] - y,
            d = Z + k + P[q * 3 + 2] - z,
            e = a * a + b * b + d * d
          if (e < m) m = e
        }
    return 1 - Math.min(1, Math.sqrt(m))
  }
  const V = [6, 12, 24].map((c, s) => ({
    c,
    P: Float32Array.from({ length: c ** 3 }, (_, i) => hash(i * 13 + s * 7717 + 5)),
  }))
  const val = (o, x, y, z) => {
    const c = o.c,
      P = o.P
    x *= c
    y *= c
    z *= c
    const X = x | 0,
      Y = y | 0,
      Z = z | 0,
      f = (t) => t * t * (3 - 2 * t),
      u = f(x - X),
      v = f(y - Y),
      w = f(z - Z),
      g = (i, j, k) => P[(((Z + k) % c) * c + ((Y + j) % c)) * c + ((X + i) % c)]
    return mix(
      mix(mix(g(0, 0, 0), g(1, 0, 0), u), mix(g(0, 1, 0), g(1, 1, 0), u), v),
      mix(mix(g(0, 0, 1), g(1, 0, 1), u), mix(g(0, 1, 1), g(1, 1, 1), u), v),
      w,
    )
  }
  let p = 0
  for (let z = 0; z < N; z++)
    for (let y = 0; y < N; y++)
      for (let x = 0; x < N; x++) {
        const a = x / N,
          b = y / N,
          c = z / N
        out[p++] =
          255 *
          clamp(
            wt[0] * wor(O[0], a, b, c) + wt[1] * wor(O[1], a, b, c) + wt[2] * wor(O[2], a, b, c),
          )
        out[p++] =
          255 * (0.55 * val(V[0], a, b, c) + 0.3 * val(V[1], a, b, c) + 0.15 * val(V[2], a, b, c))
      }
  return { N, data: out }
}

// cloud shapes: a coarse signed distance volume made from balls
const VOL = { x0: -36, x1: 36, y0: 0, y1: 14, z0: 12, z1: 76, nx: 224, ny: 72, nz: 160, R: 2 }
function cloudVolume(balls, base) {
  const { nx, ny, nz, x0, x1, y0, y1, z0, z1, R } = VOL,
    F = new Float32Array(nx * ny * nz).fill(R)
  const sx = (x1 - x0) / nx,
    sy = (y1 - y0) / ny,
    sz = (z1 - z0) / nz
  for (const [x, y, z, r, fl = 1] of balls) {
    const e = r + R,
      i0 = Math.max(0, ((x - e - x0) / sx) | 0),
      i1 = Math.min(nx - 1, ((x + e - x0) / sx) | 0),
      j0 = Math.max(0, ((y - e * fl - y0) / sy) | 0),
      j1 = Math.min(ny - 1, ((y + e * fl - y0) / sy) | 0),
      k0 = Math.max(0, ((z - e - z0) / sz) | 0),
      k1 = Math.min(nz - 1, ((z + e - z0) / sz) | 0)
    for (let k = k0; k <= k1; k++)
      for (let j = j0; j <= j1; j++)
        for (let i = i0; i <= i1; i++) {
          const a = x0 + (i + 0.5) * sx - x,
            b = (y0 + (j + 0.5) * sy - y) / fl,
            c = z0 + (k + 0.5) * sz - z,
            d = Math.sqrt(a * a + b * b + c * c) - r,
            q = (k * ny + j) * nx + i,
            o = F[q],
            h = clamp(0.5 + (0.5 * (o - d)) / 0.5)
          F[q] = mix(o, d, h) - 0.5 * h * (1 - h)
        }
  }
  const D = new Uint8Array(F.length)
  for (let k = 0, q = 0; k < nz; k++)
    for (let j = 0; j < ny; j++) {
      const b = (base - (y0 + (j + 0.5) * sy)) * 1.4
      for (let i = 0; i < nx; i++, q++) D[q] = 255 * clamp((Math.max(F[q], b) + R) / (2 * R))
    }
  return D
}

const VS = `#version 300 es
void main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0,1);}`
const FS = `#version 300 es
precision highp float;precision highp sampler3D;
uniform sampler3D N,V;uniform vec2 res;uniform float F,hy,cx;uniform vec3 S;uniform vec3 v0,v1;uniform float R;
uniform float skyTop,skyLow,glow,amb,sunI,disp,cirrus,hazeK,hazeL,moon,starry,dens;uniform vec3 off;out vec4 o;
float hs(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float shape(vec3 p){vec3 q=(p-v0)/(v1-v0);if(any(lessThan(q,vec3(0)))||any(greaterThan(q,vec3(1))))return R;return texture(V,q).r*2.*R-R;}
float D(vec3 p,float s,bool fine){vec3 q=p+off;vec2 a=texture(N,q*.085).rg;float b=(a.r-.48)*1.5+(a.g-.5)*.7;if(fine){b+=(texture(N,q*.29+.37).r-.5)*.5;b+=(texture(N,q*.83+.11).r-.5)*.17;}
 return clamp((-s+b*disp)*3.2,0.,1.);}
void main(){vec2 px=vec2(gl_FragCoord.x,res.y-gl_FragCoord.y);vec3 d=normalize(vec3((px.x-cx)/F,(hy-px.y)/F,1.));
 float el=max(d.y,0.),mu=dot(d,S);
 float sky=mix(skyLow,skyTop,pow(smoothstep(0.,.42,el),.75));
 float g=pow(max(mu,0.),6.)*.35+pow(max(mu,0.),40.)*.4+pow(max(mu,0.),500.)*.5;sky+=g*glow;
 // high thin cloud
 vec2 c=d.xz/max(d.y,.03)*.9;float ci=texture(N,vec3(c.x*.05+c.y*.012,c.y*.22,.3)+off*.02).g*.6+texture(N,vec3(c.x*.16+c.y*.05,c.y*.6,.7)).g*.4;
 ci=smoothstep(.5,.78,ci)*smoothstep(.04,.2,el)*cirrus;sky+=ci*(.35+g*glow*.5);
 float disc=smoothstep(.99965,.99975,mu)*(moon>.5?1.:1.);
 float T=1.,L=0.,W=0.,dist=0.;
 float t0=v0.z/d.z,t1=v1.z/d.z;float t=t0+hs(px)*.12;
 float ph=.55+1.6*pow(max(mu,0.),14.)+.5*pow(max(mu,0.),3.);
 for(int i=0;i<230;i++){if(t>t1||T<.015)break;vec3 p=d*t;if(p.y>v1.y)break;float s=shape(p);
  if(s>1.0){t+=max(.2,(s-.75)*.8);continue;}
  float de=D(p,s,true);float st=.075+t*.0014;
  if(de>.005){float od=0.,ls=.12;vec3 q=p;for(int k=0;k<6;k++){q+=S*ls;float z=shape(q);if(z<1.)od+=D(q,z,k<3)*ls;ls*=1.65;}
   float li=exp(-od*dens*.9)*.8+exp(-od*dens*.22)*.2;float h=clamp((p.y-1.)/7.,0.,1.);
   float a=amb*(.45+.75*h)*(1.-.35*de);float e=li*sunI*ph+a;
   float hz=1.-exp(-t*hazeK);e=mix(e,hazeL+g*glow*.6,hz);
   float al=1.-exp(-de*dens*3.*st*2.);L+=T*al*e;W+=T*al*li*(1.-hz);dist+=T*al*t;T*=1.-al;}
  t+=st*(de>.01?1.:1.6);}
 float stars=0.;
 L+=T*(sky+disc);
 o=vec4(L*.5,W,T,disc*T);}`

export class Sky {
  constructor() {
    const c = document.createElement('canvas'),
      gl = (this.gl = c.getContext('webgl2', { preserveDrawingBuffer: true }))
    this.c = c
    const sh = (t, s) => {
      const x = gl.createShader(t)
      gl.shaderSource(x, s)
      gl.compileShader(x)
      if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(x))
      return x
    }
    const p = (this.p = gl.createProgram())
    gl.attachShader(p, sh(gl.VERTEX_SHADER, VS))
    gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FS))
    gl.linkProgram(p)
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p))
    gl.useProgram(p)
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    const n = noise3()
    this.tex(0, n.N, n.N, n.N, gl.RG8, gl.RG, n.data, gl.REPEAT)
  }
  tex(u, x, y, z, i, f, d, w) {
    const gl = this.gl,
      t = gl.createTexture()
    gl.activeTexture(gl.TEXTURE0 + u)
    gl.bindTexture(gl.TEXTURE_3D, t)
    gl.texImage3D(gl.TEXTURE_3D, 0, i, x, y, z, 0, f, gl.UNSIGNED_BYTE, d)
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
      gl.texParameteri(gl.TEXTURE_3D, k, gl.LINEAR)
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R])
      gl.texParameteri(gl.TEXTURE_3D, k, w)
  }
  render(o) {
    const gl = this.gl,
      p = this.p,
      { w, h } = o,
      u = (n) => gl.getUniformLocation(p, n)
    this.c.width = w
    this.c.height = h
    gl.viewport(0, 0, w, h)
    this.tex(
      1,
      VOL.nx,
      VOL.ny,
      VOL.nz,
      gl.R8,
      gl.RED,
      cloudVolume(o.balls, o.base ?? 1.15),
      gl.CLAMP_TO_EDGE,
    )
    gl.uniform1i(u('N'), 0)
    gl.uniform1i(u('V'), 1)
    gl.uniform2f(u('res'), w, h)
    gl.uniform1f(u('F'), o.F)
    gl.uniform1f(u('hy'), o.hy)
    gl.uniform1f(u('cx'), o.cx)
    const S = o.S
    gl.uniform3f(u('S'), ...S)
    gl.uniform3f(u('v0'), VOL.x0, VOL.y0, VOL.z0)
    gl.uniform3f(u('v1'), VOL.x1, VOL.y1, VOL.z1)
    gl.uniform1f(u('R'), VOL.R)
    gl.uniform3f(u('off'), ...(o.off || [0, 0, 0]))
    const P = {
      skyTop: 0.5,
      skyLow: 0.9,
      glow: 0.6,
      amb: 0.35,
      sunI: 1,
      disp: 1,
      cirrus: 1,
      hazeK: 0.012,
      hazeL: 0.8,
      moon: 0,
      starry: 0,
      dens: 3,
      ...o.sky,
    }
    for (const k in P) gl.uniform1f(u(k), P[k])
    gl.enable(gl.SCISSOR_TEST)
    const T = 60
    for (let y = 0; y < h; y += T)
      for (let x = 0; x < w; x += T * 3) {
        gl.scissor(x, y, T * 3, T)
        gl.drawArrays(gl.TRIANGLES, 0, 3)
        gl.flush()
      }
    gl.finish()
    const b = new Uint8Array(w * h * 4)
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, b)
    const L = new Float32Array(w * h),
      W = new Float32Array(w * h),
      K = new Float32Array(w * h),
      D = new Float32Array(w * h)
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const i = y * w + x,
          j = ((h - 1 - y) * w + x) * 4
        L[i] = b[j] / 127.5
        W[i] = b[j + 1] / 255
        K[i] = b[j + 2] / 255
        D[i] = b[j + 3] / 255
      }
    return { w, h, L, W, K, D }
  }
}
// a tower of cloud: flat foot, boiling head
export function tower(B, r, x, z, wd, ht, lean = 0, n = 16) {
  for (let i = 0; i < n; i++) {
    const t = i / n,
      ra = wd * (0.62 - 0.32 * t) * (0.65 + 0.6 * r()),
      a = r() * 6.28,
      s = wd * (1 - t * 0.72) * r() * 0.9
    B.push([
      x + Math.cos(a) * s + lean * t,
      1.2 + ht * t * t * 0.35 + ht * t * 0.65,
      z + Math.sin(a) * s * 0.7,
      ra * 0.8,
    ])
  }
}
export function flats(B, r, n, z0, z1, sc = 1, xs = 1) {
  for (let i = 0; i < n; i++) {
    const z = mix(z0, z1, Math.pow(r(), 0.7)),
      x = (r() - 0.5) * z * 1.25 * xs,
      w = (0.6 + 1.5 * r()) * sc
    const m = (3 + r() * 5) | 0
    for (let k = 0; k < m; k++) {
      const u = (k / (m - 1) - 0.5) * 2
      B.push([
        x + u * w * 1.5,
        1.15 + (1 - u * u) * w * 0.5 * r(),
        z + (r() - 0.5) * w,
        w * (0.35 + 0.35 * (1 - u * u)),
      ])
    }
  }
}
