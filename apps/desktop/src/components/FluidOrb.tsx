import { useEffect, useRef } from "react";

/**
 * A small animated WebGL orb with drifting fluid shading, adapted from the
 * fluid-orb component in rare-ui (swamimalode07/rare-ui). It fills its parent, so
 * the parent keeps its own size, shape and CSS fallback: when WebGL is missing the
 * canvas draws nothing and the parent's background shows instead.
 *
 * Changing `color` or `speed` updates the running shader; it does not rebuild it.
 */
export interface FluidOrbProps {
  color?: string;
  /** 1 is calm; raise it while working. */
  speed?: number;
  className?: string;
}

const VERT = `attribute vec2 a_pos;void main(){gl_Position=vec4(a_pos,0.0,1.0);}`;

const FRAG = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 u_color;
float hash(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453123);}
float noise(vec2 p){vec2 i=floor(p);vec2 f=fract(p);vec2 u=f*f*(3.0-2.0*f);
  return mix(mix(hash(i),hash(i+vec2(1.0,0.0)),u.x),mix(hash(i+vec2(0.0,1.0)),hash(i+vec2(1.0,1.0)),u.x),u.y);}
float fbm(vec2 p){float v=0.0;float a=0.6;for(int i=0;i<3;i++){v+=a*noise(p);p*=2.0;a*=0.5;}return v;}
void main(){
  vec2 uv=gl_FragCoord.xy/u_resolution.xy;
  float t=u_time*0.22;
  vec2 drift=vec2(sin(t)+0.6*sin(t*1.7+1.3),cos(t*0.8)+0.6*cos(t*1.3+2.1));
  vec2 p=vec2(uv.x*1.8,uv.y)+drift*0.7;
  vec2 q=vec2(fbm(p+drift),fbm(p+vec2(3.2,1.5)-drift));
  float f=fbm(p+1.2*q);
  float g=clamp(1.0-uv.y,0.0,1.0);
  float anchor=smoothstep(0.0,0.3,uv.y);
  float shade=clamp(g+(f-0.5)*0.8*anchor,0.0,1.0);
  vec3 white=vec3(0.99,1.0,1.0);
  vec3 col=white;
  col=mix(col,mix(white,u_color,0.5),smoothstep(0.28,0.52,shade));
  col=mix(col,u_color,smoothstep(0.58,0.88,shade));
  float edge=smoothstep(0.5,0.49,distance(uv,vec2(0.5)));
  gl_FragColor=vec4(col*edge,edge);
}`;

function hexToRgb(hex: string): [number, number, number] {
  let h = hex.replace("#", "").trim();
  if (h.length === 3) h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
  const n = parseInt(h, 16);
  if (h.length !== 6 || Number.isNaN(n)) return [0.1, 0.45, 0.95];
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

function compile(gl: WebGLRenderingContext, type: number, src: string) {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, src);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) { gl.deleteShader(shader); return null; }
  return shader;
}

export function FluidOrb({ color = "#1A73F2", speed = 1, className }: FluidOrbProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const live = useRef({ color, speed });
  live.current = { color, speed };

  useEffect(() => {
    const canvas = canvasRef.current;
    // Test DOMs have no WebGL; skip quietly and keep the CSS orb.
    if (!canvas || /jsdom/i.test(navigator.userAgent)) return;
    const gl = canvas.getContext("webgl", { antialias: true, alpha: true, premultipliedAlpha: true });
    if (!gl) return;
    const program = gl.createProgram();
    const vert = compile(gl, gl.VERTEX_SHADER, VERT);
    const frag = compile(gl, gl.FRAGMENT_SHADER, FRAG);
    if (!program || !vert || !frag) return;
    gl.attachShader(program, vert);
    gl.attachShader(program, frag);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return;
    gl.useProgram(program);

    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW);
    const aPos = gl.getAttribLocation(program, "a_pos");
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);
    const uRes = gl.getUniformLocation(program, "u_resolution");
    const uTime = gl.getUniformLocation(program, "u_time");
    const uColor = gl.getUniformLocation(program, "u_color");

    const fit = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const px = Math.max(8, Math.round((canvas.clientWidth || 32) * dpr));
      if (canvas.width !== px) { canvas.width = px; canvas.height = px; }
      gl.viewport(0, 0, px, px);
      gl.uniform2f(uRes, px, px);
    };
    fit();
    canvas.dataset.ready = "true";
    // Windows can take the graphics context away. Show the CSS orb then, not a broken image.
    const lost = () => { delete canvas.dataset.ready; };
    canvas.addEventListener("webglcontextlost", lost);

    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let raf = 0, last = performance.now(), clock = 0, shown = "";
    const render = (now: number) => {
      const { color: c, speed: s } = live.current;
      if (c !== shown) { gl.uniform3f(uColor, ...hexToRgb(c)); shown = c; }
      clock += reduce ? 0 : ((now - last) / 1000) * s;
      last = now;
      fit();
      gl.uniform1f(uTime, clock);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
      raf = requestAnimationFrame(render);
    };
    raf = requestAnimationFrame(render);

    return () => { lost(); canvas.removeEventListener("webglcontextlost", lost);
      cancelAnimationFrame(raf);
      gl.deleteProgram(program);
      gl.deleteShader(vert);
      gl.deleteShader(frag);
      gl.deleteBuffer(buffer);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    };
  }, []);

  return <canvas ref={canvasRef} aria-hidden className={["fluidOrb", className].filter(Boolean).join(" ")} />;
}
