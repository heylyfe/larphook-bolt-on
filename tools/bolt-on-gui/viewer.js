/* Bolt-On attachment screen: the stand-in rifle with the mod's real parts.
 *
 * One self-contained file, no libraries and no network. It reads the shipped
 * .glb files by hand, draws them with WebGL 1 in a dark studio, and reports
 * where each mount is on the screen so the page can put a plus sign over it.
 *
 *   var viewer = BoltOnViewer.create(canvas, {
 *     models: { "muzzle.suppressor": base64 },
 *     guns: { rifle: base64 },
 *     gunIndex: { rifles: [...] },      // assets/models/guns/index.json
 *     parts: { muzzle: "muzzle.suppressor" }
 *   });
 *   viewer.setRifle("marksman");
 *   viewer.setParts({ optic: "optic.scope4x" });
 *   var point = viewer.project("optic");
 *
 * Space: +X forward, +Y up, +Z right, 1 unit = 1 metre, the same space the
 * Blender exporter writes the part models in. Every shipped part GLB is
 * centred on its attachment origin; the viewer seats its mounting face at the
 * slot mount using the slot rule (muzzle/barrel min X, stock max X, optic min
 * Y, underbarrel/magazine/ammo/charm max Y).
 */

(function (root) {
  "use strict";

  // ---- Small matrix helpers. Matrices are column major, as WebGL wants.

  function mat4Identity() {
    return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  }

  function mat4Multiply(a, b) {
    var out = new Float32Array(16);
    for (var col = 0; col < 4; col++) {
      for (var row = 0; row < 4; row++) {
        out[col * 4 + row] =
          a[row] * b[col * 4] +
          a[4 + row] * b[col * 4 + 1] +
          a[8 + row] * b[col * 4 + 2] +
          a[12 + row] * b[col * 4 + 3];
      }
    }
    return out;
  }

  function mat4Translate(x, y, z) {
    var out = mat4Identity();
    out[12] = x;
    out[13] = y;
    out[14] = z;
    return out;
  }

  function mat4Scale(x, y, z) {
    var out = mat4Identity();
    out[0] = x;
    out[5] = y;
    out[10] = z;
    return out;
  }

  function mat4RotateX(angle) {
    var out = mat4Identity();
    var c = Math.cos(angle);
    var s = Math.sin(angle);
    out[5] = c;
    out[6] = s;
    out[9] = -s;
    out[10] = c;
    return out;
  }

  function mat4RotateY(angle) {
    var out = mat4Identity();
    var c = Math.cos(angle);
    var s = Math.sin(angle);
    out[0] = c;
    out[2] = -s;
    out[8] = s;
    out[10] = c;
    return out;
  }

  function mat4RotateZ(angle) {
    var out = mat4Identity();
    var c = Math.cos(angle);
    var s = Math.sin(angle);
    out[0] = c;
    out[1] = s;
    out[4] = -s;
    out[5] = c;
    return out;
  }

  // Euclid angles in degrees, applied X, then Y, then Z.
  function mat4FromEuler(degrees) {
    var rad = Math.PI / 180;
    return mat4Multiply(
      mat4RotateZ((degrees[2] || 0) * rad),
      mat4Multiply(
        mat4RotateY((degrees[1] || 0) * rad),
        mat4RotateX((degrees[0] || 0) * rad)
      )
    );
  }

  function mat4FromQuat(q) {
    var x = q[0];
    var y = q[1];
    var z = q[2];
    var w = q[3];
    var out = mat4Identity();
    out[0] = 1 - 2 * (y * y + z * z);
    out[1] = 2 * (x * y + z * w);
    out[2] = 2 * (x * z - y * w);
    out[4] = 2 * (x * y - z * w);
    out[5] = 1 - 2 * (x * x + z * z);
    out[6] = 2 * (y * z + x * w);
    out[8] = 2 * (x * z + y * w);
    out[9] = 2 * (y * z - x * w);
    out[10] = 1 - 2 * (x * x + y * y);
    return out;
  }

  function mat4Perspective(fovy, aspect, near, far) {
    var f = 1 / Math.tan(fovy / 2);
    var out = new Float32Array(16);
    out[0] = f / aspect;
    out[5] = f;
    out[10] = (far + near) / (near - far);
    out[11] = -1;
    out[14] = (2 * far * near) / (near - far);
    return out;
  }

  function vec3Sub(a, b) {
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  }

  function vec3Cross(a, b) {
    return [
      a[1] * b[2] - a[2] * b[1],
      a[2] * b[0] - a[0] * b[2],
      a[0] * b[1] - a[1] * b[0]
    ];
  }

  function vec3Normalize(a) {
    var length = Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
    if (!length) {
      return [0, 1, 0];
    }
    return [a[0] / length, a[1] / length, a[2] / length];
  }

  function mat4LookAt(eye, target, up) {
    var z = vec3Normalize(vec3Sub(eye, target));
    var x = vec3Normalize(vec3Cross(up, z));
    var y = vec3Cross(z, x);
    var out = mat4Identity();
    out[0] = x[0];
    out[1] = y[0];
    out[2] = z[0];
    out[4] = x[1];
    out[5] = y[1];
    out[6] = z[1];
    out[8] = x[2];
    out[9] = y[2];
    out[10] = z[2];
    out[12] = -(x[0] * eye[0] + x[1] * eye[1] + x[2] * eye[2]);
    out[13] = -(y[0] * eye[0] + y[1] * eye[1] + y[2] * eye[2]);
    out[14] = -(z[0] * eye[0] + z[1] * eye[1] + z[2] * eye[2]);
    return out;
  }

  function mat3FromMat4(m) {
    return new Float32Array([m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]]);
  }

  function mat3Multiply(a, b) {
    var out = new Float32Array(9);
    for (var col = 0; col < 3; col++) {
      for (var row = 0; row < 3; row++) {
        out[col * 3 + row] =
          a[row] * b[col * 3] +
          a[3 + row] * b[col * 3 + 1] +
          a[6 + row] * b[col * 3 + 2];
      }
    }
    return out;
  }

  function transformClip(m, x, y, z) {
    return [
      m[0] * x + m[4] * y + m[8] * z + m[12],
      m[1] * x + m[5] * y + m[9] * z + m[13],
      m[2] * x + m[6] * y + m[10] * z + m[14],
      m[3] * x + m[7] * y + m[11] * z + m[15]
    ];
  }

  function transformPoint(m, x, y, z) {
    return [
      m[0] * x + m[4] * y + m[8] * z + m[12],
      m[1] * x + m[5] * y + m[9] * z + m[13],
      m[2] * x + m[6] * y + m[10] * z + m[14]
    ];
  }

  function transformNormal(m, x, y, z) {
    return vec3Normalize([
      m[0] * x + m[4] * y + m[8] * z,
      m[1] * x + m[5] * y + m[9] * z,
      m[2] * x + m[6] * y + m[10] * z
    ]);
  }

  // ---- A triangle mesh under construction.

  function newMesh() {
    return {
      positions: [],
      normals: [],
      colors: [],
      indices: [],
      min: [Infinity, Infinity, Infinity],
      max: [-Infinity, -Infinity, -Infinity],
      primitives: 0,
      parts: 0,
      groups: {}
    };
  }

  function pushVertex(mesh, matrix, x, y, z, nx, ny, nz, color) {
    var p = transformPoint(matrix, x, y, z);
    var n = transformNormal(matrix, nx, ny, nz);
    mesh.positions.push(p[0], p[1], p[2]);
    mesh.normals.push(n[0], n[1], n[2]);
    mesh.colors.push(color[0], color[1], color[2]);
    for (var axis = 0; axis < 3; axis++) {
      if (p[axis] < mesh.min[axis]) {
        mesh.min[axis] = p[axis];
      }
      if (p[axis] > mesh.max[axis]) {
        mesh.max[axis] = p[axis];
      }
    }
    return mesh.positions.length / 3 - 1;
  }

  // ---- GLB parsing.

  var GLB_MAGIC = 0x46546c67;
  var CHUNK_JSON = 0x4e4f534a;
  var CHUNK_BIN = 0x004e4942;
  var COMPONENT_SIZE = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
  var TYPE_COMPONENTS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

  function toBytes(source) {
    if (source instanceof Uint8Array) {
      return source;
    }
    if (source instanceof ArrayBuffer) {
      return new Uint8Array(source);
    }
    if (source && source.buffer instanceof ArrayBuffer) {
      return new Uint8Array(source.buffer, source.byteOffset || 0, source.byteLength);
    }
    throw new Error("viewer: the model is not bytes");
  }

  function readAccessor(gltf, bin, index) {
    var accessor = gltf.accessors[index];
    var view = gltf.bufferViews[accessor.bufferView];
    var components = TYPE_COMPONENTS[accessor.type];
    var size = COMPONENT_SIZE[accessor.componentType];
    if (!components || !size) {
      throw new Error("viewer: unsupported accessor " + accessor.type);
    }
    var packed = size * components;
    var stride = view.byteStride || packed;
    var start = (view.byteOffset || 0) + (accessor.byteOffset || 0);
    var out = new Float32Array(accessor.count * components);
    var data = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
    for (var i = 0; i < accessor.count; i++) {
      var at = start + i * stride;
      for (var part = 0; part < components; part++) {
        var offset = at + part * size;
        var value;
        if (accessor.componentType === 5126) {
          value = data.getFloat32(offset, true);
        } else if (accessor.componentType === 5123) {
          value = data.getUint16(offset, true);
        } else if (accessor.componentType === 5125) {
          value = data.getUint32(offset, true);
        } else if (accessor.componentType === 5121) {
          value = data.getUint8(offset);
        } else {
          value = data.getInt16(offset, true);
        }
        out[i * components + part] = value;
      }
    }
    return out;
  }

  function readIndices(gltf, bin, accessorIndex) {
    var values = readAccessor(gltf, bin, accessorIndex);
    var out = new Uint32Array(values.length);
    for (var i = 0; i < values.length; i++) {
      out[i] = values[i];
    }
    return out;
  }

  function nodeMatrix(node) {
    if (node.matrix) {
      return new Float32Array(node.matrix);
    }
    var matrix = mat4Identity();
    if (node.rotation) {
      matrix = mat4FromQuat(node.rotation);
    }
    if (node.scale) {
      matrix = mat4Multiply(matrix, mat4Scale(node.scale[0], node.scale[1], node.scale[2]));
    }
    if (node.translation) {
      matrix = mat4Multiply(
        mat4Translate(node.translation[0], node.translation[1], node.translation[2]),
        matrix
      );
    }
    return matrix;
  }

  function materialColor(gltf, index) {
    var material = gltf.materials && gltf.materials[index];
    var factor =
      material && material.pbrMetallicRoughness
        ? material.pbrMetallicRoughness.baseColorFactor
        : null;
    if (!factor) {
      return [0.62, 0.63, 0.66];
    }
    return [factor[0], factor[1], factor[2]];
  }

  function groupOf(node) {
    var name = node && node.name ? node.name : "";
    var cut = name.indexOf(":");
    return cut > 0 ? name.slice(0, cut) : "body";
  }

  function addPrimitive(mesh, gltf, bin, primitive, matrix) {
    if (!primitive.attributes || primitive.attributes.POSITION === undefined) {
      return;
    }
    var positions = readAccessor(gltf, bin, primitive.attributes.POSITION);
    var normals =
      primitive.attributes.NORMAL === undefined
        ? null
        : readAccessor(gltf, bin, primitive.attributes.NORMAL);
    var indices =
      primitive.indices === undefined
        ? null
        : readIndices(gltf, bin, primitive.indices);
    var color = materialColor(gltf, primitive.material);
    var count = positions.length / 3;
    var start = mesh.positions.length / 3;

    for (var i = 0; i < count; i++) {
      var nx;
      var ny;
      var nz;
      if (normals) {
        nx = normals[i * 3];
        ny = normals[i * 3 + 1];
        nz = normals[i * 3 + 2];
      } else {
        nx = 0;
        ny = 1;
        nz = 0;
      }
      pushVertex(
        mesh,
        matrix,
        positions[i * 3],
        positions[i * 3 + 1],
        positions[i * 3 + 2],
        nx,
        ny,
        nz,
        color
      );
    }

    if (indices) {
      for (var k = 0; k < indices.length; k += 3) {
        mesh.indices.push(start + indices[k], start + indices[k + 1], start + indices[k + 2]);
      }
    } else {
      for (var v = 0; v + 2 < count; v += 3) {
        mesh.indices.push(start + v, start + v + 1, start + v + 2);
      }
    }
    mesh.primitives += 1;
  }

  function addNode(mesh, gltf, bin, nodeIndex, parent) {
    var node = gltf.nodes[nodeIndex];
    if (!node) {
      return;
    }
    var matrix = mat4Multiply(parent, nodeMatrix(node));
    if (node.mesh !== undefined) {
      var model = gltf.meshes[node.mesh];
      var group = groupOf(node);
      var from = mesh.indices.length;
      (model.primitives || []).forEach(function (primitive) {
        addPrimitive(mesh, gltf, bin, primitive, matrix);
      });
      var added = mesh.indices.length - from;
      if (added > 0) {
        mesh.parts += 1;
        if (!mesh.groups[group]) {
          mesh.groups[group] = [];
        }
        mesh.groups[group].push([from, added]);
      }
    }
    (node.children || []).forEach(function (child) {
      addNode(mesh, gltf, bin, child, matrix);
    });
  }

  /**
   * Parse a GLB file into one drawable mesh.
   * Takes an ArrayBuffer, a Uint8Array or a base64 string.
   */
  function parseGlb(source) {
    var bytes = toBytes(typeof source === "string" ? base64Bytes(source) : source);
    var view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    if (bytes.byteLength < 20 || view.getUint32(0, true) !== GLB_MAGIC) {
      throw new Error("viewer: not a GLB file");
    }
    var version = view.getUint32(4, true);
    if (version !== 2) {
      throw new Error("viewer: GLB version " + version + ", expected 2");
    }
    var gltf = null;
    var bin = null;
    var offset = 12;
    while (offset + 8 <= bytes.byteLength) {
      var length = view.getUint32(offset, true);
      var type = view.getUint32(offset + 4, true);
      var body = bytes.subarray(offset + 8, offset + 8 + length);
      if (type === CHUNK_JSON) {
        gltf = JSON.parse(new TextDecoder("utf-8").decode(body));
      } else if (type === CHUNK_BIN) {
        bin = body;
      }
      offset += 8 + length + ((4 - (length % 4)) % 4);
    }
    if (!gltf) {
      throw new Error("viewer: GLB has no JSON chunk");
    }
    if (!bin) {
      bin = new Uint8Array(0);
    }

    var mesh = newMesh();
    var scene = gltf.scenes && gltf.scenes[gltf.scene === undefined ? 0 : gltf.scene];
    var roots = scene && scene.nodes
      ? scene.nodes
      : gltf.nodes
        ? gltf.nodes.map(function (_, i) {
            return i;
          })
        : [];
    roots.forEach(function (nodeIndex) {
      addNode(mesh, gltf, bin, nodeIndex, mat4Identity());
    });
    if (!mesh.indices.length) {
      throw new Error("viewer: the model has no triangles");
    }
    if (mesh.positions.length / 3 > 65535) {
      throw new Error("viewer: the model has too many vertices for this viewer");
    }
    return {
      positions: mesh.positions,
      normals: mesh.normals,
      colors: mesh.colors,
      indices: mesh.indices,
      min: mesh.min,
      max: mesh.max,
      primitives: mesh.primitives,
      parts: mesh.parts,
      groups: mesh.groups,
      triangles: mesh.indices.length / 3
    };
  }

  function base64Bytes(text) {
    if (typeof atob === "function") {
      var raw = atob(text);
      var out = new Uint8Array(raw.length);
      for (var i = 0; i < raw.length; i++) {
        out[i] = raw.charCodeAt(i);
      }
      return out;
    }
    var binary = root.Buffer ? root.Buffer.from(text, "base64") : null;
    if (!binary) {
      throw new Error("viewer: no way to read base64 here");
    }
    return new Uint8Array(binary);
  }

  // ---- Shaders.

  var MODEL_VERTEX = [
    "attribute vec3 aPos;",
    "attribute vec3 aNormal;",
    "attribute vec3 aColor;",
    "uniform mat4 uProj;",
    "uniform mat4 uView;",
    "uniform mat4 uModel;",
    "uniform mat3 uNormal;",
    "varying vec3 vNormal;",
    "varying vec3 vColor;",
    "varying vec3 vEye;",
    "varying vec3 vLocal;",
    "void main() {",
    "  vec4 world = uModel * vec4(aPos, 1.0);",
    "  vec4 eye = uView * world;",
    "  vEye = eye.xyz;",
    "  vNormal = uNormal * aNormal;",
    "  vColor = aColor;",
    "  vLocal = aPos;",
    "  gl_Position = uProj * eye;",
    "}"
  ].join("\n");

  var MODEL_FRAGMENT = [
    "precision mediump float;",
    "varying vec3 vNormal;",
    "varying vec3 vColor;",
    "varying vec3 vEye;",
    "varying vec3 vLocal;",
    "uniform vec3 uTint;",
    "uniform vec3 uFinish;",
    "uniform float uPattern;",
    "uniform float uShine;",
    "void main() {",
    "  vec3 n = normalize(vNormal);",
    "  vec3 v = normalize(-vEye);",
    "  vec3 keyDir = normalize(vec3(-0.45, 0.82, 0.58));",
    "  vec3 fillDir = normalize(vec3(0.55, -0.05, 0.80));",
    "  vec3 rimDir = normalize(vec3(0.50, 0.35, -0.80));",
    "  float key = max(dot(n, keyDir), 0.0);",
    "  float wrap = max(dot(n, normalize(keyDir + vec3(0.30))), 0.0) * 0.22;",
    "  float fill = max(dot(n, fillDir), 0.0) * 0.34;",
    "  float hemi = 0.5 + 0.5 * n.y;",
    "  float ambient = 0.34 + 0.30 * hemi;",
    "  vec3 halfDir = normalize(keyDir + v);",
    "  float spec = pow(max(dot(n, halfDir), 0.0), 34.0) * 0.40 * uShine;",
    "  float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * max(dot(n, rimDir), 0.0);",
    "  vec3 base = vColor * uTint;",
    "  if (uPattern > 0.5) {",
    "    vec3 paint = uFinish;",
    "    if (uPattern > 2.5) {",
    "      float grain = sin(vLocal.x * 150.0) * sin(vLocal.y * 170.0 + 1.7) * sin(vLocal.z * 140.0 + 3.1);",
    "      paint = mix(uFinish * 0.30, uFinish, smoothstep(-0.05, 0.25, grain));",
    "    } else if (uPattern > 1.5) {",
    "      float stripe = 0.5 + 0.5 * sin(vLocal.x * 1500.0 + sin(vLocal.y * 70.0) * 2.0);",
    "      paint = uFinish * (0.82 + 0.26 * stripe);",
    "    }",
    "    base = paint * 0.62;",
    "  }", 
    "  vec3 color = base * (ambient + key * 0.88 + fill + wrap);",
    "  color += vec3(0.58, 0.70, 0.95) * rim * 0.62;",
    "  color += vec3(0.96, 0.98, 1.0) * spec;",
    "  color = color / (color + 0.72) * 1.62;",
    "  gl_FragColor = vec4(pow(max(color, vec3(0.0)), vec3(0.72)), 1.0);",
    "}"
  ].join("\n");

  var BACKDROP_VERTEX = [
    "attribute vec2 aPos;",
    "varying vec2 vUv;",
    "void main() {",
    "  vUv = aPos * 0.5 + 0.5;",
    "  gl_Position = vec4(aPos, 0.0, 1.0);",
    "}"
  ].join("\n");

  var BACKDROP_FRAGMENT = [
    "precision mediump float;",
    "varying vec2 vUv;",
    "void main() {",
    "  vec3 top = vec3(0.060, 0.070, 0.084);",
    "  vec3 bottom = vec3(0.012, 0.014, 0.018);",
    "  float up = pow(clamp(vUv.y, 0.0, 1.0), 1.5);",
    "  vec3 color = mix(bottom, top, up);",
    "  vec2 pool = (vUv - vec2(0.5, 0.58)) * vec2(1.10, 1.55);",
    "  color += vec3(0.050, 0.058, 0.072) * smoothstep(0.95, 0.0, length(pool));",
    "  vec2 d = vUv - vec2(0.5, 0.5);",
    "  color *= 1.0 - 0.70 * dot(d, d);",
    "  gl_FragColor = vec4(color, 1.0);",
    "}"
  ].join("\n");

  var SHADOW_VERTEX = [
    "attribute vec2 aPos;",
    "uniform mat4 uProj;",
    "uniform mat4 uView;",
    "uniform vec3 uCentre;",
    "uniform vec2 uSize;",
    "varying vec2 vUv;",
    "void main() {",
    "  vUv = aPos * 0.5 + 0.5;",
    "  vec3 world = uCentre + vec3(aPos.x * uSize.x, 0.0, aPos.y * uSize.y);",
    "  gl_Position = uProj * uView * vec4(world, 1.0);",
    "}"
  ].join("\n");

  var SHADOW_FRAGMENT = [
    "precision mediump float;",
    "varying vec2 vUv;",
    "void main() {",
    "  vec2 p = vUv * 2.0 - 1.0;",
    "  float d = length(vec2(p.x, p.y * 1.35));",
    "  float edge = smoothstep(1.0, 0.15, d);",
    "  gl_FragColor = vec4(0.0, 0.0, 0.0, pow(edge, 2.4) * 0.40);",
    "}"
  ].join("\n");

  function compile(gl, type, source) {
    var shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      throw new Error("viewer: shader error: " + gl.getShaderInfoLog(shader));
    }
    return shader;
  }

  function makeProgram(gl, vertexSource, fragmentSource) {
    var program = gl.createProgram();
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, vertexSource));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, fragmentSource));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error("viewer: link error: " + gl.getProgramInfoLog(program));
    }
    return program;
  }

  // ---- The viewer.

  function create(canvas, options) {
    options = options || {};
    if (!canvas || typeof canvas.getContext !== "function") {
      throw new Error("viewer: no canvas");
    }
    var gl = canvas.getContext("webgl", {
      antialias: true,
      alpha: false,
      depth: true
    });
    if (!gl) {
      throw new Error("viewer: this browser has no WebGL");
    }

    var finishTable = {};
    (options.finishes || []).forEach(function (finish) {
      finishTable[finish.id] = finish;
    });

    var index = options.gunIndex || { rifles: [] };
    var rifleList = (index.rifles || []).slice();
    var rifleById = {};
    rifleList.forEach(function (entry) {
      rifleById[entry.id] = entry;
    });

    var state = {
      canvas: canvas,
      gl: gl,
      yaw: -0.50,
      pitch: 0.20,
      zoomLevel: 1,
      cssWidth: canvas.clientWidth || canvas.width || 640,
      cssHeight: canvas.clientHeight || canvas.height || 360,
      proj: mat4Identity(),
      view: mat4Identity(),
      eye: [0, 0, 1],
      frame: 0,
      dirty: true,
      triangles: 0,
      parts: 0,
      rifle: rifleById[options.rifle] ? options.rifle : rifleList.length ? rifleList[0].id : null,
      paint: options.paint || null,
      tint: null,
      fitted: {},
      finishes: {},
      models: {},
      guns: {},
      parsed: 0,
      parsedRifles: 0,
      drawn: 0,
      taps: 0
    };

    var modelProgram = makeProgram(gl, MODEL_VERTEX, MODEL_FRAGMENT);
    var backdropProgram = makeProgram(gl, BACKDROP_VERTEX, BACKDROP_FRAGMENT);
    var shadowProgram = makeProgram(gl, SHADOW_VERTEX, SHADOW_FRAGMENT);

    var modelAttrs = {
      pos: gl.getAttribLocation(modelProgram, "aPos"),
      normal: gl.getAttribLocation(modelProgram, "aNormal"),
      color: gl.getAttribLocation(modelProgram, "aColor")
    };
    var modelUniforms = {
      proj: gl.getUniformLocation(modelProgram, "uProj"),
      view: gl.getUniformLocation(modelProgram, "uView"),
      model: gl.getUniformLocation(modelProgram, "uModel"),
      normal: gl.getUniformLocation(modelProgram, "uNormal"),
      tint: gl.getUniformLocation(modelProgram, "uTint"),
      finish: gl.getUniformLocation(modelProgram, "uFinish"),
      pattern: gl.getUniformLocation(modelProgram, "uPattern"),
      shine: gl.getUniformLocation(modelProgram, "uShine")
    };
    var backdropPos = gl.getAttribLocation(backdropProgram, "aPos");
    var shadowAttrs = { pos: gl.getAttribLocation(shadowProgram, "aPos") };
    var shadowUniforms = {
      proj: gl.getUniformLocation(shadowProgram, "uProj"),
      view: gl.getUniformLocation(shadowProgram, "uView"),
      centre: gl.getUniformLocation(shadowProgram, "uCentre"),
      size: gl.getUniformLocation(shadowProgram, "uSize")
    };

    // Two triangles in the -1..1 square: the backdrop and the shadow share it.
    var quad = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, quad);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1]),
      gl.STATIC_DRAW
    );

    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(0.02, 0.024, 0.03, 1);

    var raf =
      root.requestAnimationFrame ||
      function (callback) {
        callback();
        return 0;
      };

    function upload(mesh) {
      if (mesh.gpu) {
        return mesh.gpu;
      }
      var count = mesh.positions.length / 3;
      var data = new Float32Array(count * 9);
      for (var i = 0; i < count; i++) {
        var at = i * 9;
        data[at] = mesh.positions[i * 3];
        data[at + 1] = mesh.positions[i * 3 + 1];
        data[at + 2] = mesh.positions[i * 3 + 2];
        data[at + 3] = mesh.normals[i * 3];
        data[at + 4] = mesh.normals[i * 3 + 1];
        data[at + 5] = mesh.normals[i * 3 + 2];
        data[at + 6] = mesh.colors[i * 3];
        data[at + 7] = mesh.colors[i * 3 + 1];
        data[at + 8] = mesh.colors[i * 3 + 2];
      }
      var vertexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vertexBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      var indexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(mesh.indices), gl.STATIC_DRAW);
      mesh.gpu = {
        vertex: vertexBuffer,
        index: indexBuffer,
        count: mesh.indices.length
      };
      return mesh.gpu;
    }

    function drawMesh(mesh, modelMatrix, ranges, tint, finish) {
      var buffer = upload(mesh);
      gl.useProgram(modelProgram);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer.vertex);
      var stride = 9 * 4;
      gl.enableVertexAttribArray(modelAttrs.pos);
      gl.enableVertexAttribArray(modelAttrs.normal);
      gl.enableVertexAttribArray(modelAttrs.color);
      gl.vertexAttribPointer(modelAttrs.pos, 3, gl.FLOAT, false, stride, 0);
      gl.vertexAttribPointer(modelAttrs.normal, 3, gl.FLOAT, false, stride, 12);
      gl.vertexAttribPointer(modelAttrs.color, 3, gl.FLOAT, false, stride, 24);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffer.index);
      gl.uniformMatrix4fv(modelUniforms.proj, false, state.proj);
      gl.uniformMatrix4fv(modelUniforms.view, false, state.view);
      gl.uniformMatrix4fv(modelUniforms.model, false, modelMatrix);
      gl.uniformMatrix3fv(
        modelUniforms.normal,
        false,
        mat3Multiply(mat3FromMat4(state.view), mat3FromMat4(modelMatrix))
      );
      gl.uniform3f(modelUniforms.tint, tint[0], tint[1], tint[2]);
      var paint = finish && finish.color ? finish.color : [1, 1, 1];
      gl.uniform3f(modelUniforms.finish, paint[0], paint[1], paint[2]);
      gl.uniform1f(modelUniforms.pattern, finish ? finish.pattern : 0);
      gl.uniform1f(modelUniforms.shine, finish ? finish.shine : 1);
      if (ranges && ranges.length) {
        ranges.forEach(function (range) {
          gl.drawElements(gl.TRIANGLES, range[1], gl.UNSIGNED_SHORT, range[0] * 2);
          state.triangles += range[1] / 3;
        });
      } else {
        gl.drawElements(gl.TRIANGLES, buffer.count, gl.UNSIGNED_SHORT, 0);
        state.triangles += buffer.count / 3;
      }
    }

    function currentRifle() {
      return state.rifle ? rifleById[state.rifle] : null;
    }

    function currentGun() {
      return state.rifle ? state.guns[state.rifle] : null;
    }

    // A fitted barrel sets where the muzzle is, so the muzzle device and the
    // muzzle mount both follow the barrel's own tip.
    function muzzleX(rifle) {
      var mount = rifle.mounts.muzzle;
      var barrelPart = state.fitted.barrel ? state.models[state.fitted.barrel] : null;
      var barrelMount = rifle.mounts.barrel;
      if (barrelPart && barrelMount) {
        return barrelMount.offset[0] + (barrelPart.max[0] - barrelPart.min[0]);
      }
      return mount.offset[0];
    }

    function mountFor(slot) {
      var rifle = currentRifle();
      if (!rifle || !rifle.mounts || !rifle.mounts[slot]) {
        return null;
      }
      var mount = rifle.mounts[slot];
      var offset = mount.offset.slice();
      if (slot === "muzzle") {
        offset[0] = muzzleX(rifle);
      }
      return {
        offset: offset,
        rotation: (mount.rotation || [0, 0, 0]).slice()
      };
    }

    // The shipped GLBs are centred on their attachment origin. Move the
    // mounting face to the slot mount so the part sits flush on the gun.
    function seatOffset(slot, mesh) {
      var offset = [0, 0, 0];
      if (!mesh) {
        return offset;
      }
      if (slot === "muzzle" || slot === "barrel") {
        offset[0] = -mesh.min[0];
      } else if (slot === "stock") {
        offset[0] = -mesh.max[0];
      } else if (slot === "optic" || slot === "paint") {
        offset[1] = -mesh.min[1];
      } else {
        offset[1] = -mesh.max[1];
      }
      return offset;
    }

    function modelMatrixFor(slot) {
      var point = mountFor(slot);
      if (!point) {
        return null;
      }
      var id = state.fitted[slot];
      var mesh = id ? state.models[id] : null;
      var seat = seatOffset(slot, mesh);
      return mat4Multiply(
        mat4Translate(point.offset[0], point.offset[1], point.offset[2]),
        mat4Multiply(
          mat4FromEuler(point.rotation),
          mat4Translate(seat[0], seat[1], seat[2])
        )
      );
    }

    function hiddenGroups() {
      var rifle = currentRifle();
      var hides = (rifle && rifle.hides) || {};
      var hidden = {};
      Object.keys(state.fitted).forEach(function (slot) {
        var group = hides[slot];
        if (group) {
          hidden[group] = true;
        }
      });
      return hidden;
    }

    function boundsWithParts() {
      var gun = currentGun();
      var lo = gun ? gun.min.slice() : [0, 0, 0];
      var hi = gun ? gun.max.slice() : [0, 0, 0];
      if (gun) {
        var hidden = hiddenGroups();
        Object.keys(gun.groups).forEach(function (group) {
          if (hidden[group]) {
            return;
          }
          gun.groups[group].forEach(function (range) {
            for (var i = range[0]; i < range[0] + range[1]; i++) {
              var v = gun.indices[i] * 3;
              for (var axis = 0; axis < 3; axis++) {
                var value = gun.positions[v + axis];
                if (value < lo[axis]) {
                  lo[axis] = value;
                }
                if (value > hi[axis]) {
                  hi[axis] = value;
                }
              }
            }
          });
        });
      }
      Object.keys(state.fitted).forEach(function (slot) {
        var mesh = state.models[state.fitted[slot]];
        var matrix = modelMatrixFor(slot);
        if (!mesh || !matrix) {
          return;
        }
        for (var corner = 0; corner < 8; corner++) {
          var point = transformPoint(
            matrix,
            corner & 1 ? mesh.max[0] : mesh.min[0],
            corner & 2 ? mesh.max[1] : mesh.min[1],
            corner & 4 ? mesh.max[2] : mesh.min[2]
          );
          for (var axis = 0; axis < 3; axis++) {
            if (point[axis] < lo[axis]) {
              lo[axis] = point[axis];
            }
            if (point[axis] > hi[axis]) {
              hi[axis] = point[axis];
            }
          }
        }
      });
      return { min: lo, max: hi };
    }

    function camera() {
      var bounds = boundsWithParts();
      var centre = [
        (bounds.min[0] + bounds.max[0]) / 2,
        (bounds.min[1] + bounds.max[1]) / 2,
        0
      ];
      var aspect = state.cssWidth / Math.max(1, state.cssHeight);
      var fov = (38 * Math.PI) / 180;
      var tanV = Math.tan(fov / 2);
      var tanH = tanV * aspect;
      var cos = Math.cos(state.pitch);

      // The distance that puts every corner of the gun and its parts inside the
      // glass, at any shape of view. A wide, short view fits by width and a tall
      // one by height, and a corner nearer the eye needs more room than one far
      // away, so each corner is measured where the perspective puts it.
      var right = [Math.cos(state.yaw), 0, -Math.sin(state.yaw)];
      var fwd = [-Math.sin(state.yaw) * cos, -Math.sin(state.pitch), -Math.cos(state.yaw) * cos];
      var up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0]
      ];
      var distance = 0.4;
      for (var corner = 0; corner < 8; corner++) {
        var offset = [
          (corner & 1 ? bounds.max[0] : bounds.min[0]) - centre[0],
          (corner & 2 ? bounds.max[1] : bounds.min[1]) - centre[1],
          (corner & 4 ? bounds.max[2] : bounds.min[2]) - 0
        ];
        var along = offset[0] * right[0] + offset[1] * right[1] + offset[2] * right[2];
        var sideways = offset[0] * up[0] + offset[1] * up[1] + offset[2] * up[2];
        var toward = offset[0] * fwd[0] + offset[1] * fwd[1] + offset[2] * fwd[2];
        distance = Math.max(
          distance,
          Math.abs(along) / tanH - toward,
          Math.abs(sideways) / tanV - toward
        );
      }
      distance = distance * 1.06 * state.zoomLevel;
      var eye = [
        centre[0] + Math.sin(state.yaw) * cos * distance,
        centre[1] + Math.sin(state.pitch) * distance,
        Math.cos(state.yaw) * cos * distance
      ];
      state.eye = eye;
      state.view = mat4LookAt(eye, centre, [0, 1, 0]);
      state.distance = distance;
      state.proj = mat4Perspective(fov, aspect, 0.05, 40);
      state.centre = bounds;
    }

    function drawBackdrop() {
      gl.useProgram(backdropProgram);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.enableVertexAttribArray(backdropPos);
      gl.vertexAttribPointer(backdropPos, 2, gl.FLOAT, false, 0, 0);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
      gl.depthMask(true);
      gl.enable(gl.DEPTH_TEST);
    }

    function drawShadow() {
      var bounds = state.centre;
      if (!bounds) {
        return;
      }
      var length = bounds.max[0] - bounds.min[0];
      var width = Math.max(0.10, bounds.max[2] - bounds.min[2]);
      gl.useProgram(shadowProgram);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.enableVertexAttribArray(shadowAttrs.pos);
      gl.vertexAttribPointer(shadowAttrs.pos, 2, gl.FLOAT, false, 0, 0);
      gl.uniformMatrix4fv(shadowUniforms.proj, false, state.proj);
      gl.uniformMatrix4fv(shadowUniforms.view, false, state.view);
      gl.uniform3f(
        shadowUniforms.centre,
        (bounds.min[0] + bounds.max[0]) / 2,
        bounds.min[1] - 0.035,
        0
      );
      gl.uniform2f(shadowUniforms.size, length * 0.54, width * 2.6 + 0.08);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }

    function render() {
      state.dirty = false;
      camera();
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      drawBackdrop();
      drawShadow();

      var gun = currentGun();
      var hidden = hiddenGroups();
      var tint = state.tint || [1, 1, 1];
      state.triangles = 0;
      state.drawn = 0;
      if (gun) {
        Object.keys(gun.groups).forEach(function (group) {
          if (hidden[group]) {
            return;
          }
          drawMesh(gun, mat4Identity(), gun.groups[group], tint);
          state.drawn += gun.groups[group].length;
        });
      }
      Object.keys(state.fitted).forEach(function (slot) {
        var id = state.fitted[slot];
        var mesh = state.models[id];
        var matrix = modelMatrixFor(slot);
        if (!mesh || !matrix) {
          return;
        }
        drawMesh(mesh, matrix, null, [1, 1, 1], finishTable[state.finishes[slot]] || null);
        state.drawn += 1;
      });
    }

    function requestDraw() {
      state.dirty = true;
      if (state.frame) {
        return;
      }
      state.frame = raf(function () {
        state.frame = 0;
        if (state.dirty) {
          render();
        }
      });
    }

    function resize() {
      var dpr = Math.min(root.devicePixelRatio || 1, 2);
      var width = canvas.clientWidth || canvas.width || 640;
      var height = canvas.clientHeight || canvas.height || 360;
      state.cssWidth = width;
      state.cssHeight = height;
      var pixelWidth = Math.max(1, Math.round(width * dpr));
      var pixelHeight = Math.max(1, Math.round(height * dpr));
      if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
        canvas.width = pixelWidth;
        canvas.height = pixelHeight;
      }
      requestDraw();
    }

    function setParts(map) {
      state.fitted = {};
      wanted = {};
      var rifle = currentRifle();
      var mounts = (rifle && rifle.mounts) || {};
      Object.keys(map || {}).forEach(function (slot) {
        var id = map[slot];
        if (slot === "paint" || !id || !mounts[slot]) {
          return;
        }
        // A part is decoded when it is first fitted, not at load time. Until it
        // arrives the gun is drawn without it, and it joins on the next frame.
        wanted[slot] = id;
        if (state.models[id]) {
          state.fitted[slot] = id;
          return;
        }
        ensurePart(id).then(function (mesh) {
          if (mesh && wanted[slot] === id) {
            state.fitted[slot] = id;
            requestDraw();
          }
        });
      });
      requestDraw();
    }

    /// The finish on each fitted part, by slot. A finish is a look only.
    function setFinishes(map) {
      state.finishes = {};
      Object.keys(map || {}).forEach(function (slot) {
        var finish = finishTable[map[slot]];
        if (finish && finish.pattern > 0 && state.fitted[slot]) {
          state.finishes[slot] = map[slot];
        }
      });
      requestDraw();
    }

    function setPaint(paintId) {
      state.paint = paintId || null;
      var tint = null;
      if (paintId && typeof options.tintFor === "function") {
        tint = options.tintFor(paintId);
      }
      state.tint = tint;
      requestDraw();
    }

    /// Switch the rifle, decoding it on the way. The switch reads as done at
    /// once; the gun changes on the next frame after its model arrives.
    function setRifle(id) {
      if (!rifleById[id]) {
        return Promise.resolve(false);
      }
      return ensureRifle(id).then(function (mesh) {
        if (!mesh) {
          return false;
        }
        state.rifle = id;
        // Keep only the parts this rifle has a mount for.
        var mounts = rifleById[id].mounts || {};
        Object.keys(state.fitted).forEach(function (slot) {
          if (!mounts[slot]) {
            delete state.fitted[slot];
          }
        });
        requestDraw();
        return true;
      });
    }

    function project(slot) {
      var point = mountFor(slot);
      if (!point) {
        return { x: 0, y: 0, visible: false };
      }
      var clip = transformClip(
        mat4Multiply(state.proj, state.view),
        point.offset[0],
        point.offset[1],
        point.offset[2]
      );
      if (!(clip[3] > 0)) {
        return { x: 0, y: 0, visible: false };
      }
      var ndc = [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]];
      return {
        x: (ndc[0] * 0.5 + 0.5) * state.cssWidth,
        y: (0.5 - ndc[1] * 0.5) * state.cssHeight,
        visible:
          Math.abs(ndc[0]) < 1.05 && Math.abs(ndc[1]) < 1.05 && ndc[2] > -1 && ndc[2] < 1
      };
    }

    function orbit(dx, dy) {
      state.yaw -= dx * 0.008;
      state.pitch = Math.max(-0.35, Math.min(0.95, state.pitch + dy * 0.006));
      requestDraw();
    }

    function zoom(steps) {
      state.zoomLevel = Math.max(0.55, Math.min(2.4, state.zoomLevel * (steps > 0 ? 0.92 : 1.09)));
      requestDraw();
    }

    function stats() {
      return {
        models: state.parsed,
        rifles: state.parsedRifles,
        rifle: state.rifle,
        triangles: state.triangles,
        parts: state.drawn,
        fitted: Object.keys(state.fitted).length,
        painted: Object.keys(state.finishes).length,
        distance: state.distance,
        yaw: state.yaw,
        pitch: state.pitch,
        zoomLevel: state.zoomLevel,
        taps: state.taps,
        bounds: state.centre
      };
    }

    // ---- Load only what the first screen needs, then draw.
    //
    // The page used to decode all three rifles and all 59 parts before its first
    // frame, which is most of the wait on a tablet. Now the rifle that is on
    // screen is decoded, the parts already fitted are decoded, and every other
    // model waits until the rifle switch or a part asks for it.

    // A reader returns the bytes of one model, or a promise of them. The pages
    // hand in bytes they unpacked (the model blocks are gzipped); a plain map of
    // base64 strings still works.
    function sourceFor(kind, id) {
      var reader = kind === "rifle" ? options.readRifle : options.readModel;
      if (typeof reader === "function") {
        return Promise.resolve(reader(id));
      }
      var table = kind === "rifle" ? options.guns : options.models;
      var value = table ? table[id] : null;
      return Promise.resolve(value || null);
    }

    var loading = {};
    var wanted = {};

    // Decode one model on first use, once. A miss is remembered, so a bad file
    // is looked at once and not on every frame.
    function decode(table, kind, id) {
      if (table[id] !== undefined) {
        return Promise.resolve(table[id]);
      }
      if (loading[id]) {
        return loading[id];
      }
      loading[id] = sourceFor(kind, id).then(
        function (source) {
          if (!source) {
            table[id] = null;
            return null;
          }
          try {
            table[id] = parseGlb(source);
            if (kind === "rifle") {
              state.parsedRifles += 1;
            } else {
              state.parsed += 1;
            }
          } catch (error) {
            table[id] = null;
            if (root.console) {
              root.console.warn("viewer: " + id + ": " + error.message);
            }
          }
          return table[id];
        },
        function () {
          table[id] = null;
          return null;
        }
      );
      return loading[id];
    }

    function ensureRifle(id) {
      if (!id || !rifleById[id]) {
        return Promise.resolve(null);
      }
      return decode(state.guns, "rifle", id);
    }

    function ensurePart(id) {
      if (!id) {
        return Promise.resolve(null);
      }
      return decode(state.models, "part", id);
    }

    function loadedRifles() {
      return rifleList
        .map(function (entry) {
          return entry.id;
        })
        .filter(function (id) {
          return Boolean(state.guns[id]);
        });
    }

    // Only the rifle on screen is decoded, and the first frame waits for it and
    // nothing else. If it will not load, the next one is tried.
    function loadFirstRifle() {
      var order = [state.rifle].concat(
        rifleList
          .map(function (entry) {
            return entry.id;
          })
          .filter(function (id) {
            return id !== state.rifle;
          })
      );
      var step = 0;
      function next() {
        if (step >= order.length) {
          throw new Error("viewer: no rifle model loaded");
        }
        var id = order[step];
        step += 1;
        return ensureRifle(id).then(function (mesh) {
          if (!mesh) {
            return next();
          }
          state.rifle = id;
          requestDraw();
          return mesh;
        });
      }
      return next();
    }

    // ---- Input: one finger or the mouse turns the gun, two fingers pinch to
    // zoom, and a short tap is not a turn. The canvas takes the whole gesture
    // (touch-action: none in the stylesheet), so the page under it never
    // scrolls, and a little wobble during a tap moves nothing.

    var TAP_SLOP = 8; // pixels of travel that still count as a tap
    var TAP_MS = 700;
    var pointers = {};
    var pinch = null;
    var drag = null;
    var tap = null;

    function pointerCount() {
      return Object.keys(pointers).length;
    }

    function spread() {
      var keys = Object.keys(pointers);
      var a = pointers[keys[0]];
      var b = pointers[keys[1]];
      return {
        distance: Math.sqrt(
          (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)
        )
      };
    }

    canvas.addEventListener("pointerdown", function (event) {
      if (event.pointerType === "mouse" && event.button !== 0) {
        return;
      }
      pointers[event.pointerId] = { x: event.clientX, y: event.clientY };
      if (canvas.setPointerCapture) {
        try {
          canvas.setPointerCapture(event.pointerId);
        } catch (error) {
          // A capture that fails only costs a move outside the canvas.
        }
      }
      if (pointerCount() === 1) {
        drag = { x: event.clientX, y: event.clientY, moved: 0 };
        tap = { at: Date.now(), x: event.clientX, y: event.clientY };
      } else if (pointerCount() === 2) {
        pinch = spread();
        drag = null;
        tap = null;
      }
      canvas.classList.add("dragging");
    });

    canvas.addEventListener("pointermove", function (event) {
      if (!pointers[event.pointerId]) {
        return;
      }
      pointers[event.pointerId] = { x: event.clientX, y: event.clientY };

      if (pinch && pointerCount() >= 2) {
        var now = spread();
        if (Math.abs(now.distance - pinch.distance) > 1) {
          // Fingers apart zooms in, by the same ratio the fingers moved.
          state.zoomLevel = Math.max(
            0.55,
            Math.min(2.4, state.zoomLevel * (pinch.distance / now.distance))
          );
          requestDraw();
          pinch = now;
        }
        return;
      }

      if (!drag) {
        return;
      }
      drag.moved +=
        Math.abs(event.clientX - drag.x) + Math.abs(event.clientY - drag.y);
      if (drag.moved > TAP_SLOP) {
        tap = null;
        orbit(event.clientX - drag.x, event.clientY - drag.y);
      }
      drag.x = event.clientX;
      drag.y = event.clientY;
    });

    function endPointer(event) {
      if (!pointers[event.pointerId]) {
        return;
      }
      delete pointers[event.pointerId];

      if (pinch) {
        pinch = null;
        tap = null;
        drag = null;
        if (pointerCount() === 1) {
          // One finger stays down: it keeps turning without a jump.
          var only = pointers[Object.keys(pointers)[0]];
          drag = { x: only.x, y: only.y, moved: TAP_SLOP + 1 };
        }
      }

      if (pointerCount() === 0) {
        var wasTap = Boolean(tap) && Date.now() - tap.at < TAP_MS;
        drag = null;
        tap = null;
        canvas.classList.remove("dragging");
        if (wasTap) {
          state.taps += 1;
          canvas.dispatchEvent(
            new CustomEvent("viewertap", { bubbles: true, detail: { source: "canvas" } })
          );
        }
      }
    }
    canvas.addEventListener("pointerup", endPointer);
    canvas.addEventListener("pointercancel", endPointer);
    canvas.addEventListener(
      "wheel",
      function (event) {
        event.preventDefault();
        zoom(event.deltaY);
      },
      { passive: false }
    );

    if (root.ResizeObserver) {
      new root.ResizeObserver(resize).observe(canvas);
    }

    resize();
    if (options.parts) {
      setParts(options.parts);
    }
    // The first frame is the rifle on screen, and nothing waits behind it.
    var firstFrame = loadFirstRifle();
    firstFrame.then(
      function () {
        render();
      },
      function (error) {
        if (root.console) {
          root.console.warn(error.message);
        }
      }
    );

    return {
      setParts: setParts,
      setFinishes: setFinishes,
      setPaint: setPaint,
      setRifle: setRifle,
      project: project,
      orbit: orbit,
      zoom: zoom,
      resize: resize,
      render: render,
      stats: stats,
      rifles: loadedRifles,
      rifle: function () {
        return state.rifle;
      }
    };
  }

  var api = {
    create: create,
    parseGlb: parseGlb
  };

  root.BoltOnViewer = api;
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof window !== "undefined" ? window : globalThis);
